//! The join exchange: handshake, then login request. A client that fails a
//! check is kicked; one that passes gets the login acceptance and stays in
//! the play loop until it leaves.

use std::io;

use oxide_net::{LoginRequest, read_login_request, read_username};
use oxide_protocol::{
    LoginAccept, PROTOCOL_VERSION, handshake_offline, is_valid_username, kick, login_accept,
};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::{play, timed};

const INVALID_USERNAME: &str = "Invalid username";

/// Encodes the login acceptance every player gets. The 1.0 client reads
/// the player limit as one signed byte, so it is capped at 127.
pub(crate) fn acceptance(max_players: u32) -> Vec<u8> {
    login_accept(&LoginAccept {
        entity_id: 1,
        seed: 0,
        game_mode: 0,
        dimension: 0,
        difficulty: 1,
        world_height: 128,
        max_players: max_players.min(127) as u8,
    })
}

/// Runs the exchange after the handshake's `0x02` byte was read, returning
/// what happened. `accept` is the login acceptance from [`acceptance`].
pub(crate) async fn run(stream: &mut TcpStream, accept: &[u8]) -> io::Result<&'static str> {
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
                stream.write_all(accept).await?;
                tracing::info!("{name} joined");

                let (reader, writer) = stream.split();
                play::run(&name, reader, writer).await;

                return Ok("player left");
            }
        }
    };

    stream.write_all(&kick(reason)).await?;

    Ok("join refused")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acceptance_sends_max_players() {
        assert_eq!(acceptance(20).last(), Some(&0x14));
        assert_eq!(acceptance(127).last(), Some(&0x7F));
    }

    #[test]
    fn acceptance_caps_max_players_at_127() {
        for max_players in [128, 500, u32::MAX] {
            assert_eq!(acceptance(max_players).last(), Some(&0x7F), "{max_players}");
        }
    }
}
