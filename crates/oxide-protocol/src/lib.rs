//! The Minecraft 1.0 (protocol 22) wire format.

/// Client → server: the only byte a server-list ping sends.
pub const SERVER_LIST_PING: u8 = 0xFE;

/// Server → client: disconnects the client, showing the reason.
pub const KICK: u8 = 0xFF;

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
    let mut buf = vec![KICK];
    write_string16(&mut buf, reason);

    buf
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
