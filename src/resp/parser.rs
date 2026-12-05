use bytes::Bytes;
use thiserror::Error;

use super::frame::Frame;

const MAX_BULK_LEN: i64 = 512 * 1024 * 1024; // 512MB
const MAX_ARRAY_LEN: i64 = 1024 * 1024;
const MAX_DEPTH: usize = 32;

#[derive(Debug, Error, PartialEq)]
pub enum ParseError {
    #[error("invalid type byte: {0:#04x}")]
    InvalidType(u8),
    #[error("invalid integer")]
    InvalidInteger,
    #[error("invalid length")]
    InvalidLength,
    #[error("bulk string not terminated by CRLF")]
    MissingCrlf,
    #[error("invalid UTF-8 in simple string or error")]
    InvalidUtf8,
    #[error("frame nested too deeply")]
    TooDeep,
}

pub fn parse(buf: &[u8]) -> Result<Option<(Frame, usize)>, ParseError> {
    parse_at(buf, 0, 0)
}

fn parse_at(
    buf: &[u8],
    pos: usize,
    depth: usize,
) -> Result<Option<(Frame, usize)>, ParseError> {
    if depth > MAX_DEPTH {
        return Err(ParseError::TooDeep);
    }
    let Some(&kind) = buf.get(pos) else {
        return Ok(None);
    };
    let pos = pos + 1;

    match kind {
        b'+' => {
            let Some((line, next)) = read_line(buf, pos) else {
                return Ok(None);
            };
            let s utf8(line)?;
            Ok(Some((Frame::Simple(s), next)))
        }

        b'-' => {
            let Some((line, next)) = read_line(buf, pos) else {
                return Ok(None);
            };
            let s = utf8(line)?;
            Ok(Some((Frame::Error(s), next)))
        }

        b':' => {
            let Some((line, next)) = read_line(buf, pos) else {
                return Ok(None);
            };
            Ok(Some((Frame::Integer(parse_i64(line)?), next)))
        }

        b'$' => {
            let Some((line, next)) = read_line(buf, pos) else {
                return Ok(None);
            };
            let len = parse_i64(line).map_err(|_| ParseError::InvalidLength)?;
            if len == -1 {
                return Ok(Some((Frame::Null, next)));
            }
            if !(0..=MAX_BULK_LEN).contains(&len) {
                return Err(ParseError::InvalidLength);

            }
            let len = len as usize;
            let end = next + len; // end of the payload
            if buf.len() < end + 2 {
                return Ok(None); // payload or CRLF fully nhi aayein
            }
            if &buf[end..end + 2] != b"\r\n" {
                return Err(ParseError::MissingCrlf);
            }
            let data = Bytes::copy_from_slice(&buf[next..end]);
            Ok(Some((Frame::Bulk(data), end + 2)))
        }

        b'*' => {
            let Some((line, next)) = read_line(buf, pos) else {
                return Ok(None);
            };
            let count = parse_i64(line).map_err(|_| ParseError::InvalidLength)?;
            if count == -1 {
                return Ok(Some((Frame::Null, next)));
            }
            if !(0..=MAX_ARRAY_LEN).contains(&count) {
                return Err(ParseError::InvalidLength);
            }
            let count = count as usize;

            // cap pre-allocation
            let mut items = Vec::with_capacity(count.min(1024));
            let mut cursor = next;
            for _ in 0..count {
                match parse_at(buf, cursor, depth + 1)? {
                    Some((frame, after)) => {
                        items.push(frame);
                        cursor = after;
                    }
                    None => return Ok(None),
                }
            }
            Ok(Some((Frame::Array(items), cursor)))
        }
        other => Err(ParseError::InvalidType(other)),
    }
}

fn read_line(buf: &[u8], pos: usize) -> Option<(&[u8], usize)> {
    let rest = &buf[pos..];
    let idx = rest.windows(2).position(|w| w == b"\r\n")?;
    Some((&rest[..idx], pos + idx + 2))
}

fn parse_i64(line: &[u8]) -> Result<i64, ParseError> {
    std::str::from_utf8(line)
        .map_err(|_| ParseError::InvalidInteger)?
        .parse::<i64>()
        .map_err(|_| ParseError::InvalidInteger)
}

fn utf8(line: &[u8]) -> Result<String, ParseError> {
    String::from_utf8(line.to_vec()).map_err(|_| ParseError::InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(buf: &[u8]) -> (Frame, usize) {
        parse(buf).unwrap().unwrap()
    }

    #[test]
    fn simple_string() {
        assert_eq!(ok(b"+OK\r\n"), (Frame::Simple("OK".into()), 5));
    }

    #[test]
    fn error() {
        assert_eq!(ok(b"-ERR bad\r\n"), (Frame::Error("ERR bad".into()), 10));
    }

    #[test]
    fn integers() {
        assert_eq!(ok(b":1000\r\n"), (Frame::Integer(1000), 7));
        assert_eq!(ok(b":-42\r\n"), (Frame::Integer(-42), 6));
    }

    #[test]
    fn bulk_string() {
        assert_eq!(ok(b"$5\r\nhello\r\n"), (Frame::bulk(&b"hello"[..]), 11));
    }

    #[test]
    fn empty_bulk_string() {
        assert_eq!(ok(b"$0\r\n\r\n"), (Frame::bulk(&b""[..]), 6));
    }

    #[test]
    fn bulk_string_containing_crlf() {
        // Length-prefixed, so the payload may contain \r\n.
        assert_eq!(ok(b"$4\r\na\r\nb\r\n"), (Frame::bulk(&b"a\r\nb"[..]), 10));
    }

    #[test]
    fn null_bulk() {
        assert_eq!(ok(b"$-1\r\n"), (Frame::Null, 5));
    }

    #[test]
    fn array_of_bulks() {
        let (frame, n) = ok(b"*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n");
        assert_eq!(
            frame,
            Frame::Array(vec![Frame::bulk(&b"GET"[..]), Frame::bulk(&b"foo"[..])])
        );
        assert_eq!(n, 22);
    }

    #[test]
    fn nested_array() {
        let (frame, _) = ok(b"*2\r\n*1\r\n:1\r\n:2\r\n");
        assert_eq!(
            frame,
            Frame::Array(vec![
                Frame::Array(vec![Frame::Integer(1)]),
                Frame::Integer(2)
            ])
        );
    }

    #[test]
    fn empty_array_and_null_array() {
        assert_eq!(ok(b"*0\r\n"), (Frame::Array(vec![]), 4));
        assert_eq!(ok(b"*-1\r\n"), (Frame::Null, 5));
    }

    #[test]
    fn incomplete_returns_none() {
        for partial in [
            &b""[..],
            b"+OK",
            b"+OK\r",
            b":12",
            b"$5\r\nhel",
            b"$5\r\nhello",
            b"$5\r\nhello\r",
            b"*2\r\n$3\r\nGET\r\n",
            b"*2\r\n$3\r\nGET\r\n$3\r\nfo",
        ] {
            assert_eq!(parse(partial), Ok(None), "input: {:?}", partial);
        }
    }

    #[test]
    fn only_consumes_one_frame() {
        // Two pipelined frames: we get the first and its length.
        let (frame, n) = ok(b"+A\r\n+B\r\n");
        assert_eq!(frame, Frame::Simple("A".into()));
        assert_eq!(n, 4);
    }

    #[test]
    fn invalid_inputs() {
        assert_eq!(parse(b"?foo\r\n"), Err(ParseError::InvalidType(b'?')));
        assert_eq!(parse(b":abc\r\n"), Err(ParseError::InvalidInteger));
        assert_eq!(parse(b"$-5\r\n"), Err(ParseError::InvalidLength));
        assert_eq!(parse(b"$3\r\nabcXY"), Err(ParseError::MissingCrlf));
        assert_eq!(parse(b"*99999999999\r\n"), Err(ParseError::InvalidLength));
    }

    #[test]
    fn too_deep() {
        let input = "*1\r\n".repeat(100);
        assert_eq!(parse(input.as_bytes()), Err(ParseError::TooDeep));
    }
}