use std::net::SocketAddr;
use std::time::Duration;

use oxide_protocol::{handshake_offline, kick};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Starts a server on an ephemeral port and returns its address.
async fn start() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(oxide::serve(listener, "an oxide server", 20));

    addr
}

fn string16(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut buf = (units.len() as u16).to_be_bytes().to_vec();

    for unit in units {
        buf.extend_from_slice(&unit.to_be_bytes());
    }

    buf
}

fn handshake(name: &str) -> Vec<u8> {
    let mut buf = vec![0x02];
    buf.extend(string16(name));

    buf
}

fn login(version: i32, name: &str) -> Vec<u8> {
    let mut buf = vec![0x01];
    buf.extend_from_slice(&version.to_be_bytes());
    buf.extend(string16(name));
    buf.extend_from_slice(&[0; 16]);

    buf
}

/// Sends the handshake for `name` and checks the offline reply.
async fn shake(addr: SocketAddr, name: &str) -> TcpStream {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(&handshake(name)).await.unwrap();

    let mut reply = [0u8; 5];
    stream.read_exact(&mut reply).await.unwrap();

    assert_eq!(reply.as_slice(), handshake_offline());

    stream
}

/// Completes a join with a login request and returns the rest of the reply.
async fn join(addr: SocketAddr, version: i32, handshake_name: &str, login_name: &str) -> Vec<u8> {
    let mut stream = shake(addr, handshake_name).await;
    stream.write_all(&login(version, login_name)).await.unwrap();

    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).await.unwrap();

    reply
}

async fn read_rest(stream: &mut TcpStream) -> Vec<u8> {
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).await.unwrap();

    rest
}

#[tokio::test]
async fn handshake_gets_offline_reply() {
    let addr = start().await;

    shake(addr, "Steve").await;
}

#[tokio::test]
async fn valid_login_is_told_not_supported() {
    let addr = start().await;
    let reply = join(addr, 22, "Steve", "Steve").await;

    assert_eq!(reply, kick("Joining is not supported yet"));
}

#[tokio::test]
async fn unexpected_packet_after_handshake_is_dropped() {
    let addr = start().await;
    let mut stream = shake(addr, "Steve").await;
    stream.write_all(&[0xFF]).await.unwrap();

    assert!(read_rest(&mut stream).await.is_empty());
}

#[tokio::test]
async fn silent_client_after_handshake_is_dropped() {
    let addr = start().await;
    let mut stream = shake(addr, "Steve").await;
    let rest = tokio::time::timeout(Duration::from_secs(7), read_rest(&mut stream)).await;

    assert_eq!(
        rest.expect("not dropped within 7 seconds"),
        Vec::<u8>::new()
    );
}

#[tokio::test]
async fn hundred_parallel_joins() {
    let addr = start().await;

    let tasks: Vec<_> = (0..100)
        .map(|i| {
            tokio::spawn(async move { join(addr, 22, &format!("p{i}"), &format!("p{i}")).await })
        })
        .collect();

    let all = tokio::time::timeout(Duration::from_secs(2), async {
        for task in tasks {
            assert_eq!(task.await.unwrap(), kick("Joining is not supported yet"));
        }
    });

    all.await.expect("not all joins answered within 2 seconds");
}

#[tokio::test]
async fn older_client_is_outdated() {
    let addr = start().await;
    let reply = join(addr, 21, "Steve", "Steve").await;

    assert_eq!(reply, kick("Outdated client!"));
}

#[tokio::test]
async fn newer_client_is_outdated() {
    let addr = start().await;
    let reply = join(addr, 23, "Steve", "Steve").await;

    assert_eq!(reply, kick("Outdated server!"));
}

#[tokio::test]
async fn invalid_handshake_names_are_refused() {
    let addr = start().await;
    let too_long = "x".repeat(17);

    for name in ["", too_long.as_str(), "a b"] {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(&handshake(name)).await.unwrap();

        assert_eq!(
            read_rest(&mut stream).await,
            kick("Invalid username"),
            "{name:?}"
        );
    }
}

#[tokio::test]
async fn different_login_name_is_refused() {
    let addr = start().await;
    let reply = join(addr, 22, "Steve", "Alex").await;

    assert_eq!(reply, kick("Invalid username"));
}

#[tokio::test]
async fn version_is_checked_before_login_name() {
    let addr = start().await;
    let reply = join(addr, 21, "Steve", "Alex").await;

    assert_eq!(reply, kick("Outdated client!"));
}
