//! The oxide server: accepts connections and answers them.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use oxide_protocol::{SERVER_LIST_PING, kick};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::Instrument;

/// How long a client may stay silent before it is dropped.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Sent to anything that is not a ping, such as a join attempt.
const JOIN_REFUSED: &str = "Joining is not supported yet";

/// Accepts connections forever, handling each one in its own task. Pings
/// are answered with `motd` and `max_players`; nobody is online yet.
pub async fn serve(listener: TcpListener, motd: &str, max_players: u32) {
    let status: Arc<[u8]> = oxide_protocol::status(motd, 0, max_players).into();

    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                tracing::warn!("accept failed: {e}");
                continue;
            }
        };

        let span = tracing::info_span!("conn", %peer);
        let status = Arc::clone(&status);

        tokio::spawn(
            async move {
                match handle(stream, &status).await {
                    Ok(outcome) => tracing::debug!("{outcome}"),
                    Err(e) => tracing::debug!("dropped: {e}"),
                }
            }
            .instrument(span),
        );
    }
}

/// Reads the first byte and answers it (with `status` for a ping), returning
/// what happened. The connection closes when the stream is dropped on return.
async fn handle(mut stream: TcpStream, status: &[u8]) -> io::Result<&'static str> {
    let id = tokio::time::timeout(READ_TIMEOUT, stream.read_u8())
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;

    if id == SERVER_LIST_PING {
        stream.write_all(status).await?;

        return Ok("ping answered");
    }

    stream.write_all(&kick(JOIN_REFUSED)).await?;

    Ok("join refused")
}
