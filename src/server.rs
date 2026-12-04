//! State shared by every connection: the world and who is online.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use tokio::sync::mpsc::UnboundedSender;

use crate::packet;
use crate::world::World;

/// Outgoing packet queue of one connection, drained by its writer task.
pub type Tx = UnboundedSender<Vec<u8>>;

/// Where a player's feet are and where they are looking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

struct Player {
    username: String,
    position: Position,
    tx: Tx,
}

impl Player {
    fn spawn_packet(&self, entity_id: i32) -> Vec<u8> {
        packet::named_entity_spawn(entity_id, &self.username, self.position)
    }
}

pub struct Server {
    pub world: Mutex<World>,
    players: Mutex<HashMap<i32, Player>>,
    next_entity_id: AtomicI32,
}

impl Server {
    pub fn new(world: World) -> Self {
        Self {
            world: Mutex::new(world),
            players: Mutex::new(HashMap::new()),
            next_entity_id: AtomicI32::new(1),
        }
    }

    pub fn next_entity_id(&self) -> i32 {
        self.next_entity_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn online(&self) -> usize {
        self.players.lock().unwrap().len()
    }

    pub fn is_online(&self, username: &str) -> bool {
        self.players
            .lock()
            .unwrap()
            .values()
            .any(|p| p.username.eq_ignore_ascii_case(username))
    }

    /// Adds a player who already has the world, and introduces them and
    /// everyone already online to each other.
    pub fn join(&self, entity_id: i32, username: &str, position: Position, tx: Tx) {
        let mut players = self.players.lock().unwrap();
        let player = Player {
            username: username.to_owned(),
            position,
            tx,
        };

        let spawn = player.spawn_packet(entity_id);
        let listed = packet::player_list_item(username, true);
        let joined = packet::chat(&format!("§e{username} joined the game."));

        for (&other_id, other) in players.iter() {
            let _ = player
                .tx
                .send(packet::player_list_item(&other.username, true));
            let _ = player.tx.send(other.spawn_packet(other_id));
            let _ = other.tx.send(listed.clone());
            let _ = other.tx.send(spawn.clone());
            let _ = other.tx.send(joined.clone());
        }

        let _ = player.tx.send(listed);
        let _ = player.tx.send(joined);
        players.insert(entity_id, player);
    }

    pub fn leave(&self, entity_id: i32) {
        let mut players = self.players.lock().unwrap();
        let Some(player) = players.remove(&entity_id) else {
            return;
        };

        let username = &player.username;
        self.send_all(&players, packet::destroy_entity(entity_id));
        self.send_all(&players, packet::player_list_item(username, false));
        self.send_all(
            &players,
            packet::chat(&format!("§e{username} left the game.")),
        );
    }

    /// Applies a movement update and shows it to everyone else.
    pub fn update_position(&self, entity_id: i32, update: impl FnOnce(&mut Position)) {
        let mut players = self.players.lock().unwrap();
        let Some(player) = players.get_mut(&entity_id) else {
            return;
        };

        update(&mut player.position);
        let teleport = packet::entity_teleport(entity_id, player.position);
        self.send_others(&players, entity_id, teleport);
    }

    pub fn broadcast(&self, packet: Vec<u8>) {
        self.send_all(&self.players.lock().unwrap(), packet);
    }

    pub fn broadcast_except(&self, entity_id: i32, packet: Vec<u8>) {
        self.send_others(&self.players.lock().unwrap(), entity_id, packet);
    }

    fn send_all(&self, players: &HashMap<i32, Player>, packet: Vec<u8>) {
        for player in players.values() {
            let _ = player.tx.send(packet.clone());
        }
    }

    fn send_others(&self, players: &HashMap<i32, Player>, entity_id: i32, packet: Vec<u8>) {
        for (&id, player) in players {
            if id != entity_id {
                let _ = player.tx.send(packet.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::{self, UnboundedReceiver};

    use super::*;

    const ORIGIN: Position = Position {
        x: 0.5,
        y: 64.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
    };

    fn drain(rx: &mut UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    fn server_with_two() -> (
        Server,
        UnboundedReceiver<Vec<u8>>,
        UnboundedReceiver<Vec<u8>>,
    ) {
        let server = Server::new(World::flat(0));
        let (tx_a, rx_a) = mpsc::unbounded_channel();
        let (tx_b, rx_b) = mpsc::unbounded_channel();
        server.join(1, "alice", ORIGIN, tx_a);
        server.join(2, "bob", ORIGIN, tx_b);

        (server, rx_a, rx_b)
    }

    #[test]
    fn join_introduces_both_ways() {
        let (server, mut rx_a, mut rx_b) = server_with_two();
        let a = drain(&mut rx_a);
        let b = drain(&mut rx_b);

        assert_eq!(server.online(), 2);
        assert!(a.contains(&packet::named_entity_spawn(2, "bob", ORIGIN)));
        assert!(b.contains(&packet::named_entity_spawn(1, "alice", ORIGIN)));
        assert!(b.contains(&packet::player_list_item("alice", true)));
        // Nobody is told to spawn themselves.
        assert!(!a.contains(&packet::named_entity_spawn(1, "alice", ORIGIN)));
    }

    #[test]
    fn movement_goes_to_others_only() {
        let (server, mut rx_a, mut rx_b) = server_with_two();
        drain(&mut rx_a);
        drain(&mut rx_b);

        server.update_position(1, |p| p.x = 3.0);
        let moved = Position { x: 3.0, ..ORIGIN };

        assert!(drain(&mut rx_a).is_empty());
        assert_eq!(drain(&mut rx_b), [packet::entity_teleport(1, moved)]);
    }

    #[test]
    fn leave_despawns() {
        let (server, mut rx_a, _rx_b) = server_with_two();
        drain(&mut rx_a);
        server.leave(2);

        assert_eq!(server.online(), 1);
        assert!(!server.is_online("bob"));
        assert!(drain(&mut rx_a).contains(&packet::destroy_entity(2)));
    }

    #[test]
    fn names_are_case_insensitive() {
        let (server, _rx_a, _rx_b) = server_with_two();

        assert!(server.is_online("Alice"));
        assert!(!server.is_online("carol"));
    }
}
