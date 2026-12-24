//! Verified restoration on artificial payloads only. No encryption or
//! provider claims; no runtime connection, real backup or publication API.
use super::contract::{Method, Name, Observation, Refusal, MAX_CHUNK_BYTES, MAX_OBJECT_BYTES};
use super::transport::MockTransport;
use diskforge_domain::syncforge::sync_contract::{Digest as HashLabel, Identifier};
use sha2::{Digest, Sha256};

fn sha256(bytes: &[u8]) -> HashLabel {
    let hash: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    HashLabel::new(&hash).expect("SHA256 hex")
}

// Trust is confined to the synthetic caller. A real manifest must separately
// authenticate provenance and version. Do not construct it from remote payload.
pub struct Expected {
    name: Name,
    version: Identifier,
    size: u64,
    hash: HashLabel,
}
impl Expected {
    pub fn new(
        name: Name,
        version: Identifier,
        size: u64,
        hash: HashLabel,
    ) -> Result<Self, Refusal> {
        if size > MAX_OBJECT_BYTES || name.segments().len() < 2 {
            return Err(Refusal::Limit);
        }
        Ok(Self {
            name,
            version,
            size,
            hash,
        })
    }
}

// Bounded, complete in-memory verification. No bytes returned on refusal.
// The future production restore still needs guarded local publication.
pub fn verify_restore(
    transport: &mut MockTransport,
    request: &Observation,
    expected: &Expected,
) -> Result<Vec<u8>, Refusal> {
    if request.method != Method::Read || request.path != expected.name {
        return Err(Refusal::Scope);
    }
    let parts = expected.name.segments();
    let parent: Vec<&str> = parts[..parts.len() - 1]
        .iter()
        .map(String::as_str)
        .collect();
    let mut list = request.clone();
    list.method = Method::List;
    list.path = Name::new(&parent)?;
    let observed = transport
        .list_files(&list)?
        .into_iter()
        .find(|item| item.name == expected.name)
        .ok_or(Refusal::NotFound)?;
    if observed.version != expected.version || observed.bytes != expected.size {
        return Err(Refusal::Version);
    }
    let mut restored = Vec::with_capacity(expected.size as usize);
    if expected.size == 0 {
        restored = transport.read(request, &expected.version, 0, 0)?;
    }
    while restored.len() < expected.size as usize {
        let offset = restored.len() as u64;
        let len = (expected.size - offset).min(MAX_CHUNK_BYTES);
        let chunk = transport.read(request, &expected.version, offset, len)?;
        if chunk.len() as u64 != len {
            return Err(Refusal::Integrity);
        }
        restored.extend(chunk);
    }
    if restored.len() as u64 != expected.size || sha256(&restored) != expected.hash {
        return Err(Refusal::Integrity);
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::tests::{grant, id, request};
    use crate::transport::tests::object;
    use std::{
        fs::{self, OpenOptions},
        io::{ErrorKind, Write},
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    // No operator path accepted. Only a fresh temp directory and literal
    // names are used. Never delete or overwrite a remote or existing file.
    struct LocalFixture(PathBuf);
    impl LocalFixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "diskforge-homecloud-fixture-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn write_original(&self, bytes: &[u8]) {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(self.0.join("original.bin"))
                .unwrap();
            file.write_all(bytes).unwrap();
        }

        fn publish(&self, verified: &[u8]) -> Result<(), ErrorKind> {
            // Test-only publication; explicit fresh target, no fallback on conflict.
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(self.0.join("restored.bin"))
                .map_err(|e| e.kind())?;
            file.write_all(verified).map_err(|e| e.kind())
        }
    }
    impl Drop for LocalFixture {
        fn drop(&mut self) {
            // Only unique synthetic paths; never recursively delete any tree.
            let _ = fs::remove_file(self.0.join("original.bin"));
            let _ = fs::remove_file(self.0.join("restored.bin"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    fn setup(
        original: &[u8],
        returned: &[u8],
        version: &str,
        quota: u64,
    ) -> (MockTransport, Expected, Observation) {
        let request = request(Method::Read);
        let expected = Expected::new(
            request.path.clone(),
            id("v1"),
            original.len() as u64,
            sha256(original),
        )
        .unwrap();
        let transport = MockTransport::new(
            grant(quota),
            vec![object(
                &["shared", "backups", "data.txt"],
                version,
                returned,
            )],
        )
        .unwrap();
        (transport, expected, request)
    }

    #[test]
    fn actual_synthetic_local_restore_has_equal_sha256_and_distinct_target() {
        let original = vec![0xA7u8; (MAX_CHUNK_BYTES + 7) as usize];
        let f = LocalFixture::new();
        f.write_original(&original);
        let (mut t, e, r) = setup(&original, &original, "v1", original.len() as u64);
        let verified = verify_restore(&mut t, &r, &e).unwrap();
        f.publish(&verified).unwrap();
        let before = fs::read(f.0.join("original.bin")).unwrap();
        let after = fs::read(f.0.join("restored.bin")).unwrap();
        assert_eq!(before, original);
        assert_eq!(after, before);
        assert_eq!(sha256(&after), e.hash);
        assert_eq!(t.meter().bytes, original.len() as u64);
        assert_eq!(t.meter().requests, 3); // one list and two explicit ranges.
        assert_eq!(f.publish(b"wrong"), Err(ErrorKind::AlreadyExists));
        assert_eq!(fs::read(f.0.join("restored.bin")).unwrap(), original);
    }
    #[test]
    fn same_length_corruption_refused_before_any_local_publication() {
        let original = b"fixture-data";
        let f = LocalFixture::new();
        f.write_original(original);
        let (mut t, e, r) = setup(original, b"fixture-DATA", "v1", 32);
        assert_eq!(verify_restore(&mut t, &r, &e), Err(Refusal::Integrity));
        assert!(!f.0.join("restored.bin").exists());
        assert_eq!(fs::read(f.0.join("original.bin")).unwrap(), original);
    }
    #[test]
    fn stale_version_and_length_mismatch_refused_without_reading_payload() {
        let original = b"abc";
        for (remote, version) in [
            (&b"abc"[..], "v2"),
            (&b"ab"[..], "v1"),
            (&b"abcd"[..], "v1"),
        ] {
            let (mut t, e, r) = setup(original, remote, version, 32);
            assert_eq!(verify_restore(&mut t, &r, &e), Err(Refusal::Version));
            assert_eq!(t.meter().bytes, 0);
        }
    }
    #[test]
    fn quota_revocation_and_offline_never_return_partial_restore() {
        let original = vec![1; (MAX_CHUNK_BYTES + 4) as usize];
        let (mut t, e, r) = setup(&original, &original, "v1", MAX_CHUNK_BYTES);
        assert_eq!(verify_restore(&mut t, &r, &e), Err(Refusal::Quota));
        assert_eq!(t.meter().bytes, MAX_CHUNK_BYTES);
        let (mut t, e, r) = setup(&original, &original, "v1", original.len() as u64);
        t.set_online(false);
        assert_eq!(verify_restore(&mut t, &r, &e), Err(Refusal::Offline));
        t.set_online(true);
        t.revoke();
        assert_eq!(
            verify_restore(&mut t, &r, &e),
            Err(Refusal::ExpiredOrRevoked)
        );
    }
    #[test]
    fn exact_path_and_empty_file_are_verified() {
        let (mut t, e, mut r) = setup(b"", b"", "v1", 0);
        assert_eq!(verify_restore(&mut t, &r, &e), Ok(vec![]));
        r.path = Name::new(&["shared", "backups", "other.txt"]).unwrap();
        assert_eq!(verify_restore(&mut t, &r, &e), Err(Refusal::Scope));
    }
}
