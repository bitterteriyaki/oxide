//! Handling one connection: reads the first packet and answers it.

mod join;
mod play;

pub(crate) use join::acceptance;

use std::io;
use std::time::Duration;

use oxide_protocol::{id, kick};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long a client may stay silent before it is dropped.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Sent to anything that is not a ping or a handshake.
const JOIN_REFUSED: &str = "Joining is not supported yet";

/// Reads the first byte and answers it (with `status` for a ping, and
/// `accept` for a login that passes the checks), returning what happened.
/// The connection closes when the stream is dropped on return.
pub(crate) async fn handle(
    mut stream: TcpStream,
    status: &[u8],
    accept: &[u8],
) -> io::Result<&'static str> {
    let packet_id = timed(stream.read_u8()).await?;

    if packet_id == id::SERVER_LIST_PING {
        stream.write_all(status).await?;

        return Ok("ping answered");
    }

    if packet_id == id::HANDSHAKE {
        return join::run(&mut stream, accept).await;
    }

    stream.write_all(&kick(JOIN_REFUSED)).await?;

    Ok("join refused")
}

/// Runs one read step, failing with `TimedOut` if the client stays silent
/// for longer than `READ_TIMEOUT`.
async fn timed<T>(step: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(READ_TIMEOUT, step)
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}
