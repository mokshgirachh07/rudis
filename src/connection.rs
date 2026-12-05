use bytes::{Buf, BytesMut};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream};

use crate::resp::encoder::encode;
use crate::resp::parser::{parse, ParseError};
use crate::resp::Frame;

#[derive(Debug, Error)]
pub enum ConnectionError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] ParseError),
    #[error("connection reset by peer mid-frame")]
    ResetMidFrame,
}

// TCP stream plus read buffer which speaks resp frames..
pub struct Connection {
    stream: TcpStream,
    buffer: BytesMut,
}

impl Connection {
    pub fn new(stream: TcpStream) -> Self {
        Connection {
            stream,
            buffer: BytesMut::with_capacity(4096),
        }
    }

    //Reading the nexxt conncection
    //Returns Ok(None) if client close connection cleanly..
    pub async fn read_frame(&mut self) -> Result<Option<Frame>, ConnectionError> {
        loop {
            //Maybe full bytes already buffered
            if let Some((frame, consumed)) = parse(&self.buffer)? {
                self.buffer.advance(consumed);
                return Ok(Some(frame));
            }

            let n = self.stream.read_buf(&mut self.buffer).await?;
            if n == 0 {
                return if self.buffer.is_empty() {
                    Ok(None)
                } else {
                    Err(ConnectionError::ResetMidFrame)
                };
            }
        }
    }

    //encode and send one frame
    pub async fn write_frame(&mut self, frame: &Frame) -> Result<(), ConnectionError> {
        let mut out = BytesMut::new();
        encode(frame, &mut out);
        self.stream.write_all(&out).await?;
        Ok(())
    }    
}
