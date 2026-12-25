//! Offline signed update validation, not an installer or update service.
//! No path, URL, network, OS mutation, embedded key or automatic action.
use ring::signature::{UnparsedPublicKey, ED25519};
use sha2::{Digest, Sha256};
use std::io::Read;
use zeroize::Zeroizing;

// Fixed, domain-separated binary manifest, distinct from TLS, backup or
// other signed data. Numeric fields are unsigned big endian. No alternate
// encodings, unknown fields, paths, URLs or embedded verification key.
const DOMAIN: &[u8] = b"DiskForge/UpdateManifest/v1\0";
const MANIFEST_LEN: usize = DOMAIN.len() + 2 + 16 + 8 + 32;
const MAX_UPDATE_BYTES: u64 = 256 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateTarget {
    DesktopWindowsX64,
    DesktopWindowsArm64,
    HomeCloudLinuxX64,
    HomeCloudLinuxArm64,
}
impl UpdateTarget {
    fn decode(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::DesktopWindowsX64),
            2 => Some(Self::DesktopWindowsArm64),
            3 => Some(Self::HomeCloudLinuxX64),
            4 => Some(Self::HomeCloudLinuxArm64),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateChannel {
    Stable,
    Preview,
}
impl UpdateChannel {
    fn decode(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Stable),
            2 => Some(Self::Preview),
            _ => None,
        }
    }
}
/// Numeric release version, with revision reserved for preview iterations.
/// Cross-channel migration is outside this contract; no semver strings or
/// symbolic tags can be interpreted as versions.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct UpdateVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub revision: u32,
}
impl UpdateVersion {
    fn valid(self, channel: UpdateChannel) -> bool {
        (self.major != 0 || self.minor != 0 || self.patch != 0)
            && match channel {
                UpdateChannel::Stable => self.revision == 0,
                UpdateChannel::Preview => self.revision > 0,
            }
    }
}
/// Trusted native/operator input. Provision the public key independently;
/// never infer it, target, channel or version floor from a manifest, its
/// companion files, a renderer, or an unverified server response.
/// `highest_seen` comes from trusted anti-rollback state; this module never
/// persists it or enables an update. A missing/untrusted floor is not authority.
pub struct UpdatePolicy {
    pub verification_key: [u8; 32],
    pub target: UpdateTarget,
    pub channel: UpdateChannel,
    pub installed: UpdateVersion,
    pub highest_seen: UpdateVersion,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateRefusal {
    Manifest,
    Signature,
    Scope,
    Version,
    Size,
    Integrity,
    Read,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpdateDescriptor {
    pub target: UpdateTarget,
    pub channel: UpdateChannel,
    pub version: UpdateVersion,
    pub size_bytes: u64,
    pub sha256: [u8; 32],
}
/// Content authentication and local read verification only. This type has no
/// authorizing role, no path or data handle, and cannot launch or install.
pub struct AuthenticatedUpdate(UpdateDescriptor);

/// The exact manifest is signed with Ed25519 by the separately provisioned
/// key. A valid signature alone does not grant authority: product/platform,
/// channel, trusted installed/highest version and size must match as well.
pub fn authenticate_manifest(
    manifest: &[u8],
    signature: &[u8],
    policy: &UpdatePolicy,
) -> Result<AuthenticatedUpdate, UpdateRefusal> {
    if manifest.len() != MANIFEST_LEN || !manifest.starts_with(DOMAIN) {
        return Err(UpdateRefusal::Manifest);
    }
    if signature.len() != 64
        || UnparsedPublicKey::new(&ED25519, &policy.verification_key)
            .verify(manifest, signature)
            .is_err()
    {
        return Err(UpdateRefusal::Signature);
    }
    let body = &manifest[DOMAIN.len()..];
    let target = UpdateTarget::decode(body[0]).ok_or(UpdateRefusal::Manifest)?;
    let channel = UpdateChannel::decode(body[1]).ok_or(UpdateRefusal::Manifest)?;
    if target != policy.target || channel != policy.channel {
        return Err(UpdateRefusal::Scope);
    }
    let component = |offset: usize| {
        u32::from_be_bytes(body[offset..offset + 4].try_into().expect("fixed length"))
    };
    let version = UpdateVersion {
        major: component(2),
        minor: component(6),
        patch: component(10),
        revision: component(14),
    };
    if !version.valid(channel)
        || !policy.installed.valid(channel)
        || !policy.highest_seen.valid(channel)
        || policy.highest_seen < policy.installed
        || version <= policy.highest_seen
    {
        return Err(UpdateRefusal::Version);
    }
    let size_bytes = u64::from_be_bytes(body[18..26].try_into().expect("fixed length"));
    if size_bytes == 0 || size_bytes > MAX_UPDATE_BYTES {
        return Err(UpdateRefusal::Size);
    }
    let sha256 = body[26..58].try_into().expect("fixed length");
    Ok(AuthenticatedUpdate(UpdateDescriptor {
        target,
        channel,
        version,
        size_bytes,
        sha256,
    }))
}
impl AuthenticatedUpdate {
    /// Consume an explicitly selected, revalidated reader (trusted caller
    /// owns its handle) and verify exact length, EOF and independent signed
    /// digest, in bounded chunks. No writes or automatic actions. The caller
    /// must keep the original handle and revalidate again before any future
    /// installation; the descriptor is not path or execution authority.
    /// A caller must supply a bounded-time local reader; no remote reading.
    pub fn verify_payload<R: Read>(self, mut source: R) -> Result<UpdateDescriptor, UpdateRefusal> {
        let mut remaining = self.0.size_bytes;
        let mut buffer = Zeroizing::new(vec![0u8; CHUNK]);
        let mut hasher = Sha256::new();
        while remaining != 0 {
            let limit = remaining.min(CHUNK as u64) as usize;
            let count = source
                .read(&mut buffer[..limit])
                .map_err(|_| UpdateRefusal::Read)?;
            if count == 0 || count > limit {
                return Err(UpdateRefusal::Size);
            }
            hasher.update(&buffer[..count]);
            remaining -= count as u64;
        }
        if source
            .read(&mut buffer[..1])
            .map_err(|_| UpdateRefusal::Read)?
            != 0
        {
            return Err(UpdateRefusal::Size);
        }
        if hasher.finalize().as_slice() != self.0.sha256 {
            return Err(UpdateRefusal::Integrity);
        }
        Ok(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use std::io::{self, Cursor};

    fn key() -> Ed25519KeyPair {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
    }
    const CURRENT: UpdateVersion = UpdateVersion {
        major: 1,
        minor: 2,
        patch: 3,
        revision: 0,
    };
    const NEW: UpdateVersion = UpdateVersion {
        major: 1,
        minor: 2,
        patch: 4,
        revision: 0,
    };
    fn policy(key: &Ed25519KeyPair) -> UpdatePolicy {
        UpdatePolicy {
            verification_key: key.public_key().as_ref().try_into().unwrap(),
            target: UpdateTarget::HomeCloudLinuxX64,
            channel: UpdateChannel::Stable,
            installed: CURRENT,
            highest_seen: CURRENT,
        }
    }
    fn manifest(
        target: u8,
        channel: u8,
        version: UpdateVersion,
        size: u64,
        hash: [u8; 32],
    ) -> Vec<u8> {
        let mut bytes = DOMAIN.to_vec();
        bytes.extend([target, channel]);
        for part in [
            version.major,
            version.minor,
            version.patch,
            version.revision,
        ] {
            bytes.extend(part.to_be_bytes());
        }
        bytes.extend(size.to_be_bytes());
        bytes.extend(hash);
        bytes
    }
    fn auth(
        key: &Ed25519KeyPair,
        bytes: &[u8],
        policy: &UpdatePolicy,
    ) -> Result<AuthenticatedUpdate, UpdateRefusal> {
        authenticate_manifest(bytes, key.sign(bytes).as_ref(), policy)
    }
    fn assert_refused(result: Result<AuthenticatedUpdate, UpdateRefusal>, expected: UpdateRefusal) {
        assert_eq!(result.err(), Some(expected));
    }
    // Real ephemeral Ed25519 keys, no deterministic secret or fixture key in
    // source. Verify signature tampering and separation of trusted scopes.
    #[test]
    fn authentic_manifest_refuses_tampering_wrong_key_scope_replay_and_bounds() {
        let key = key();
        let other = super::tests::key();
        let p = policy(&key);
        let digest: [u8; 32] = Sha256::digest(b"artifact").into();
        let valid = manifest(3, 1, NEW, 8, digest);
        let sig = key.sign(&valid);
        assert!(authenticate_manifest(&valid, sig.as_ref(), &p).is_ok());
        let mut changed = valid.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert_refused(
            authenticate_manifest(&changed, sig.as_ref(), &p),
            UpdateRefusal::Signature,
        );
        assert_refused(auth(&other, &valid, &p), UpdateRefusal::Signature);
        let mut changed_sig = sig.as_ref().to_vec();
        changed_sig[0] ^= 1;
        assert_refused(
            authenticate_manifest(&valid, &changed_sig, &p),
            UpdateRefusal::Signature,
        );
        assert_refused(
            authenticate_manifest(&valid, &changed_sig[..63], &p),
            UpdateRefusal::Signature,
        );
        let mut trailing = valid.clone();
        trailing.push(0);
        assert_refused(auth(&key, &trailing, &p), UpdateRefusal::Manifest);
        assert_refused(
            auth(&key, &valid[..valid.len() - 1], &p),
            UpdateRefusal::Manifest,
        );
        let mut wrong_domain = valid.clone();
        wrong_domain[0] ^= 1;
        assert_refused(auth(&key, &wrong_domain, &p), UpdateRefusal::Manifest);
        for target in [1, 2, 4] {
            assert_refused(
                auth(&key, &manifest(target, 1, NEW, 8, digest), &p),
                UpdateRefusal::Scope,
            );
        }
        assert_refused(
            auth(&key, &manifest(0, 1, NEW, 8, digest), &p),
            UpdateRefusal::Manifest,
        );
        assert_refused(
            auth(
                &key,
                &manifest(3, 2, UpdateVersion { revision: 1, ..NEW }, 8, digest),
                &p,
            ),
            UpdateRefusal::Scope,
        );
        assert_refused(
            auth(&key, &manifest(3, 0, NEW, 8, digest), &p),
            UpdateRefusal::Manifest,
        );
        for version in [
            CURRENT,
            UpdateVersion {
                major: 0,
                ..CURRENT
            },
            UpdateVersion { revision: 1, ..NEW },
        ] {
            assert_refused(
                auth(&key, &manifest(3, 1, version, 8, digest), &p),
                UpdateRefusal::Version,
            );
        }
        for size in [0, MAX_UPDATE_BYTES + 1, u64::MAX] {
            assert_refused(
                auth(&key, &manifest(3, 1, NEW, size, digest), &p),
                UpdateRefusal::Size,
            );
        }
        let advanced = UpdatePolicy {
            highest_seen: NEW,
            ..p
        };
        assert_refused(auth(&key, &valid, &advanced), UpdateRefusal::Version);
        let invalid_floor = UpdatePolicy {
            highest_seen: UpdateVersion {
                major: 0,
                ..CURRENT
            },
            ..advanced
        };
        assert_refused(auth(&key, &valid, &invalid_floor), UpdateRefusal::Version);
    }
    // Real incremental read; fixture refuses any unbounded read request.
    struct Bounded(Cursor<Vec<u8>>);
    impl Read for Bounded {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            assert!(out.len() <= CHUNK);
            let n = out.len().min(17_017);
            self.0.read(&mut out[..n])
        }
    }
    #[test]
    fn exact_signed_payload_verifies_and_short_extra_wrong_hash_refuse() {
        let key = key();
        let p = policy(&key);
        let artifact: Vec<u8> = (0..(CHUNK * 3 + 17)).map(|n| (n % 251) as u8).collect();
        let hash: [u8; 32] = Sha256::digest(&artifact).into();
        let m = manifest(3, 1, NEW, artifact.len() as u64, hash);
        let verify = |bytes| {
            auth(&key, &m, &p)
                .unwrap()
                .verify_payload(Bounded(Cursor::new(bytes)))
        };
        let receipt = verify(artifact.clone()).unwrap();
        assert_eq!(receipt.sha256, hash);
        assert_eq!(receipt.version, NEW);
        assert_eq!(receipt.size_bytes, artifact.len() as u64);
        assert_eq!(
            verify(artifact[..artifact.len() - 1].to_vec()),
            Err(UpdateRefusal::Size)
        );
        let mut extra = artifact.clone();
        extra.push(0);
        assert_eq!(verify(extra), Err(UpdateRefusal::Size));
        let mut tampered = artifact;
        tampered[0] ^= 1;
        assert_eq!(verify(tampered), Err(UpdateRefusal::Integrity));
        struct Failing;
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("not surfaced"))
            }
        }
        assert_eq!(
            auth(&key, &m, &p).unwrap().verify_payload(Failing),
            Err(UpdateRefusal::Read)
        );
    }
    #[test]
    fn separately_provisioned_preview_platform_verifies_only_new_revision() {
        let key = key();
        let installed = UpdateVersion { revision: 1, ..NEW };
        let candidate = UpdateVersion { revision: 2, ..NEW };
        let p = UpdatePolicy {
            target: UpdateTarget::DesktopWindowsArm64,
            channel: UpdateChannel::Preview,
            installed,
            highest_seen: installed,
            ..policy(&key)
        };
        let bytes = b"preview fixture";
        let hash = Sha256::digest(bytes).into();
        let m = manifest(2, 2, candidate, bytes.len() as u64, hash);
        assert_eq!(
            auth(&key, &m, &p)
                .unwrap()
                .verify_payload(Cursor::new(bytes))
                .unwrap()
                .target,
            UpdateTarget::DesktopWindowsArm64
        );
        assert_refused(
            auth(
                &key,
                &manifest(2, 2, installed, bytes.len() as u64, hash),
                &p,
            ),
            UpdateRefusal::Version,
        );
        assert_refused(
            auth(&key, &manifest(2, 2, NEW, bytes.len() as u64, hash), &p),
            UpdateRefusal::Version,
        );
    }
}
