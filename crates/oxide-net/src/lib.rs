//! Reading Minecraft 1.0 (protocol 22) packets from a connection.
//!
//! The protocol has no length prefix, so packets are read field by field.
//! Every reader works on any async byte stream, which keeps them testable
//! with in-memory input.

use std::io;

use oxide_protocol::{MAX_USERNAME_LEN, id};
use tokio::io::{AsyncRead, AsyncReadExt};

/// A client's login request (`0x01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    /// The client's protocol version (22 for Minecraft 1.0).
    pub version: i32,
    /// The username, or `None` when its length cannot be a valid username.
    pub username: Option<String>,
}

/// The longest disconnect reason accepted, in UTF-16 code units, as in
/// vanilla; a longer one is malformed.
pub const MAX_DISCONNECT_REASON_LEN: u16 = 100;

/// A packet a client sends after its login was accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayPacket {
    /// A keep-alive; its id has no meaning yet.
    KeepAlive { id: i32 },
    /// The client is leaving, with a reason such as `disconnect.quitting`.
    Disconnect { reason: String },
    /// Any other packet id; without a length prefix the stream cannot be
    /// read past it.
    Unknown(u8),
}

/// Reads a string16 username. Returns `None` when the length is 0 or longer
/// than any valid username; the text is then read and thrown away instead
/// of stored, so a hostile length never causes a large allocation.
pub async fn read_username<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Option<String>> {
    let len = reader.read_u16().await?;

    if len == 0 || len > MAX_USERNAME_LEN {
        // Consuming the text matters: closing a socket with unread input
        // resets the connection, and the client may never see the kick.
        let skip = 2 * u64::from(len);
        let skipped =
            tokio::io::copy(&mut (&mut *reader).take(skip), &mut tokio::io::sink()).await?;

        if skipped < skip {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        return Ok(None);
    }

    read_text(reader, len).await.map(Some)
}

/// Reads a string16 of at most `max` code units. A longer length is an
/// `InvalidData` error, with nothing more read.
pub async fn read_string16<R: AsyncRead + Unpin>(reader: &mut R, max: u16) -> io::Result<String> {
    let len = reader.read_u16().await?;

    if len > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("string of {len} code units, longer than {max}"),
        ));
    }

    read_text(reader, len).await
}

/// Reads `len` UTF-16BE code units and decodes them. Unpaired surrogates
/// are an `InvalidData` error.
async fn read_text<R: AsyncRead + Unpin>(reader: &mut R, len: u16) -> io::Result<String> {
    let mut bytes = vec![0u8; 2 * len as usize];
    reader.read_exact(&mut bytes).await?;

    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes(*pair))
        .collect();

    String::from_utf16(&units).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Reads a whole login request, packet id included. Any other packet id is
/// an `InvalidData` error: without a length prefix it cannot be skipped.
pub async fn read_login_request<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<LoginRequest> {
    let packet_id = reader.read_u8().await?;

    if packet_id != id::LOGIN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unexpected packet 0x{packet_id:02X} after handshake"),
        ));
    }

    let version = reader.read_i32().await?;
    let username = read_username(reader).await?;

    // Placeholders that only matter in the server's reply.
    reader.read_exact(&mut [0u8; 16]).await?;

    Ok(LoginRequest { version, username })
}

/// Reads one packet of a client whose login was accepted, packet id
/// included. An unknown id is returned as `Unknown`, with nothing more read.
pub async fn read_play_packet<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<PlayPacket> {
    let packet_id = reader.read_u8().await?;

    match packet_id {
        id::KEEP_ALIVE => Ok(PlayPacket::KeepAlive {
            id: reader.read_i32().await?,
        }),
        id::KICK => Ok(PlayPacket::Disconnect {
            reason: read_string16(reader, MAX_DISCONNECT_REASON_LEN).await?,
        }),
        other => Ok(PlayPacket::Unknown(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string16(s: &str) -> Vec<u8> {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut buf = (units.len() as u16).to_be_bytes().to_vec();

        for unit in units {
            buf.extend_from_slice(&unit.to_be_bytes());
        }

        buf
    }

    fn login(version: i32, name: &str) -> Vec<u8> {
        let mut buf = vec![id::LOGIN];
        buf.extend_from_slice(&version.to_be_bytes());
        buf.extend(string16(name));
        buf.extend_from_slice(&[0; 16]);

        buf
    }

    #[tokio::test]
    async fn username_is_read() {
        let input = string16("Steve");

        assert_eq!(
            read_username(&mut input.as_slice()).await.unwrap(),
            Some("Steve".into())
        );
    }

    #[tokio::test]
    async fn bad_lengths_are_consumed_and_give_none() {
        let too_long = "x".repeat(17);

        for name in ["", too_long.as_str()] {
            let mut input = string16(name);
            input.push(0xAB);
            let mut reader = input.as_slice();

            assert_eq!(read_username(&mut reader).await.unwrap(), None, "{name:?}");
            assert_eq!(reader, [0xAB], "text not consumed for {name:?}");
        }
    }

    #[tokio::test]
    async fn truncated_username_is_an_error() {
        let input = [0x00, 0x05, 0x00, 0x41];

        assert!(read_username(&mut input.as_slice()).await.is_err());
    }

    #[tokio::test]
    async fn unpaired_surrogate_is_invalid_data() {
        let input = [0x00, 0x01, 0xD8, 0x00];
        let err = read_username(&mut input.as_slice()).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn login_request_is_read_whole() {
        let mut input = login(22, "Steve");
        input.push(0xAB);
        let mut reader = input.as_slice();
        let request = read_login_request(&mut reader).await.unwrap();

        assert_eq!(
            request,
            LoginRequest {
                version: 22,
                username: Some("Steve".into())
            }
        );
        assert_eq!(reader, [0xAB]);
    }

    #[tokio::test]
    async fn other_packet_is_invalid_data() {
        let input = [0xFF];
        let err = read_login_request(&mut input.as_slice()).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn keep_alive_is_read() {
        let input = [0x00, 0x00, 0x00, 0x00, 0x07, 0xAB];
        let mut reader = input.as_slice();

        assert_eq!(
            read_play_packet(&mut reader).await.unwrap(),
            PlayPacket::KeepAlive { id: 7 }
        );
        assert_eq!(reader, [0xAB]);
    }

    #[tokio::test]
    async fn other_id_is_unknown() {
        let input = [0x03, 0xAB];
        let mut reader = input.as_slice();

        assert_eq!(
            read_play_packet(&mut reader).await.unwrap(),
            PlayPacket::Unknown(0x03)
        );
        assert_eq!(reader, [0xAB]);
    }

    #[tokio::test]
    async fn truncated_keep_alive_is_an_error() {
        let input = [0x00, 0x00, 0x00];

        assert!(read_play_packet(&mut input.as_slice()).await.is_err());
    }

    #[tokio::test]
    async fn disconnect_is_read() {
        let mut input = vec![0xFF];
        input.extend(string16("disconnect.quitting"));

        assert_eq!(
            read_play_packet(&mut input.as_slice()).await.unwrap(),
            PlayPacket::Disconnect {
                reason: "disconnect.quitting".into()
            }
        );
    }

    #[tokio::test]
    async fn reason_of_100_units_is_read() {
        let reason = "x".repeat(100);
        let mut input = vec![0xFF];
        input.extend(string16(&reason));

        assert_eq!(
            read_play_packet(&mut input.as_slice()).await.unwrap(),
            PlayPacket::Disconnect { reason }
        );
    }

    #[tokio::test]
    async fn reason_of_101_units_is_invalid_data() {
        let mut input = vec![0xFF];
        input.extend(string16(&"x".repeat(101)));
        let err = read_play_packet(&mut input.as_slice()).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn string16_with_unpaired_surrogate_is_invalid_data() {
        let input = [0x00, 0x01, 0xD8, 0x00];
        let err = read_string16(&mut input.as_slice(), 100).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
