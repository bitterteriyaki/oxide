//! The Minecraft 1.0 (protocol 22) wire format.

pub mod id;

/// The protocol version a Minecraft 1.0 client sends in its login request.
pub const PROTOCOL_VERSION: i32 = 22;

/// The longest username a vanilla client can have.
pub const MAX_USERNAME_LEN: u16 = 16;

/// The world facts a login acceptance tells the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginAccept {
    /// The player's own entity id.
    pub entity_id: i32,
    /// The world seed.
    pub seed: i64,
    /// 0 = survival, 1 = creative.
    pub game_mode: i32,
    /// -1 = nether, 0 = overworld, 1 = end.
    pub dimension: i8,
    /// 0 = peaceful … 3 = hard.
    pub difficulty: i8,
    /// The world's build height.
    pub world_height: u8,
    /// The player limit, used by the client to lay out the player list.
    pub max_players: u8,
}

/// Writes a string16: a big-endian `u16` count of UTF-16 code units,
/// followed by the text encoded as UTF-16BE.
fn write_string16(buf: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    buf.extend_from_slice(&(units.len() as u16).to_be_bytes());

    for unit in units {
        buf.extend_from_slice(&unit.to_be_bytes());
    }
}

/// Encodes a kick packet carrying `reason`.
pub fn kick(reason: &str) -> Vec<u8> {
    let mut buf = vec![id::KICK];
    write_string16(&mut buf, reason);

    buf
}

/// Encodes the handshake reply for offline mode: `-` tells the client not to
/// authenticate.
pub fn handshake_offline() -> Vec<u8> {
    let mut buf = vec![id::HANDSHAKE];
    write_string16(&mut buf, "-");

    buf
}

/// Encodes the server's answer to an accepted login request.
pub fn login_accept(accept: &LoginAccept) -> Vec<u8> {
    let mut buf = vec![id::LOGIN];
    buf.extend_from_slice(&accept.entity_id.to_be_bytes());
    write_string16(&mut buf, ""); // unused in this direction
    buf.extend_from_slice(&accept.seed.to_be_bytes());
    buf.extend_from_slice(&accept.game_mode.to_be_bytes());
    buf.extend_from_slice(&accept.dimension.to_be_bytes());
    buf.extend_from_slice(&accept.difficulty.to_be_bytes());
    buf.push(accept.world_height);
    buf.push(accept.max_players);

    buf
}

/// Encodes a keep-alive carrying `id`.
pub fn keep_alive(id: i32) -> Vec<u8> {
    let mut buf = vec![id::KEEP_ALIVE];
    buf.extend_from_slice(&id.to_be_bytes());

    buf
}

/// Whether `name` is a username a vanilla client can have: 1 to 16
/// characters long, only ASCII letters, digits and underscores.
pub fn is_valid_username(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_USERNAME_LEN as usize
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Encodes the server-list ping reply: a kick whose reason is
/// `<motd>§<online>§<max>`. `motd` must not contain `§`, the separator.
pub fn status(motd: &str, online: u32, max: u32) -> Vec<u8> {
    debug_assert!(!motd.contains('§'), "motd must not contain §");

    kick(&format!("{motd}§{online}§{max}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kick_encodes_reason_as_string16() {
        let expected = [0xFF, 0x00, 0x02, 0x00, 0x48, 0x00, 0x69];

        assert_eq!(kick("Hi"), expected);
    }

    #[test]
    fn section_sign_is_one_code_unit() {
        let expected = [0xFF, 0x00, 0x01, 0x00, 0xA7];

        assert_eq!(kick("§"), expected);
    }

    #[test]
    fn handshake_offline_is_a_dash() {
        assert_eq!(handshake_offline(), [0x02, 0x00, 0x01, 0x00, 0x2D]);
    }

    #[test]
    fn login_accept_matches_contract() {
        let packet = login_accept(&LoginAccept {
            entity_id: 1,
            seed: 0,
            game_mode: 0,
            dimension: 0,
            difficulty: 1,
            world_height: 128,
            max_players: 20,
        });

        #[rustfmt::skip]
        let expected = [
            0x01,                                           // packet id
            0x00, 0x00, 0x00, 0x01,                         // entity id 1
            0x00, 0x00,                                     // string16("")
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // seed 0
            0x00, 0x00, 0x00, 0x00,                         // survival
            0x00,                                           // overworld
            0x01,                                           // easy
            0x80,                                           // height 128
            0x14,                                           // max players 20
        ];

        assert_eq!(packet, expected);
    }

    #[test]
    fn keep_alive_is_id_and_i32() {
        assert_eq!(keep_alive(258), [0x00, 0x00, 0x00, 0x01, 0x02]);
    }

    #[test]
    fn valid_usernames_are_accepted() {
        let longest = "x".repeat(16);

        for name in ["Steve", "a", "Notch_99", longest.as_str()] {
            assert!(is_valid_username(name), "rejected: {name:?}");
        }
    }

    #[test]
    fn invalid_usernames_are_rejected() {
        let too_long = "x".repeat(17);

        for name in ["", too_long.as_str(), "a b", "Stève", "a;b", "a\nb"] {
            assert!(!is_valid_username(name), "accepted: {name:?}");
        }
    }

    #[test]
    fn status_matches_contract() {
        #[rustfmt::skip]
        let expected = [
            0xFF, 0x00, 0x14,
            0x00, 0x61, 0x00, 0x6E, 0x00, 0x20, 0x00, 0x6F, 0x00, 0x78,
            0x00, 0x69, 0x00, 0x64, 0x00, 0x65, 0x00, 0x20, 0x00, 0x73,
            0x00, 0x65, 0x00, 0x72, 0x00, 0x76, 0x00, 0x65, 0x00, 0x72,
            0x00, 0xA7, 0x00, 0x30, 0x00, 0xA7, 0x00, 0x32, 0x00, 0x30,
        ];

        assert_eq!(status("an oxide server", 0, 20), expected);
    }
}
