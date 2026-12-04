mod config;
mod net;
mod packet;
mod play;
mod server;
mod world;

use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use packet::LoginResponse;
use server::Server;
use world::World;

const MOTD: &str = "Oxide";
const MAX_PLAYERS: u8 = 20;
const MAX_USERNAME_LEN: u16 = 16;
const MAX_KICK_REASON_LEN: u16 = 100;

/// Runs the pre-play exchange. Returns the username and entity id once the
/// player has logged in, or `None` if the connection ended before that (ping, kick…).
async fn login(
    stream: &mut TcpStream,
    server: &Server,
    addr: SocketAddr,
) -> io::Result<Option<(String, i32)>> {
    loop {
        let id = stream.read_u8().await?;

        match id {
            packet::SERVER_LIST_PING => {
                let online = server.online();
                let motd = format!("{MOTD}§{online}§{MAX_PLAYERS}");
                stream.write_all(&packet::kick(&motd)).await?;
                println!("{addr}: server list ping");

                return Ok(None);
            }
            packet::HANDSHAKE => {
                let username = net::read_string16(stream, MAX_USERNAME_LEN).await?;
                stream.write_all(&packet::handshake_offline()).await?;
                println!("{addr}: handshake from {username}");
            }
            packet::LOGIN => {
                let protocol = stream.read_i32().await?;
                let username = net::read_string16(stream, MAX_USERNAME_LEN).await?;
                // Fields only meaningful server → client; the client sends placeholders:
                // seed, game mode, dimension, difficulty, world height, max players.
                net::skip(stream, 8 + 4 + 1 + 1 + 1 + 1).await?;

                if protocol != packet::PROTOCOL_VERSION {
                    let reason = if protocol < packet::PROTOCOL_VERSION {
                        "Outdated client!"
                    } else {
                        "Outdated server!"
                    };
                    stream.write_all(&packet::kick(reason)).await?;
                    println!("{addr}: {username} rejected (protocol {protocol})");

                    return Ok(None);
                }

                if server.is_online(&username) {
                    stream
                        .write_all(&packet::kick("A player with that name is already online."))
                        .await?;
                    println!("{addr}: {username} rejected (already online)");

                    return Ok(None);
                }

                let entity_id = server.next_entity_id();
                let response = LoginResponse {
                    entity_id,
                    seed: 0,
                    game_mode: 1,
                    dimension: 0,
                    difficulty: 0,
                    world_height: world::CHUNK_HEIGHT as u8,
                    max_players: MAX_PLAYERS,
                };
                stream.write_all(&packet::login(&response)).await?;
                println!("{addr}: {username} logged in (protocol {protocol})");

                return Ok(Some((username, entity_id)));
            }
            packet::KICK => {
                let reason = net::read_string16(stream, MAX_KICK_REASON_LEN).await?;
                println!("{addr}: disconnected: {reason}");

                return Ok(None);
            }
            other => {
                // Without a length prefix an unknown packet cannot be skipped.
                println!("{addr}: unhandled packet 0x{other:02X} during login, closing");

                return Ok(None);
            }
        }
    }
}

async fn handle(mut stream: TcpStream, server: Arc<Server>, addr: SocketAddr) -> io::Result<()> {
    let Some((username, entity_id)) = login(&mut stream, &server, addr).await? else {
        return Ok(());
    };

    play::play(stream, server, entity_id, addr, username).await
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let config = match config::load(Path::new(config::PATH)) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let server = Arc::new(Server::new(World::flat(play::VIEW_RADIUS)));
    let listener = TcpListener::bind(config.bind_addr()).await?;
    println!("listening on {}", config.bind_addr());

    loop {
        let (stream, addr) = listener.accept().await?;
        let server = Arc::clone(&server);

        tokio::spawn(async move {
            match handle(stream, server, addr).await {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    println!("{addr}: connection closed");
                }
                Err(e) => eprintln!("{addr}: {e}"),
            }
        });
    }
}
