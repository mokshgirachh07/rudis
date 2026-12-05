use bytes::{BufMut, BytesMut};

use super::frame::Frame;

// append RESP encodinf of frame to out
pub fn encode(frame: &Frame, out: &mut BytesMut) {
    match frame {
        Frame::Simple(s) => {
            out.put_u8(b'+');
            out.put_slice(s.as_bytes());
            out.put_slice(b"\r\n");
        }
        Frame::Error(s) => {
            out.put_u8(b'-');
            out.put_slice(s.as_bytes());
            out.put_slice(b"\r\n");
        }
        Frame::Integer(n) => {
            out.put_u8(b':');
            out.put_slice(n.to_string().as_bytes());
            out.put_slice(b"\r\n");
        }
        Frame::Bulk(data) => {
            out.put_u8(b'$');
            out.put_slice(data.len().to_string().as_bytes());
            out.put_slice(b"\r\n");
            out.put_slice(data);
            out.put_slice(b"\r\n");
        }
        Frame::Null => out.put_slice(b"$-1\r\n"),
        Frame::Array(items) => {
            out.put_u8(b'*');
            out.put_slice(items.len().to_string().as_bytes());
            out.put_slice(b"\r\n");
            for item in items {
                encode(item, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(frame: Frame) -> Vec<u8> {
        let mut out = BytesMut::new();
        encode(&frame, &mut out);
        out.to_vec()
    }

    #[test]
    fn encodes_each_types() {
        assert_eq!(enc(Frame::ok()), b"+OK\r\n");
        assert_eq!(enc(Frame::error("ERR x")), b"-ERR x\r\n");
        assert_eq!(enc(Frame::Integer(-7)), b":-7\r\n");
        assert_eq!(enc(Frame::bulk(&b"hi"[..])), b"$2\r\nhi\r\n");
        assert_eq!(enc(Frame::Null), b"$-1\r\n");
        assert_eq!(
            enc(Frame::Array(vec![Frame::Integer(1), Frame::Null])),
            b"*2\r\n:1\r\n$-1\r\n"
        );
    }
}
