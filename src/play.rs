//! The play phase: sending the world, then handling a player who is in it.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::OwnedReadHalf;
use tokio::sync::mpsc;

use crate::net::{self, Slot};
use crate::packet;
use crate::server::{Position, Server, Tx};
use crate::world::{self, World};

/// Columns sent in each direction around the spawn chunk (3 → 7×7).
pub const VIEW_RADIUS: i32 = 3;
const SPAWN: (i32, i32, i32) = (8, world::FLOOR_Y as i32 + 1, 8);

/// Centre of the spawn block, standing on the floor.
const SPAWN_POSITION: Position = Position {
    x: SPAWN.0 as f64 + 0.5,
    y: SPAWN.1 as f64,
    z: SPAWN.2 as f64 + 0.5,
    yaw: 0.0,
    pitch: 0.0,
};
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(5);
const MAX_KICK_REASON_LEN: u16 = 100;
const MAX_CHAT_LEN: u16 = 100;

/// 0x0E status values.
const DIG_STARTED: i8 = 0;
const DIG_FINISHED: i8 = 2;

/// Queues a packet for the writer task.
fn send(tx: &Tx, packet: Vec<u8>) -> io::Result<()> {
    tx.send(packet)
        .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "writer task stopped"))
}

/// Sends the spawn point, the columns around it and the player's position,
/// which closes the client's "Downloading terrain" screen.
fn send_world(tx: &Tx, world: &Mutex<World>) -> io::Result<()> {
    let (x, y, z) = SPAWN;
    send(tx, packet::spawn_position(x, y, z))?;

    let world = world.lock().unwrap();

    for chunk_x in -VIEW_RADIUS..=VIEW_RADIUS {
        for chunk_z in -VIEW_RADIUS..=VIEW_RADIUS {
            let Some(column) = world.column(chunk_x, chunk_z) else {
                continue;
            };

            send(tx, packet::pre_chunk(chunk_x, chunk_z, true))?;
            send(tx, packet::map_chunk(chunk_x, chunk_z, column.data())?)?;
        }
    }

    let Position {
        x,
        y,
        z,
        yaw,
        pitch,
    } = SPAWN_POSITION;
    send(tx, packet::position_and_look(x, y, z, yaw, pitch, true))
}

async fn keep_alive_loop(tx: Tx) {
    let mut interval = tokio::time::interval(KEEP_ALIVE_INTERVAL);
    let mut id: i32 = 0;

    loop {
        interval.tick().await;
        id = id.wrapping_add(1);

        if tx.send(packet::keep_alive(id)).is_err() {
            return;
        }
    }
}

/// What is really at a position, to confirm or undo whatever clients
/// predicted locally. `None` outside the world.
fn block_packet(world: &World, x: i32, y: i32, z: i32) -> Option<Vec<u8>> {
    let (id, metadata) = world.block(x, y, z)?;

    Some(packet::block_change(x, y as i8, z, id, metadata))
}

/// The block next to `(x, y, z)` across face `direction` (0 = -y, 1 = +y,
/// 2 = -z, 3 = +z, 4 = -x, 5 = +x).
fn neighbour(x: i32, y: i32, z: i32, direction: i8) -> Option<(i32, i32, i32)> {
    match direction {
        0 => Some((x, y - 1, z)),
        1 => Some((x, y + 1, z)),
        2 => Some((x, y, z - 1)),
        3 => Some((x, y, z + 1)),
        4 => Some((x - 1, y, z)),
        5 => Some((x + 1, y, z)),
        _ => None,
    }
}

/// Breaks a block; returns the block changes to show everyone.
fn dig(world: &Mutex<World>, username: &str, status: i8, x: i32, y: i32, z: i32) -> Vec<Vec<u8>> {
    // Creative mode breaks on the first hit; survival reports when it's done.
    if status != DIG_STARTED && status != DIG_FINISHED {
        return Vec::new();
    }

    let mut world = world.lock().unwrap();

    match world.block(x, y, z) {
        Some((id, _)) if id != world::AIR && id != world::BEDROCK => {
            world.set_block(x, y, z, world::AIR, 0);
            println!("{username} broke {id} at ({x}, {y}, {z})");
        }
        _ => {}
    }

    block_packet(&world, x, y, z).into_iter().collect()
}

/// Places a block against face `direction` of `(x, y, z)`; returns the block
/// changes to show everyone.
fn place(
    world: &Mutex<World>,
    username: &str,
    (x, y, z): (i32, i32, i32),
    direction: i8,
    item: Option<Slot>,
) -> Vec<Vec<u8>> {
    // Direction -1 means "use the item in hand" without targeting a block.
    let Some((px, py, pz)) = neighbour(x, y, z, direction) else {
        return Vec::new();
    };

    let mut world = world.lock().unwrap();

    // Only block items (IDs below 256) place blocks; other items are ignored for now.
    if let Some(slot) = item
        && (1..256).contains(&slot.id)
        && world
            .block(px, py, pz)
            .is_some_and(|(id, _)| id == world::AIR)
    {
        let id = slot.id as u8;
        let metadata = slot.damage as u8;
        world.set_block(px, py, pz, id, metadata);
        println!("{username} placed {id}:{metadata} at ({px}, {py}, {pz})");
    }

    // The client has already drawn its guess: correct both the target and the clicked block.
    [
        block_packet(&world, px, py, pz),
        block_packet(&world, x, y, z),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Reads packets from a player who is in the world, until they leave.
async fn read_play(
    reader: &mut OwnedReadHalf,
    server: &Server,
    entity_id: i32,
    addr: SocketAddr,
    username: &str,
) -> io::Result<()> {
    loop {
        let id = reader.read_u8().await?;

        match id {
            packet::KEEP_ALIVE => net::skip(reader, 4).await?, // id
            packet::CHAT => {
                let message = net::read_string16(reader, MAX_CHAT_LEN).await?;
                println!("<{username}> {message}");
                server.broadcast(packet::chat(&format!("<{username}> {message}")));
            }
            packet::PLAYER_ON_GROUND => net::skip(reader, 1).await?, // on ground
            packet::PLAYER_POSITION => {
                let x = reader.read_f64().await?;
                let y = reader.read_f64().await?;
                net::skip(reader, 8).await?; // stance
                let z = reader.read_f64().await?;
                net::skip(reader, 1).await?; // on ground

                server.update_position(entity_id, |p| (p.x, p.y, p.z) = (x, y, z));
            }
            packet::PLAYER_LOOK => {
                let yaw = reader.read_f32().await?;
                let pitch = reader.read_f32().await?;
                net::skip(reader, 1).await?; // on ground

                server.update_position(entity_id, |p| (p.yaw, p.pitch) = (yaw, pitch));
            }
            packet::PLAYER_POSITION_AND_LOOK => {
                let x = reader.read_f64().await?;
                let y = reader.read_f64().await?;
                net::skip(reader, 8).await?; // stance
                let z = reader.read_f64().await?;
                let yaw = reader.read_f32().await?;
                let pitch = reader.read_f32().await?;
                net::skip(reader, 1).await?; // on ground

                server.update_position(entity_id, |p| {
                    *p = Position {
                        x,
                        y,
                        z,
                        yaw,
                        pitch,
                    }
                });
            }
            packet::PLAYER_DIGGING => {
                let status = reader.read_i8().await?;
                let x = reader.read_i32().await?;
                let y = reader.read_i8().await? as i32;
                let z = reader.read_i32().await?;
                net::skip(reader, 1).await?; // face

                for change in dig(&server.world, username, status, x, y, z) {
                    server.broadcast(change);
                }
            }
            packet::PLAYER_BLOCK_PLACEMENT => {
                let x = reader.read_i32().await?;
                let y = reader.read_i8().await? as i32;
                let z = reader.read_i32().await?;
                let direction = reader.read_i8().await?;
                let item = net::read_slot(reader).await?;

                for change in place(&server.world, username, (x, y, z), direction, item) {
                    server.broadcast(change);
                }
            }
            packet::HOLDING_CHANGE => net::skip(reader, 2).await?, // hotbar slot
            packet::ANIMATION => {
                net::skip(reader, 4).await?; // entity id: the client's own, we know it
                let animation = reader.read_i8().await?;

                server.broadcast_except(entity_id, packet::animation(entity_id, animation));
            }
            packet::ENTITY_ACTION => net::skip(reader, 4 + 1).await?, // entity id, action
            packet::CLOSE_WINDOW => net::skip(reader, 1).await?,      // window id
            // Inventory slot, then the item as slot data. Creative mode needs no
            // server-side inventory yet, so both are only read.
            packet::CREATIVE_INVENTORY_ACTION => {
                net::skip(reader, 2).await?;
                net::read_slot(reader).await?;
            }
            packet::KICK => {
                let reason = net::read_string16(reader, MAX_KICK_REASON_LEN).await?;
                println!("{addr}: {username} left: {reason}");

                return Ok(());
            }
            other => {
                // Without a length prefix an unknown packet cannot be skipped.
                println!("{addr}: unhandled packet 0x{other:02X} from {username}, closing");

                return Ok(());
            }
        }
    }
}

/// Sends the world, then reads the client while a writer task drains
/// outgoing packets and a timer queues keep-alives.
pub async fn play(
    stream: TcpStream,
    server: Arc<Server>,
    entity_id: i32,
    addr: SocketAddr,
    username: String,
) -> io::Result<()> {
    let (mut reader, mut writer) = stream.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();

    let writer_task = tokio::spawn(async move {
        while let Some(packet) = rx.recv().await {
            if writer.write_all(&packet).await.is_err() {
                return;
            }
        }
    });

    let keep_alive_task = tokio::spawn(keep_alive_loop(tx.clone()));

    let result = match send_world(&tx, &server.world) {
        Ok(()) => {
            server.join(entity_id, &username, SPAWN_POSITION, tx.clone());
            let result = read_play(&mut reader, &server, entity_id, addr, &username).await;
            server.leave(entity_id);

            result
        }
        Err(e) => Err(e),
    };

    keep_alive_task.abort();
    drop(tx);
    let _ = writer_task.await;

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Mutex<World> {
        Mutex::new(World::flat(1))
    }

    #[test]
    fn neighbour_faces() {
        assert_eq!(neighbour(0, 64, 0, 1), Some((0, 65, 0)));
        assert_eq!(neighbour(0, 64, 0, 4), Some((-1, 64, 0)));
        assert_eq!(neighbour(0, 64, 0, -1), None);
    }

    #[test]
    fn dig_breaks_and_confirms() {
        let world = world();
        let changes = dig(&world, "t", DIG_STARTED, 2, 63, 2);

        assert_eq!(world.lock().unwrap().block(2, 63, 2), Some((world::AIR, 0)));
        assert_eq!(changes, [packet::block_change(2, 63, 2, world::AIR, 0)]);
    }

    #[test]
    fn dig_keeps_bedrock() {
        let world = world();
        let changes = dig(&world, "t", DIG_STARTED, 2, 0, 2);

        assert_eq!(
            world.lock().unwrap().block(2, 0, 2),
            Some((world::BEDROCK, 0))
        );
        assert_eq!(changes, [packet::block_change(2, 0, 2, world::BEDROCK, 0)]);
    }

    #[test]
    fn place_on_top_face() {
        let world = world();
        let wool = Slot {
            id: 35,
            count: 64,
            damage: 14,
        };
        let changes = place(&world, "t", (2, 63, 2), 1, Some(wool));

        assert_eq!(world.lock().unwrap().block(2, 64, 2), Some((35, 14)));
        assert_eq!(
            changes,
            [
                packet::block_change(2, 64, 2, 35, 14),
                packet::block_change(2, 63, 2, world::STONE, 0),
            ]
        );
    }

    #[test]
    fn place_refuses_occupied_and_items() {
        let world = world();
        let stone = Slot {
            id: 1,
            count: 1,
            damage: 0,
        };
        let pickaxe = Slot {
            id: 278,
            count: 1,
            damage: 0,
        };
        // Below the clicked stone is more stone.
        place(&world, "t", (2, 63, 2), 0, Some(stone));
        place(&world, "t", (2, 63, 2), 1, Some(pickaxe));

        assert_eq!(
            world.lock().unwrap().block(2, 62, 2),
            Some((world::STONE, 0))
        );
        assert_eq!(world.lock().unwrap().block(2, 64, 2), Some((world::AIR, 0)));
    }
}
