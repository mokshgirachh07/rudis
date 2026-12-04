use rudis::server;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[tokio::test]
async fn ping_returns_pong() {
    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(server::run(listener));

    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(b"*1\r\n$4\r\nPING\r\n").await.unwrap();

    let mut buf = [0u8; 1024];
    let n = client.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"+PONG\r\n");
}
