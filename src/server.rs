use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, error, info};

// accepts conncetion and spawns a nes task per client
pub async fn run(listener: TcpListener) -> std::io::Result<()> {
    loop {
        let (socket, addr) = listener.accept().await?;
        info!(%addr, "Client Connected");

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket).await {
                error!(%addr, error = %e, "connection error");
            }
            info!(%addr, "client disconnected");
        });
    }
}

//+PONG reply ke liye hai ye
async fn handle_connection(mut socket: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];

    loop {
        let n = socket.read(&mut buf).await?;

        if n == 0 {
            return Ok(()); //client ne conncetion close kardiya
        }
        debug!(bytes = n, data = ?&buf[..n], "received");

        socket.write_all(b"+PONG\r\n").await?;
    }
}
