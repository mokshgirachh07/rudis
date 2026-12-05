use rudis::server;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn start_server() -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(server::run(listener));
    TcpStream::connect(addr).await.unwrap()
}

/// Read until we have at least `n` bytes (or time out).
async fn read_n(client: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 256];
    while out.len() < n {
        let read = tokio::time::timeout(Duration::from_secs(2), client.read(&mut buf))
            .await
            .expect("timed out waiting for server")
            .unwrap();
        assert!(read > 0, "server closed connection early");
        out.extend_from_slice(&buf[..read]);
    }
    out
}

#[tokio::test]
async fn ping_returns_pong() {
    let mut client = start_server().await;
    client.write_all(b"*1\r\n$4\r\nPING\r\n").await.unwrap();
    assert_eq!(read_n(&mut client, 7).await, b"+PONG\r\n");
}

#[tokio::test]
async fn pipelined_pings_get_two_pongs() {
    let mut client = start_server().await;
    client
        .write_all(b"*1\r\n$4\r\nPING\r\n*1\r\n$4\r\nPING\r\n")
        .await
        .unwrap();
    assert_eq!(read_n(&mut client, 14).await, b"+PONG\r\n+PONG\r\n");
}

#[tokio::test]
async fn command_split_across_writes() {
    let mut client = start_server().await;
    client.write_all(b"*2\r\n$4\r\nEC").await.unwrap();
    client.flush().await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    client.write_all(b"HO\r\n$5\r\nhel").await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    client.write_all(b"lo\r\n").await.unwrap();

    assert_eq!(read_n(&mut client, 11).await, b"$5\r\nhello\r\n");
}

#[tokio::test]
async fn garbage_gets_protocol_error() {
    let mut client = start_server().await;
    client.write_all(b"?garbage\r\n").await.unwrap();
    let reply = read_n(&mut client, 1).await;
    assert!(reply.starts_with(b"-ERR Protocol error"));
}
