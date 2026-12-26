//! Compatibility boundary for the previous rustls-pemfile 2.2 parser.
//! Use the same official underlying rustls-pki-types parser and return every
//! section the old wrapper exposed. Do not select only certificates or keys:
//! that would silently hide mixed recognized material from callers' refusals.
use rustls_pki_types::pem::{self, SectionKind};
use std::io::Cursor;
use zeroize::Zeroizing;

/// The official PEM parser returns a Vec, including for private keys. Own
/// that same allocation in a guard before exposing the section to callers.
/// No Debug or Clone: malformed/mixed/duplicate decisions cannot log or copy
/// a decoded secret, and dropping a refused guard zeroizes its live bytes.
pub(crate) struct DecodedDer(Zeroizing<Vec<u8>>);
impl DecodedDer {
    fn new(der: Vec<u8>) -> Self {
        Self(Zeroizing::new(der))
    }

    /// Transfer the accepted allocation into the consuming rustls type.
    /// No intermediate byte copy; rustls then owns its lifetime.
    pub(crate) fn into_vec(mut self) -> Vec<u8> {
        std::mem::take(&mut *self.0)
    }

    #[cfg(test)]
    fn as_slice(&self) -> &[u8] {
        self.0.as_slice()
    }
}

pub(crate) fn sections(
    input: &[u8],
) -> impl Iterator<Item = Result<(SectionKind, DecodedDer), pem::Error>> + '_ {
    let mut reader = Cursor::new(input);
    std::iter::from_fn(move || loop {
        match pem::from_buf(&mut reader) {
            Ok(Some((kind, der))) => {
                let der = DecodedDer::new(der);
                match kind {
                    SectionKind::Certificate
                    | SectionKind::PublicKey
                    | SectionKind::RsaPrivateKey
                    | SectionKind::PrivateKey
                    | SectionKind::EcPrivateKey
                    | SectionKind::Crl
                    | SectionKind::Csr => return Some(Ok((kind, der))),
                    // The old wrapper ignored ECH and future unsupported labels.
                    // Preserve that behavior; recognized wrong types above are
                    // still returned and refused by certificate/key consumers.
                    _ => continue,
                }
            }
            Ok(None) => return None,
            Err(error) => return Some(Err(error)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Build intentionally synthetic one-byte sections from labels. These
    // are not credentials; the body is supplied explicitly by each test.
    fn synthetic_section(label: &str, body: &str) -> String {
        format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
    }

    #[test]
    fn pem_migration_exposes_all_legacy_recognized_sections_in_order() {
        let data = [
            synthetic_section("CERTIFICATE", "YQ=="),
            synthetic_section("ECHCONFIG", "Yg=="),
            synthetic_section("PRIVATE KEY", "Yw=="),
            synthetic_section("PUBLIC KEY", "ZA=="),
            synthetic_section("CERTIFICATE", "ZQ=="),
        ]
        .concat();
        let items = sections(data.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let expected = [
            (SectionKind::Certificate, &b"a"[..]),
            (SectionKind::PrivateKey, &b"c"[..]),
            (SectionKind::PublicKey, &b"d"[..]),
            (SectionKind::Certificate, &b"e"[..]),
        ];
        assert_eq!(items.len(), expected.len());
        for ((kind, der), (expected_kind, expected_bytes)) in items.iter().zip(expected) {
            assert_eq!(*kind, expected_kind);
            assert_eq!(der.as_slice(), expected_bytes);
        }
        // Items are still guarded until a consumer intentionally transfers a
        // recognized, accepted type. No post-free memory inspection.
    }

    #[test]
    fn pem_migration_guard_handoff_moves_same_allocation_without_copy() {
        // Synthetic bytes only. Verify ownership transfer retains the exact
        // allocation without reading freed memory or exposing actual keys.
        let raw = vec![0x41, 0x42, 0x43];
        let address = raw.as_ptr();
        let guard = DecodedDer::new(raw);
        assert_eq!(guard.as_slice().as_ptr(), address);
        let accepted = Zeroizing::new(guard.into_vec());
        assert_eq!(accepted.as_ptr(), address);
        assert_eq!(accepted.as_slice(), b"ABC");
    }

    #[test]
    fn pem_migration_refuses_malformed_trailing_recognized_section() {
        for malformed in [
            synthetic_section("CERTIFICATE", "!not-base64!"),
            format!("-----BEGIN {}-----\nYQ==\n", "PRIVATE KEY"),
            "-----BEGIN CERTIFICATE----\nYQ==\n-----END CERTIFICATE-----\n".to_owned(),
        ] {
            let mut input = synthetic_section("CERTIFICATE", "YQ==").into_bytes();
            input.extend_from_slice(malformed.as_bytes());
            let mut parsed = sections(&input);
            let (kind, der) = parsed.next().unwrap().unwrap();
            assert_eq!(kind, SectionKind::Certificate);
            assert_eq!(der.as_slice(), b"a");
            assert!(parsed.next().unwrap().is_err());
        }
    }
}
