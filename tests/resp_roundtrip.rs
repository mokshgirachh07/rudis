use bytes::{Bytes, BytesMut};
use proptest::prelude::*;
use rudis::resp::Frame;
use rudis::resp::encoder::encode;
use rudis::resp::parser::parse;

fn arb_frame() -> impl Strategy<Value = Frame> {
    let leaf = prop_oneof![
        "[a-zA-Z0-9 ]{0,16}".prop_map(Frame::Simple),
        "[a-zA-Z0-9 ]{0,16}".prop_map(Frame::Error),
        any::<i64>().prop_map(Frame::Integer),
        prop::collection::vec(any::<u8>(), 0..32).prop_map(|v| Frame::Bulk(Bytes::from(v))),
        Just(Frame::Null),
    ];
    leaf.prop_recursive(3, 32, 4, |inner| {
        prop::collection::vec(inner, 0..4).prop_map(Frame::Array)
    })
}

proptest! {
    // encode then parse gives back the same frame, using every byte.
    #[test]
    fn roundtrip(frame in arb_frame()) {
        let mut buf = BytesMut::new();
        encode(&frame, &mut buf);
        let (parsed, used) = parse(&buf).unwrap().unwrap();
        prop_assert_eq!(parsed, frame);
        prop_assert_eq!(used, buf.len());
    }


    #[test]
    fn prefixes_are_incomplete(frame in arb_frame()) {
        let mut buf = BytesMut::new();
        encode(&frame, &mut buf);
        for cut in 0..buf.len() {
            prop_assert_eq!(parse(&buf[..cut]), Ok(None));
        }
    }

    /// The parser must never panic on arbitrary bytes.
    #[test]
    fn never_panics(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
        let _ = parse(&bytes);
    }
}
