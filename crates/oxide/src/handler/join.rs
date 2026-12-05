//! The join exchange: handshake, then login request. Nobody can play yet,
//! so every path ends with a kick.

use std::io;

use oxide_net::{LoginRequest, read_login_request, read_username};
use oxide_protocol::{PROTOCOL_VERSION, handshake_offline, is_valid_username, kick};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::{JOIN_REFUSED, timed};

const INVALID_USERNAME: &str = "Invalid username";

/// Runs the exchange after the handshake's `0x02` byte was read, returning
/// what happened.
pub(crate) async fn run(stream: &mut TcpStream) -> io::Result<&'static str> {
    let name = timed(read_username(stream)).await?;

    let Some(name) = name.filter(|n| is_valid_username(n)) else {
        stream.write_all(&kick(INVALID_USERNAME)).await?;
        tracing::debug!("invalid username");

        return Ok("join refused");
    };

    stream.write_all(&handshake_offline()).await?;
    tracing::debug!("handshake from {name}");

    let LoginRequest {
        version,
        username: login_name,
    } = timed(read_login_request(stream)).await?;

    // Checks in spec order (FR-007): version, then login name.
    let reason = if version < PROTOCOL_VERSION {
        tracing::info!("{name} refused: outdated client (protocol {version})");
        "Outdated client!"
    } else if version > PROTOCOL_VERSION {
        tracing::info!("{name} refused: outdated server (protocol {version})");
        "Outdated server!"
    } else {
        match login_name {
            None => {
                tracing::info!("{name} refused: invalid login name");
                INVALID_USERNAME
            }
            Some(login) if login != name => {
                tracing::info!("{name} refused: login name {login:?} differs from handshake");
                INVALID_USERNAME
            }
            Some(_) => {
                tracing::info!("{name} tried to join: joining is not supported yet");
                JOIN_REFUSED
            }
        }
    };

    stream.write_all(&kick(reason)).await?;

    Ok("join refused")
}
