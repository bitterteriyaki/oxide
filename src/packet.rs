//! Packet IDs and server → client packet builders for protocol 22 (Minecraft 1.0).

use std::io::{self, Write};

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::net;
use crate::server::Position;
use crate::world::{CHUNK_HEIGHT, CHUNK_WIDTH};

pub const PROTOCOL_VERSION: i32 = 22;

pub const KEEP_ALIVE: u8 = 0x00;
pub const LOGIN: u8 = 0x01;
pub const HANDSHAKE: u8 = 0x02;
pub const CHAT: u8 = 0x03;
pub const SPAWN_POSITION: u8 = 0x06;
pub const PLAYER_ON_GROUND: u8 = 0x0A;
pub const PLAYER_POSITION: u8 = 0x0B;
pub const PLAYER_LOOK: u8 = 0x0C;
pub const PLAYER_POSITION_AND_LOOK: u8 = 0x0D;
pub const PLAYER_DIGGING: u8 = 0x0E;
pub const PLAYER_BLOCK_PLACEMENT: u8 = 0x0F;
pub const HOLDING_CHANGE: u8 = 0x10;
pub const ANIMATION: u8 = 0x12;
pub const ENTITY_ACTION: u8 = 0x13;
pub const NAMED_ENTITY_SPAWN: u8 = 0x14;
pub const DESTROY_ENTITY: u8 = 0x1D;
pub const ENTITY_TELEPORT: u8 = 0x22;
pub const PRE_CHUNK: u8 = 0x32;
pub const MAP_CHUNK: u8 = 0x33;
pub const BLOCK_CHANGE: u8 = 0x35;
pub const CLOSE_WINDOW: u8 = 0x65;
pub const CREATIVE_INVENTORY_ACTION: u8 = 0x6B;
pub const PLAYER_LIST_ITEM: u8 = 0xC9;
pub const SERVER_LIST_PING: u8 = 0xFE;
pub const KICK: u8 = 0xFF;

/// Server → client 0x01 fields.
pub struct LoginResponse {
    pub entity_id: i32,
    pub seed: i64,
    /// 0 = survival, 1 = creative.
    pub game_mode: i32,
    /// -1 = nether, 0 = overworld, 1 = end.
    pub dimension: i8,
    /// 0 = peaceful … 3 = hard.
    pub difficulty: i8,
    pub world_height: u8,
    pub max_players: u8,
}

pub fn kick(reason: &str) -> Vec<u8> {
    let mut buf = vec![KICK];
    net::write_string16(&mut buf, reason);

    buf
}

/// `"-"` as the connection hash tells the client not to authenticate.
pub fn handshake_offline() -> Vec<u8> {
    let mut buf = vec![HANDSHAKE];
    net::write_string16(&mut buf, "-");

    buf
}

pub fn login(r: &LoginResponse) -> Vec<u8> {
    let mut buf = vec![LOGIN];
    net::write_i32(&mut buf, r.entity_id);
    net::write_string16(&mut buf, ""); // unused in this direction
    net::write_i64(&mut buf, r.seed);
    net::write_i32(&mut buf, r.game_mode);
    net::write_i8(&mut buf, r.dimension);
    net::write_i8(&mut buf, r.difficulty);
    net::write_u8(&mut buf, r.world_height);
    net::write_u8(&mut buf, r.max_players);

    buf
}

pub fn keep_alive(id: i32) -> Vec<u8> {
    let mut buf = vec![KEEP_ALIVE];
    net::write_i32(&mut buf, id);

    buf
}

pub fn spawn_position(x: i32, y: i32, z: i32) -> Vec<u8> {
    let mut buf = vec![SPAWN_POSITION];
    net::write_i32(&mut buf, x);
    net::write_i32(&mut buf, y);
    net::write_i32(&mut buf, z);

    buf
}

/// Tells the client to allocate (`load = true`) or free a column before data arrives.
pub fn pre_chunk(chunk_x: i32, chunk_z: i32, load: bool) -> Vec<u8> {
    let mut buf = vec![PRE_CHUNK];
    net::write_i32(&mut buf, chunk_x);
    net::write_i32(&mut buf, chunk_z);
    net::write_bool(&mut buf, load);

    buf
}

/// A full 16×128×16 column; `data` is the uncompressed layout from `world::Column::data`.
pub fn map_chunk(chunk_x: i32, chunk_z: i32, data: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    let compressed = encoder.finish()?;

    let mut buf = vec![MAP_CHUNK];
    net::write_i32(&mut buf, chunk_x * CHUNK_WIDTH as i32);
    net::write_i16(&mut buf, 0);
    net::write_i32(&mut buf, chunk_z * CHUNK_WIDTH as i32);
    // Sizes are sent minus one.
    net::write_u8(&mut buf, (CHUNK_WIDTH - 1) as u8);
    net::write_u8(&mut buf, (CHUNK_HEIGHT - 1) as u8);
    net::write_u8(&mut buf, (CHUNK_WIDTH - 1) as u8);
    net::write_i32(&mut buf, compressed.len() as i32);
    buf.extend_from_slice(&compressed);

    Ok(buf)
}

pub fn block_change(x: i32, y: i8, z: i32, id: u8, metadata: u8) -> Vec<u8> {
    let mut buf = vec![BLOCK_CHANGE];
    net::write_i32(&mut buf, x);
    net::write_i8(&mut buf, y);
    net::write_i32(&mut buf, z);
    net::write_u8(&mut buf, id);
    net::write_u8(&mut buf, metadata);

    buf
}

pub fn chat(message: &str) -> Vec<u8> {
    let mut buf = vec![CHAT];
    net::write_string16(&mut buf, message);

    buf
}

pub fn animation(entity_id: i32, animation: i8) -> Vec<u8> {
    let mut buf = vec![ANIMATION];
    net::write_i32(&mut buf, entity_id);
    net::write_i8(&mut buf, animation);

    buf
}

/// Entity positions are sent as whole 1/32ths of a block.
fn fixed_point(coord: f64) -> i32 {
    (coord * 32.0).floor() as i32
}

/// Angles are sent as 1/256ths of a turn.
fn angle(degrees: f32) -> i8 {
    (degrees.rem_euclid(360.0) * 256.0 / 360.0) as i32 as u8 as i8
}

fn write_entity_position(buf: &mut Vec<u8>, position: Position) {
    net::write_i32(buf, fixed_point(position.x));
    net::write_i32(buf, fixed_point(position.y));
    net::write_i32(buf, fixed_point(position.z));
    net::write_i8(buf, angle(position.yaw));
    net::write_i8(buf, angle(position.pitch));
}

/// Shows another player. `position.y` is their feet.
pub fn named_entity_spawn(entity_id: i32, username: &str, position: Position) -> Vec<u8> {
    let mut buf = vec![NAMED_ENTITY_SPAWN];
    net::write_i32(&mut buf, entity_id);
    net::write_string16(&mut buf, username);
    write_entity_position(&mut buf, position);
    net::write_i16(&mut buf, 0); // item in hand: none

    buf
}

pub fn destroy_entity(entity_id: i32) -> Vec<u8> {
    let mut buf = vec![DESTROY_ENTITY];
    net::write_i32(&mut buf, entity_id);

    buf
}

pub fn entity_teleport(entity_id: i32, position: Position) -> Vec<u8> {
    let mut buf = vec![ENTITY_TELEPORT];
    net::write_i32(&mut buf, entity_id);
    write_entity_position(&mut buf, position);

    buf
}

/// Adds (`online = true`) or removes a name from the Tab list.
pub fn player_list_item(username: &str, online: bool) -> Vec<u8> {
    let mut buf = vec![PLAYER_LIST_ITEM];
    net::write_string16(&mut buf, username);
    net::write_bool(&mut buf, online);
    net::write_i16(&mut buf, 0); // ping in ms

    buf
}

/// Height of the player's eyes above their feet, sent as "stance".
const EYE_HEIGHT: f64 = 1.62;

/// Server → client order is x, stance, y, z: stance comes *before* y,
/// the reverse of what the client sends.
pub fn position_and_look(x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) -> Vec<u8> {
    let mut buf = vec![PLAYER_POSITION_AND_LOOK];
    net::write_f64(&mut buf, x);
    net::write_f64(&mut buf, y + EYE_HEIGHT);
    net::write_f64(&mut buf, y);
    net::write_f64(&mut buf, z);
    net::write_f32(&mut buf, yaw);
    net::write_f32(&mut buf, pitch);
    net::write_bool(&mut buf, on_ground);

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_bytes() {
        let packet = login(&LoginResponse {
            entity_id: 1,
            seed: 0,
            game_mode: 1,
            dimension: 0,
            difficulty: 2,
            world_height: 128,
            max_players: 20,
        });

        #[rustfmt::skip]
        let expected = [
            0x01,                                           // packet id
            0x00, 0x00, 0x00, 0x01,                         // entity id
            0x00, 0x00,                                     // empty string
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // seed
            0x00, 0x00, 0x00, 0x01,                         // game mode
            0x00,                                           // dimension
            0x02,                                           // difficulty
            0x80,                                           // world height
            0x14,                                           // max players
        ];

        assert_eq!(packet, expected);
    }

    #[test]
    fn block_change_bytes() {
        #[rustfmt::skip]
        let expected = [
            0x35,                   // packet id
            0xFF, 0xFF, 0xFF, 0xFF, // x = -1
            0x40,                   // y = 64
            0x00, 0x00, 0x00, 0x10, // z = 16
            0x23,                   // wool
            0x0E,                   // red
        ];

        assert_eq!(block_change(-1, 64, 16, 35, 14), expected);
    }

    #[test]
    fn angles_wrap_into_a_byte() {
        assert_eq!(angle(0.0), 0);
        assert_eq!(angle(90.0), 64);
        assert_eq!(angle(180.0), -128);
        assert_eq!(angle(-90.0), -64);
        assert_eq!(angle(450.0), 64);
    }

    #[test]
    fn entity_teleport_bytes() {
        let position = Position {
            x: 8.5,
            y: 64.0,
            z: -0.5,
            yaw: 90.0,
            pitch: 0.0,
        };

        #[rustfmt::skip]
        let expected = [
            0x22,                   // packet id
            0x00, 0x00, 0x00, 0x07, // entity id
            0x00, 0x00, 0x01, 0x10, // x = 8.5 × 32 = 272
            0x00, 0x00, 0x08, 0x00, // y = 64 × 32 = 2048
            0xFF, 0xFF, 0xFF, 0xF0, // z = -0.5 × 32 = -16
            0x40,                   // yaw 90° = 64
            0x00,                   // pitch
        ];

        assert_eq!(entity_teleport(7, position), expected);
    }

    #[test]
    fn named_entity_spawn_layout() {
        let position = Position {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        let packet = named_entity_spawn(3, "Bot", position);

        // id + eid + string(2 + 3×2) + 3 ints + 2 angles + item
        assert_eq!(packet.len(), 1 + 4 + 8 + 12 + 2 + 2);
        assert_eq!(
            packet[5..13],
            [0x00, 0x03, 0x00, b'B', 0x00, b'o', 0x00, b't']
        );
    }

    #[test]
    fn keep_alive_bytes() {
        assert_eq!(keep_alive(258), [0x00, 0x00, 0x00, 0x01, 0x02]);
    }

    #[test]
    fn position_and_look_sends_stance_before_y() {
        let packet = position_and_look(1.0, 64.0, 3.0, 0.0, 0.0, true);
        let double_at =
            |i: usize| f64::from_be_bytes(packet[1 + i * 8..9 + i * 8].try_into().unwrap());

        assert_eq!(packet.len(), 1 + 4 * 8 + 2 * 4 + 1);
        assert_eq!(double_at(0), 1.0);
        assert_eq!(double_at(1), 64.0 + EYE_HEIGHT);
        assert_eq!(double_at(2), 64.0);
        assert_eq!(double_at(3), 3.0);
        assert_eq!(*packet.last().unwrap(), 1);
    }

    #[test]
    fn map_chunk_header_and_payload() {
        use std::io::Read;

        let column = crate::world::Column::flat();
        let data = column.data();
        let packet = map_chunk(-2, 3, data).unwrap();

        assert_eq!(packet[0], MAP_CHUNK);
        assert_eq!(i32::from_be_bytes(packet[1..5].try_into().unwrap()), -32);
        assert_eq!(i16::from_be_bytes(packet[5..7].try_into().unwrap()), 0);
        assert_eq!(i32::from_be_bytes(packet[7..11].try_into().unwrap()), 48);
        assert_eq!(packet[11..14], [15, 127, 15]);

        let len = i32::from_be_bytes(packet[14..18].try_into().unwrap()) as usize;
        let mut decompressed = Vec::new();
        flate2::read::ZlibDecoder::new(&packet[18..])
            .read_to_end(&mut decompressed)
            .unwrap();

        assert_eq!(packet.len(), 18 + len);
        assert_eq!(decompressed, data);
    }

    #[test]
    fn handshake_offline_bytes() {
        assert_eq!(handshake_offline(), [0x02, 0x00, 0x01, 0x00, b'-']);
    }
}
