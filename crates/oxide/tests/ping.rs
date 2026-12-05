use std::net::SocketAddr;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The status kick from contracts/protocol.md: `An oxide server§0§20`.
#[rustfmt::skip]
const STATUS: [u8; 43] = [
    0xFF, 0x00, 0x14,
    0x00, 0x41, 0x00, 0x6E, 0x00, 0x20, 0x00, 0x6F, 0x00, 0x78, 0x00, 0x69,
    0x00, 0x64, 0x00, 0x65, 0x00, 0x20, 0x00, 0x73, 0x00, 0x65, 0x00, 0x72,
    0x00, 0x76, 0x00, 0x65, 0x00, 0x72, 0x00, 0xA7, 0x00, 0x30, 0x00, 0xA7,
    0x00, 0x32, 0x00, 0x30,
];

/// Starts a server on an ephemeral port and returns its address.
async fn start(motd: &'static str, max_players: u32) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(oxide::serve(listener, motd, max_players));

    addr
}

/// Sends `bytes` and returns everything the server answers.
async fn exchange(addr: SocketAddr, bytes: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(bytes).await.unwrap();

    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).await.unwrap();

    reply
}

#[tokio::test]
async fn ping_returns_status() {
    let addr = start("An oxide server", 20).await;
    let reply = exchange(addr, &[0xFE]).await;

    assert_eq!(reply, STATUS);
}

#[tokio::test]
async fn hundred_simultaneous_pings() {
    let addr = start("An oxide server", 20).await;

    let tasks: Vec<_> = (0..100)
        .map(|_| tokio::spawn(exchange(addr, &[0xFE])))
        .collect();

    for task in tasks {
        assert_eq!(task.await.unwrap(), STATUS);
    }
}

#[tokio::test]
async fn join_attempt_is_kicked() {
    let addr = start("An oxide server", 20).await;
    let reply = exchange(addr, &[0x02]).await;

    assert_eq!(reply, oxide_protocol::kick("Joining is not supported yet"));
}

#[tokio::test]
async fn silent_client_is_dropped() {
    let addr = start("An oxide server", 20).await;
    let mut silent = TcpStream::connect(addr).await.unwrap();

    assert_eq!(exchange(addr, &[0xFE]).await, STATUS);

    let mut reply = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(7), silent.read_to_end(&mut reply));
    let n = read.await.expect("silent client was not dropped").unwrap();

    assert_eq!(n, 0);
}

#[tokio::test]
async fn ping_uses_custom_motd() {
    let addr = start("Survival — season 2", 20).await;
    let reply = exchange(addr, &[0xFE]).await;

    assert_eq!(reply, oxide_protocol::status("Survival — season 2", 0, 20));
}

#[tokio::test]
async fn ping_uses_custom_max_players() {
    let addr = start("An oxide server", 50).await;
    let reply = exchange(addr, &[0xFE]).await;

    assert_eq!(reply, oxide_protocol::status("An oxide server", 0, 50));
}
