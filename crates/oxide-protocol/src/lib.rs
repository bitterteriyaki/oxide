//! The Minecraft 1.0 (protocol 22) wire format.

pub mod id;

/// The protocol version a Minecraft 1.0 client sends in its login request.
pub const PROTOCOL_VERSION: i32 = 22;

/// The longest username a vanilla client can have.
pub const MAX_USERNAME_LEN: u16 = 16;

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
            0x00, 0x41, 0x00, 0x6E, 0x00, 0x20, 0x00, 0x6F, 0x00, 0x78,
            0x00, 0x69, 0x00, 0x64, 0x00, 0x65, 0x00, 0x20, 0x00, 0x73,
            0x00, 0x65, 0x00, 0x72, 0x00, 0x76, 0x00, 0x65, 0x00, 0x72,
            0x00, 0xA7, 0x00, 0x30, 0x00, 0xA7, 0x00, 0x32, 0x00, 0x30,
        ];

        assert_eq!(status("An oxide server", 0, 20), expected);
    }
}
