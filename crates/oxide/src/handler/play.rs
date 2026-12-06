//! The connection after the login is accepted: keep-alives until the player
//! leaves.

use std::time::Duration;
use std::{fmt, io};

use oxide_net::{PlayPacket, read_play_packet};
use oxide_protocol::keep_alive;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;

/// How often the server sends a keep-alive.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(1);

/// How long a joined client may take to send its next whole packet.
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// Why a joined player's connection ended.
#[derive(Debug)]
pub(crate) enum Left {
    Quit,
    ConnectionLost,
    TimedOut,
    UnexpectedPacket(u8),
    Malformed(io::Error),
}

impl fmt::Display for Left {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Quit => f.write_str("quit"),
            Self::ConnectionLost => f.write_str("connection lost"),
            Self::TimedOut => f.write_str("timed out"),
            Self::UnexpectedPacket(id) => write!(f, "unexpected packet 0x{id:02X}"),
            Self::Malformed(e) => write!(f, "malformed data ({e})"),
        }
    }
}

/// Sends a keep-alive every second and reads the client's packets until the
/// connection ends, then logs that `name` left and returns why.
pub(crate) async fn run<R, W>(name: &str, reader: R, writer: W) -> Left
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let left = play(reader, writer).await;
    tracing::info!("{name} left: {left}");

    left
}

async fn play<R, W>(mut reader: R, mut writer: W) -> Left
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut ticker =
        tokio::time::interval_at(Instant::now() + KEEP_ALIVE_INTERVAL, KEEP_ALIVE_INTERVAL);
    let mut id: i32 = 0;

    loop {
        // Reading field by field is not cancel-safe, so the same read is
        // polled again after every tick instead of being started over.
        let packet = tokio::time::timeout(IDLE_TIMEOUT, read_play_packet(&mut reader));
        tokio::pin!(packet);

        let result = loop {
            tokio::select! {
                result = &mut packet => break result,
                _ = ticker.tick() => {
                    id = id.wrapping_add(1);

                    if writer.write_all(&keep_alive(id)).await.is_err() {
                        return Left::ConnectionLost;
                    }
                }
            }
        };

        return match result {
            Err(_elapsed) => Left::TimedOut,
            Ok(Ok(PlayPacket::KeepAlive { .. })) => continue,
            Ok(Ok(PlayPacket::Disconnect { reason })) => {
                tracing::debug!("disconnect reason {reason:?}");
                Left::Quit
            }
            Ok(Ok(PlayPacket::Unknown(id))) => Left::UnexpectedPacket(id),
            Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => Left::Malformed(e),
            Ok(Err(_)) => Left::ConnectionLost,
        };
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, DuplexStream, ReadHalf, WriteHalf};

    use super::*;

    /// A client end, and the server halves for `run`.
    fn pipe() -> (
        DuplexStream,
        ReadHalf<DuplexStream>,
        WriteHalf<DuplexStream>,
    ) {
        let (client, server) = tokio::io::duplex(64 * 1024);
        let (reader, writer) = tokio::io::split(server);

        (client, reader, writer)
    }

    async fn read_keep_alive(client: &mut DuplexStream) -> Vec<u8> {
        let mut buf = [0u8; 5];
        client.read_exact(&mut buf).await.unwrap();

        buf.to_vec()
    }

    /// A disconnect packet carrying `reason`.
    fn disconnect(reason: &str) -> Vec<u8> {
        let units: Vec<u16> = reason.encode_utf16().collect();
        let mut buf = vec![0xFF];
        buf.extend_from_slice(&(units.len() as u16).to_be_bytes());

        for unit in units {
            buf.extend_from_slice(&unit.to_be_bytes());
        }

        buf
    }

    #[tokio::test(start_paused = true)]
    async fn keep_alives_every_second() {
        let (mut client, reader, writer) = pipe();
        let start = Instant::now();

        tokio::spawn(run("Steve", reader, writer));

        for i in 1..=3 {
            let packet = read_keep_alive(&mut client).await;

            assert_eq!(packet, keep_alive(i));
            assert_eq!(start.elapsed(), Duration::from_secs(i as u64));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn client_keep_alives_are_read() {
        let (mut client, reader, writer) = pipe();
        let task = tokio::spawn(run("Steve", reader, writer));

        for _ in 0..10 {
            client.write_all(&[0x00, 0, 0, 0, 0]).await.unwrap();
            read_keep_alive(&mut client).await;
        }

        client.write_all(&[0x03]).await.unwrap();

        assert!(matches!(task.await.unwrap(), Left::UnexpectedPacket(0x03)));
    }

    #[tokio::test(start_paused = true)]
    async fn closed_pipe_is_connection_lost() {
        let (client, reader, writer) = pipe();
        drop(client);

        assert!(matches!(
            run("Steve", reader, writer).await,
            Left::ConnectionLost
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn disconnect_is_quit() {
        let (mut client, reader, writer) = pipe();
        client.write_all(&disconnect("bye")).await.unwrap();

        assert!(matches!(run("Steve", reader, writer).await, Left::Quit));
    }

    #[tokio::test(start_paused = true)]
    async fn silence_times_out_after_60_seconds() {
        let (_client, reader, writer) = pipe();
        let start = Instant::now();
        let left = run("Steve", reader, writer).await;

        assert!(matches!(left, Left::TimedOut));
        assert_eq!(start.elapsed(), Duration::from_secs(60));
    }

    #[tokio::test(start_paused = true)]
    async fn keep_alive_resets_the_timeout() {
        let (mut client, reader, writer) = pipe();
        let start = Instant::now();
        let task = tokio::spawn(run("Steve", reader, writer));

        tokio::time::sleep(Duration::from_secs(59)).await;
        client.write_all(&[0x00, 0, 0, 0, 0]).await.unwrap();

        assert!(matches!(task.await.unwrap(), Left::TimedOut));
        assert_eq!(start.elapsed(), Duration::from_secs(119));
    }

    #[tokio::test(start_paused = true)]
    async fn long_reason_is_malformed() {
        let (mut client, reader, writer) = pipe();
        client
            .write_all(&disconnect(&"x".repeat(101)))
            .await
            .unwrap();

        assert!(matches!(
            run("Steve", reader, writer).await,
            Left::Malformed(_)
        ));
    }
}
