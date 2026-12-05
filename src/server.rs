use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, error, info};

use crate::connection::{Connection, ConnectionError};
use crate::resp::Frame;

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

async fn handle_connection(socket: TcpStream) -> Result<(), ConnectionError> {
    let mut conn = Connection::new(socket);

    loop {
        match conn.read_frame().await {
            Ok(Some(frame)) => {
                debug!(?frame, "received");
                let response = respond(frame);
                conn.write_frame(&response).await?;
            }
            Ok(None) => return Ok(()), // clean disconnect
            Err(ConnectionError::Protocol(e)) => {
                // Tell the client what they did wrong, then hang up.
                let msg = Frame::error(format!("ERR Protocol error: {e}"));
                let _ = conn.write_frame(&msg).await;
                return Err(ConnectionError::Protocol(e));
            }
            Err(e) => return Err(e),
        }
    }
}

fn respond(frame: Frame) -> Frame {
    let Frame::Array(parts) = frame else {
        return Frame::error("ERR expected array of bulk strings");
    };

    match parts.as_slice() {
        [Frame::Bulk(cmd)] if cmd.eq_ignore_ascii_case(b"PING") => Frame::Simple("PONG".into()),
        [Frame::Bulk(cmd), Frame::Bulk(arg)] if cmd.eq_ignore_ascii_case(b"PING") => {
            Frame::Bulk(arg.clone())
        }
        [Frame::Bulk(cmd), Frame::Bulk(arg)] if cmd.eq_ignore_ascii_case(b"ECHO") => {
            Frame::Bulk(arg.clone())
        }
        _ => Frame::error("ERR unknown command or wrong arguments"),
    }
}
