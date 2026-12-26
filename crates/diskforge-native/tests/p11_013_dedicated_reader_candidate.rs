//! Actual byte-frame reader tests, with synthetic contents and expectations.
//! No process invocation, filesystem access, UI, authenticated OS association.
#[path = "../examples/controlled_text_reader_candidate.rs"]
mod candidate;

use candidate::{Expectation, ReaderSession, Refusal, FRAME_MAGIC, HEADER_BYTES, MAX_TEXT_BYTES};
use sha2::{Digest, Sha256};

const NONCE: [u8; 16] = [7; 16];

fn expected(body: &[u8]) -> Expectation {
    Expectation {
        nonce: NONCE,
        length: body.len(),
        digest: Sha256::digest(body).into(),
    }
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut bytes = FRAME_MAGIC.to_vec();
    bytes.extend_from_slice(&NONCE);
    bytes.extend_from_slice(&(body.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&expected(body).digest);
    bytes.extend_from_slice(body);
    bytes
}

#[test]
fn p11_013_receiver_accepts_inert_literal_content_and_owned_copy() {
    let body = "été\r\n\t<script>literal</script>\nhttps://example.invalid".as_bytes();
    let mut bytes = frame(body);
    let mut session = ReaderSession::new(expected(body)).unwrap();
    let (document, ack) = session.accept(&bytes).unwrap();
    bytes.fill(0);
    assert_eq!(document.plain_text().as_bytes(), body);
    assert_eq!(ack.nonce, NONCE);
    assert_eq!(ack.length, body.len());
    assert_eq!(ack.digest, expected(body).digest);
    assert!(matches!(session.accept(&frame(body)), Err(Refusal::Spent)));
}

#[test]
fn p11_013_receiver_accepts_zero_and_max_length_only() {
    for body in [vec![], vec![b'x'; MAX_TEXT_BYTES]] {
        let mut session = ReaderSession::new(expected(&body)).unwrap();
        let (document, ack) = session.accept(&frame(&body)).unwrap();
        assert_eq!(ack.length, body.len());
        assert_eq!(document.plain_text().as_bytes(), body);
    }
    let body = vec![b'x'; MAX_TEXT_BYTES + 1];
    assert!(matches!(
        ReaderSession::new(expected(&body)),
        Err(Refusal::InvalidExpectation)
    ));
    let mut session = ReaderSession::new(expected(b"")).unwrap();
    assert!(matches!(session.accept(&frame(&body)), Err(Refusal::Size)));
}

#[test]
fn p11_013_receiver_rejects_truncation_trailing_concatenation_and_bad_version() {
    let body = b"abc";
    let good = frame(body);
    for end in 0..good.len() {
        let mut session = ReaderSession::new(expected(body)).unwrap();
        assert!(session.accept(&good[..end]).is_err());
        assert!(matches!(session.accept(&good), Err(Refusal::Spent)));
    }
    let mut extended = good.clone();
    extended.push(0);
    let mut repeated = good.clone();
    repeated.extend_from_slice(&good);
    let mut bad_version = good.clone();
    bad_version[7] = b'2';
    let mut huge_length = good.clone();
    huge_length[24..28].copy_from_slice(&u32::MAX.to_be_bytes());
    for bytes in [extended, repeated, bad_version, huge_length] {
        let mut session = ReaderSession::new(expected(body)).unwrap();
        assert!(session.accept(&bytes).is_err());
        assert!(matches!(session.accept(&good), Err(Refusal::Spent)));
    }
}

#[test]
fn p11_013_receiver_rejects_nonce_and_independent_digest_mismatch() {
    let body = b"abc";
    let original = frame(body);
    let mut wrong_nonce = original.clone();
    wrong_nonce[8] ^= 0x80;
    let mut wrong_hash = original.clone();
    wrong_hash[28] ^= 0x80;
    let mut wrong_payload = original.clone();
    wrong_payload[HEADER_BYTES] ^= 0x01;
    // A changed but self-consistent frame still disagrees with the
    // separately expected original snapshot digest.
    let self_consistent = frame(b"xyz");
    for (bytes, error) in [
        (wrong_nonce, Refusal::Nonce),
        (wrong_hash, Refusal::Digest),
        (wrong_payload, Refusal::Digest),
        (self_consistent, Refusal::Digest),
    ] {
        let mut session = ReaderSession::new(expected(body)).unwrap();
        assert!(matches!(session.accept(&bytes), Err(e) if e == error));
        assert!(matches!(session.accept(&original), Err(Refusal::Spent)));
    }
    assert!(matches!(
        ReaderSession::new(Expectation {
            nonce: [0; 16],
            ..expected(body)
        }),
        Err(Refusal::InvalidExpectation)
    ));
    assert!(matches!(
        ReaderSession::new(Expectation {
            digest: [0; 32],
            ..expected(body)
        }),
        Err(Refusal::InvalidExpectation)
    ));
}

#[test]
fn p11_013_receiver_rejects_utf8_controls_bidi_even_with_matching_hash() {
    for body in [
        vec![0xff],
        vec![0xc0, 0x80],
        b"nul\0".to_vec(),
        b"\x1b[31m".to_vec(),
        "\u{0085}".as_bytes().to_vec(),
        "\u{202e}".as_bytes().to_vec(),
        "\u{2066}".as_bytes().to_vec(),
        "\u{2028}".as_bytes().to_vec(),
        "\u{feff}".as_bytes().to_vec(),
        "\u{200d}".as_bytes().to_vec(),
    ] {
        let mut session = ReaderSession::new(expected(&body)).unwrap();
        let bytes = frame(&body);
        assert!(matches!(session.accept(&bytes), Err(Refusal::Text)));
        assert!(matches!(session.accept(&bytes), Err(Refusal::Spent)));
    }
}
