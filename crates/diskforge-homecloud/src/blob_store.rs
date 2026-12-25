//! Linux-only direct local stage, no ambient path, no transport, no publication.
//! Requires a dedicated service-owned, non-shared 0700 directory capability.
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::fs::{Dir, File, Metadata, MetadataExt, OpenOptions, OpenOptionsExt};
use diskforge_domain::homecloud::contract::BlobId;
use diskforge_domain::syncforge::sync_contract::Digest;
use rand_core::{OsRng, RngCore};
use sha2::{Digest as ShaDigest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};

use crate::storage_limits::MAX_BLOB_BYTES;
const BUFFER: usize = 64 * 1024;

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub enum BlobError {
    Refused,
    Collision,
    Limit,
    Interrupted,
    Integrity,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Identity {
    device: u64,
    inode: u64,
}

fn identity(meta: &Metadata) -> Identity {
    Identity {
        device: meta.dev(),
        inode: meta.ino(),
    }
}

pub(crate) struct PendingBlob {
    pub(crate) id: BlobId,
    file: File,
    identity: Identity,
    pub(crate) expected: u64,
    pub(crate) written: u64,
    pub(crate) poisoned: bool,
    stream_hash: Sha256,
}

pub(crate) struct BlobStore {
    root: Dir,
    root_identity: Identity,
}

impl BlobStore {
    pub(crate) fn from_dir(root: Dir) -> Result<Self, BlobError> {
        let meta = root.dir_metadata().map_err(|_| BlobError::Unavailable)?;
        if !meta.is_dir()
            || meta.mode() & 0o777 != 0o700
            || meta.uid() != rustix::process::geteuid().as_raw()
        {
            return Err(BlobError::Refused);
        }
        let root_identity = identity(&meta);
        Ok(Self {
            root,
            root_identity,
        })
    }

    fn check_root(&self) -> Result<(), BlobError> {
        let meta = self
            .root
            .dir_metadata()
            .map_err(|_| BlobError::Unavailable)?;
        if !meta.is_dir()
            || identity(&meta) != self.root_identity
            || meta.mode() & 0o777 != 0o700
            || meta.uid() != rustix::process::geteuid().as_raw()
        {
            return Err(BlobError::Refused);
        }
        Ok(())
    }

    pub(crate) fn same_root(&self, other: &Self) -> bool {
        self.root_identity == other.root_identity
    }
    /// Metadata-only, descriptor-relative disjoint-root check for the
    /// separate observation journal. Reject either root being the other
    /// root or its ancestor; no parent contents, names or writable
    /// capability are exposed. A bounded/unknown walk is a refusal.
    pub(crate) fn disjoint_root(&self, other: &Self) -> Result<bool, BlobError> {
        self.check_root()?;
        other.check_root()?;
        fn has_ancestor(store: &BlobStore, target: Identity) -> Result<bool, BlobError> {
            use rustix::fs::{openat, Mode, OFlags};
            let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mut cursor = openat(&store.root, ".", flags, Mode::empty())
                .map_err(|_| BlobError::Unavailable)?;
            let mut current = store.root_identity;
            for _ in 0..64 {
                let stat = rustix::fs::fstat(&cursor).map_err(|_| BlobError::Unavailable)?;
                if (stat.st_dev as u64, stat.st_ino as u64) != (current.device, current.inode) {
                    return Err(BlobError::Refused);
                }
                if current == target {
                    return Ok(true);
                }
                let parent = openat(&cursor, "..", flags, Mode::empty())
                    .map_err(|_| BlobError::Unavailable)?;
                let stat = rustix::fs::fstat(&parent).map_err(|_| BlobError::Unavailable)?;
                let next = Identity {
                    device: stat.st_dev as u64,
                    inode: stat.st_ino as u64,
                };
                if current == next {
                    return Ok(false);
                }
                cursor = parent;
                current = next;
            }
            Err(BlobError::Refused)
        }
        Ok(!has_ancestor(self, other.root_identity)? && !has_ancestor(other, self.root_identity)?)
    }
    pub(crate) fn empty_root(&self) -> Result<bool, BlobError> {
        self.check_root()?;
        match self
            .root
            .entries()
            .map_err(|_| BlobError::Unavailable)?
            .next()
        {
            Some(Ok(_)) => Ok(false),
            Some(Err(_)) => Err(BlobError::Unavailable),
            None => Ok(true),
        }
    }
    pub(crate) fn matches_inventory(
        &self,
        ids: impl Iterator<Item = BlobId>,
    ) -> Result<bool, BlobError> {
        self.check_root()?;
        let mut names = std::collections::BTreeSet::new();
        for id in ids {
            if !names.insert(Self::internal_name(&id, "blob")?) {
                return Ok(false);
            }
        }
        for item in self.root.entries().map_err(|_| BlobError::Unavailable)? {
            let entry = item.map_err(|_| BlobError::Unavailable)?;
            let raw = entry.file_name();
            let Some(name) = raw.to_str() else {
                return Ok(false);
            };
            if !names.remove(name) {
                return Ok(false);
            }
        }
        Ok(names.is_empty())
    }
    pub(crate) fn capacity(&self) -> Result<(u64, u64), BlobError> {
        self.check_root()?;
        let stats = rustix::fs::fstatvfs(&self.root).map_err(|_| BlobError::Unavailable)?;
        if stats.f_frsize == 0 || stats.f_bavail > stats.f_blocks {
            return Err(BlobError::Unavailable);
        }
        let total = stats
            .f_blocks
            .checked_mul(stats.f_frsize)
            .ok_or(BlobError::Limit)?;
        let available = stats
            .f_bavail
            .checked_mul(stats.f_frsize)
            .ok_or(BlobError::Limit)?;
        Ok((total, available))
    }
    /// An unnamed, unlinked upload verification spool. Linux O_TMPFILE
    /// is scoped to the already checked private directory capability; EXCL
    /// prevents linking the unnamed inode into the filesystem. Drop closes
    /// the only descriptor; there is no name to remove or recover. An
    /// unsupported filesystem is a refusal, never an ambient-path fallback.
    #[cfg(feature = "loopback-server")]
    pub(crate) fn anonymous_upload_spool(&self) -> Result<std::fs::File, BlobError> {
        use rustix::fs::{openat, Mode, OFlags};
        use std::os::unix::fs::MetadataExt as _;
        self.check_root()?;
        let fd = openat(
            &self.root,
            ".",
            OFlags::TMPFILE | OFlags::EXCL | OFlags::RDWR | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|_| BlobError::Unavailable)?;
        let file = std::fs::File::from(fd);
        let meta = file.metadata().map_err(|_| BlobError::Unavailable)?;
        if !meta.is_file()
            || meta.dev() != self.root_identity.device
            || meta.uid() != rustix::process::geteuid().as_raw()
            || meta.nlink() != 0
            || meta.mode() & 0o777 != 0o600
            || meta.len() != 0
        {
            return Err(BlobError::Refused);
        }
        self.check_root()?;
        Ok(file)
    }

    // Server-generated opaque names, exact lower hex only; no supplied path.
    pub(crate) fn fresh_id() -> Result<BlobId, BlobError> {
        let mut bytes = [0u8; 16];
        OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|_| BlobError::Unavailable)?;
        let text: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        BlobId::new(&text).map_err(|_| BlobError::Unavailable)
    }

    fn internal_name(id: &BlobId, suffix: &str) -> Result<String, BlobError> {
        let text = id.as_str();
        if text.len() != 32
            || !text
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(BlobError::Refused);
        }
        Ok(format!("blob-{text}.{suffix}"))
    }

    pub(crate) fn stage(&self, id: BlobId, expected: u64) -> Result<PendingBlob, BlobError> {
        self.check_root()?;
        if expected > MAX_BLOB_BYTES {
            return Err(BlobError::Limit);
        }
        let name = Self::internal_name(&id, "part")?;
        let mut options = OpenOptions::new();
        options
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .follow(FollowSymlinks::No);
        let file = self.root.open_with(name, &options).map_err(|err| {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                BlobError::Collision
            } else {
                BlobError::Unavailable
            }
        })?;
        let meta = file.metadata().map_err(|_| BlobError::Unavailable)?;
        let identity = identity(&meta);
        let pending = PendingBlob {
            id,
            file,
            identity,
            expected,
            written: 0,
            poisoned: false,
            stream_hash: Sha256::new(),
        };
        self.check_pending(&pending)?;
        Ok(pending)
    }

    fn check_pending(&self, pending: &PendingBlob) -> Result<(), BlobError> {
        self.check_root()?;
        let file = pending
            .file
            .metadata()
            .map_err(|_| BlobError::Unavailable)?;
        let name = Self::internal_name(&pending.id, "part")?;
        let path = self
            .root
            .symlink_metadata(&name)
            .map_err(|_| BlobError::Refused)?;
        if !file.is_file()
            || !path.is_file()
            || identity(&file) != pending.identity
            || identity(&path) != pending.identity
            || file.dev() != self.root_identity.device
            || file.nlink() != 1
            || path.nlink() != 1
            || file.mode() & 0o777 != 0o600
            || file.len() != pending.written
            || path.len() != pending.written
            || file.uid() != rustix::process::geteuid().as_raw()
        {
            return Err(BlobError::Refused);
        }
        Ok(())
    }

    /// Stream bounded bytes into the already-exclusive part. Short EOF is a
    /// paused stage, not publication. Failed write/read or oversized stream
    /// poisons it; no copy or read outside the directory capability.
    pub(crate) fn append_stream(
        &self,
        pending: &mut PendingBlob,
        input: &mut impl Read,
    ) -> Result<(), BlobError> {
        if pending.poisoned {
            return Err(BlobError::Refused);
        }
        self.check_pending(pending)?;
        let mut buf = [0u8; BUFFER];
        let result = (|| {
            loop {
                // One-byte probe at exact size detects oversized streams.
                let available = (pending.expected - pending.written).min(BUFFER as u64) as usize;
                if available == 0 {
                    let n = input
                        .read(&mut buf[..1])
                        .map_err(|_| BlobError::Interrupted)?;
                    if n != 0 {
                        return Err(BlobError::Limit);
                    }
                    break;
                }
                let n = input
                    .read(&mut buf[..available])
                    .map_err(|_| BlobError::Interrupted)?;
                if n == 0 {
                    break;
                }
                if n > available {
                    return Err(BlobError::Limit);
                }
                pending
                    .file
                    .write_all(&buf[..n])
                    .map_err(|_| BlobError::Interrupted)?;
                pending.stream_hash.update(&buf[..n]);
                pending.written += n as u64;
            }
            pending
                .file
                .sync_all()
                .map_err(|_| BlobError::Unavailable)?;
            self.check_pending(pending)?;
            Ok(())
        })();
        if result.is_err() {
            pending.poisoned = true;
        }
        result
    }
    /// Re-read exact received prefix on its same handle before any resume.
    /// Offset alone is insufficient; bitwise SHA-256 proof is compared with
    /// the hash of bytes actually accepted by this staging instance.
    pub(crate) fn prefix_proof(&self, pending: &mut PendingBlob) -> Result<String, BlobError> {
        if pending.poisoned {
            return Err(BlobError::Refused);
        }
        let result = (|| {
            self.check_pending(pending)?;
            pending
                .file
                .seek(SeekFrom::Start(0))
                .map_err(|_| BlobError::Unavailable)?;
            let (actual, size) = hash_bounded(&mut pending.file, pending.written)?;
            if size != pending.written || actual != hex_digest(pending.stream_hash.clone()) {
                return Err(BlobError::Integrity);
            }
            self.check_pending(pending)?;
            pending
                .file
                .seek(SeekFrom::Start(pending.written))
                .map_err(|_| BlobError::Unavailable)?;
            Ok(actual)
        })();
        if result.is_err() {
            pending.poisoned = true;
        }
        result
    }

    /// Reopen only an internal committed name from trusted database metadata.
    /// Buffer is bounded by MAX_BLOB_BYTES to verify before producing any bytes.
    pub(crate) fn read_verified(
        &self,
        id: &BlobId,
        bytes: u64,
        expected: &Digest,
    ) -> Result<Vec<u8>, BlobError> {
        self.check_root()?;
        if bytes > MAX_BLOB_BYTES {
            return Err(BlobError::Limit);
        }
        let name = Self::internal_name(id, "blob")?;
        let before = self
            .root
            .symlink_metadata(&name)
            .map_err(|_| BlobError::Refused)?;
        if !before.is_file()
            || before.nlink() != 1
            || before.len() != bytes
            || before.dev() != self.root_identity.device
            || before.mode() & 0o777 != 0o600
            || before.uid() != rustix::process::geteuid().as_raw()
        {
            return Err(BlobError::Refused);
        }
        let mut options = OpenOptions::new();
        options.read(true).nonblock(true).follow(FollowSymlinks::No);
        let mut file = self
            .root
            .open_with(&name, &options)
            .map_err(|_| BlobError::Refused)?;
        let opened = file.metadata().map_err(|_| BlobError::Unavailable)?;
        if !unchanged_regular(&before, &opened, bytes) {
            return Err(BlobError::Integrity);
        }
        let mut result = Vec::with_capacity(bytes as usize);
        let mut hash = Sha256::new();
        let mut buffer = [0u8; BUFFER];
        loop {
            let remain = (bytes - result.len() as u64).min(BUFFER as u64) as usize;
            if remain == 0 {
                if file
                    .read(&mut buffer[..1])
                    .map_err(|_| BlobError::Unavailable)?
                    != 0
                {
                    return Err(BlobError::Integrity);
                }
                break;
            }
            let n = file
                .read(&mut buffer[..remain])
                .map_err(|_| BlobError::Unavailable)?;
            if n == 0 {
                return Err(BlobError::Integrity);
            }
            hash.update(&buffer[..n]);
            result.extend_from_slice(&buffer[..n]);
        }
        let after = file.metadata().map_err(|_| BlobError::Unavailable)?;
        let named = self
            .root
            .symlink_metadata(&name)
            .map_err(|_| BlobError::Refused)?;
        self.check_root()?;
        if !unchanged_regular(&opened, &after, bytes)
            || !unchanged_regular(&opened, &named, bytes)
            || hex_digest(hash) != expected.as_str()
        {
            return Err(BlobError::Integrity);
        }
        Ok(result)
    }

    /// Read back the exclusive part through its own handle, compare both
    /// hashes and exact length, then rename in the same private directory
    /// with kernel NOREPLACE. No weak fallback or overwriting rename.
    pub(crate) fn verify_publish(
        &self,
        mut pending: PendingBlob,
        expected: &Digest,
    ) -> Result<VerifiedBlob, BlobError> {
        if pending.poisoned || pending.written != pending.expected {
            return Err(BlobError::Interrupted);
        }
        self.check_pending(&pending)?;
        let streamed = hex_digest(pending.stream_hash.clone());
        if streamed != expected.as_str() {
            return Err(BlobError::Integrity);
        }
        pending
            .file
            .seek(SeekFrom::Start(0))
            .map_err(|_| BlobError::Unavailable)?;
        let (actual, size) = hash_bounded(&mut pending.file, pending.expected)?;
        if size != pending.expected || actual != expected.as_str() {
            return Err(BlobError::Integrity);
        }
        self.check_pending(&pending)?;
        pending
            .file
            .sync_all()
            .map_err(|_| BlobError::Unavailable)?;
        // A cap-std directory may be O_PATH: obtain a readable descriptor
        // relative to the already-authorized directory and verify identity.
        let sync_dir = rustix::fs::openat(
            &self.root,
            ".",
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::DIRECTORY
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_| BlobError::Unavailable)?;
        let sync_meta = rustix::fs::fstat(&sync_dir).map_err(|_| BlobError::Unavailable)?;
        if sync_meta.st_dev as u64 != self.root_identity.device
            || sync_meta.st_ino as u64 != self.root_identity.inode
        {
            return Err(BlobError::Refused);
        }
        let part = Self::internal_name(&pending.id, "part")?;
        let final_name = Self::internal_name(&pending.id, "blob")?;
        rustix::fs::renameat_with(
            &self.root,
            part.as_str(),
            &self.root,
            final_name.as_str(),
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|error| {
            if error == rustix::io::Errno::EXIST {
                BlobError::Collision
            } else {
                BlobError::Unavailable
            }
        })?;
        // Never trust a path observation alone: compare the renamed entry
        // against the open handle. Private service directory excludes untrusted writers.
        let post = self
            .root
            .symlink_metadata(&final_name)
            .map_err(|_| BlobError::Unavailable)?;
        let handle = pending
            .file
            .metadata()
            .map_err(|_| BlobError::Unavailable)?;
        if !post.is_file()
            || !handle.is_file()
            || identity(&post) != pending.identity
            || identity(&handle) != pending.identity
            || post.nlink() != 1
            || handle.nlink() != 1
            || post.len() != size
            || handle.len() != size
            || post.mode() & 0o777 != 0o600
        {
            return Err(BlobError::Integrity);
        }
        rustix::fs::fsync(&sync_dir).map_err(|_| BlobError::Unavailable)?;
        Ok(VerifiedBlob {
            id: pending.id,
            bytes: size,
            hash: expected.clone(),
        })
    }
}

fn unchanged_regular(a: &Metadata, b: &Metadata, bytes: u64) -> bool {
    a.is_file()
        && b.is_file()
        && identity(a) == identity(b)
        && a.nlink() == 1
        && b.nlink() == 1
        && a.len() == bytes
        && b.len() == bytes
        && a.mode() & 0o777 == 0o600
        && b.mode() & 0o777 == 0o600
        && a.uid() == b.uid()
        && a.ctime() == b.ctime()
        && a.ctime_nsec() == b.ctime_nsec()
        && a.mtime() == b.mtime()
        && a.mtime_nsec() == b.mtime_nsec()
}

pub(crate) struct VerifiedBlob {
    id: BlobId,
    bytes: u64,
    hash: Digest,
}
impl VerifiedBlob {
    pub(crate) fn id(&self) -> &BlobId {
        &self.id
    }
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }
    pub(crate) fn hash(&self) -> &Digest {
        &self.hash
    }
}

pub(crate) fn hex_digest(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_bounded(input: &mut impl Read, max: u64) -> Result<(String, u64), BlobError> {
    let mut buffer = [0u8; BUFFER];
    let mut hash = Sha256::new();
    let mut total = 0u64;
    loop {
        let remain = (max - total).min(BUFFER as u64) as usize;
        if remain == 0 {
            if input
                .read(&mut buffer[..1])
                .map_err(|_| BlobError::Unavailable)?
                != 0
            {
                return Err(BlobError::Integrity);
            }
            break;
        }
        let count = input
            .read(&mut buffer[..remain])
            .map_err(|_| BlobError::Unavailable)?;
        if count == 0 {
            break;
        }
        if count > remain {
            return Err(BlobError::Integrity);
        }
        hash.update(&buffer[..count]);
        total += count as u64;
    }
    Ok((hex_digest(hash), total))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf};

    pub(crate) struct RootFixture(pub(crate) PathBuf);
    impl RootFixture {
        pub(crate) fn new() -> Self {
            // Concurrent tests share a PID and the clock can repeat a tick.
            // Use an OS-random nonce and exclusive mkdir. A collision never
            // grants ownership or permits removing the existing directory.
            for _ in 0..8 {
                let mut nonce = [0u8; 16];
                OsRng.try_fill_bytes(&mut nonce).unwrap();
                let suffix: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
                let path = std::env::temp_dir().join(format!(
                    "diskforge-homecloud-storage-{}-{suffix}",
                    std::process::id(),
                ));
                match fs::DirBuilder::new().mode(0o700).create(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("fixture root creation failed: {error}"),
                }
            }
            panic!("fixture root collision limit reached")
        }
        pub(crate) fn dir(&self) -> Dir {
            Dir::open_ambient_dir(&self.0, ambient_authority()).unwrap()
        }
        pub(crate) fn store(&self) -> BlobStore {
            BlobStore::from_dir(self.dir()).unwrap()
        }
    }
    impl Drop for RootFixture {
        fn drop(&mut self) {
            // Only own unique fixture directory and its artificial entries.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn concurrent_root_fixtures_never_reuse_live_directories() {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(16));
        let workers: Vec<_> = (0..16)
            .map(|_| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    RootFixture::new()
                })
            })
            .collect();
        let roots: Vec<_> = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect();
        let paths: std::collections::BTreeSet<_> = roots.iter().map(|root| &root.0).collect();
        assert_eq!(paths.len(), roots.len());
        assert!(roots.iter().all(|root| root.store().empty_root().unwrap()));
    }

    #[test]
    fn exclusive_part_is_real_bounded_and_contains_no_client_name() {
        let root = RootFixture::new();
        let store = root.store();
        let id = BlobStore::fresh_id().unwrap();
        let mut stage = store.stage(id.clone(), 5).unwrap();
        store.append_stream(&mut stage, &mut &b"hello"[..]).unwrap();
        assert_eq!(stage.written, 5);
        let part = BlobStore::internal_name(&id, "part").unwrap();
        assert_eq!(fs::read(root.0.join(&part)).unwrap(), b"hello");
        assert!(matches!(store.stage(id, 5), Err(BlobError::Collision)));
        assert_eq!(fs::read(root.0.join(&part)).unwrap(), b"hello");
        assert_eq!(fs::read_dir(&root.0).unwrap().count(), 1);
    }

    #[test]
    fn invalid_id_unsafe_root_oversize_and_symlink_are_refused() {
        let root = RootFixture::new();
        let store = root.store();
        assert!(BlobId::new("../escape").is_err());
        assert!(matches!(
            store.stage(BlobId::new("bad-id").unwrap(), 1),
            Err(BlobError::Refused)
        ));
        assert!(matches!(
            store.stage(BlobStore::fresh_id().unwrap(), MAX_BLOB_BYTES + 1),
            Err(BlobError::Limit)
        ));
        let id = BlobStore::fresh_id().unwrap();
        let part = BlobStore::internal_name(&id, "part").unwrap();
        fs::write(root.0.join("untouched"), b"outside").unwrap();
        std::os::unix::fs::symlink("untouched", root.0.join(&part)).unwrap();
        assert!(matches!(store.stage(id, 1), Err(BlobError::Collision)));
        assert_eq!(fs::read(root.0.join("untouched")).unwrap(), b"outside");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&root.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(
            BlobStore::from_dir(root.dir()),
            Err(BlobError::Refused)
        ));
        fs::set_permissions(&root.0, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn oversized_input_and_hardlink_revalidation_never_publish() {
        let root = RootFixture::new();
        let store = root.store();
        let mut stage = store.stage(BlobStore::fresh_id().unwrap(), 2).unwrap();
        assert_eq!(
            store.append_stream(&mut stage, &mut &b"abc"[..]),
            Err(BlobError::Limit)
        );
        assert!(stage.poisoned);
        assert!(stage.written <= stage.expected);
        let id = BlobStore::fresh_id().unwrap();
        let mut stage = store.stage(id.clone(), 1).unwrap();
        let part = BlobStore::internal_name(&id, "part").unwrap();
        fs::hard_link(root.0.join(&part), root.0.join("alias")).unwrap();
        assert_eq!(
            store.append_stream(&mut stage, &mut &b"a"[..]),
            Err(BlobError::Refused)
        );
        assert_eq!(fs::read(root.0.join("alias")).unwrap(), b"");
    }
    pub(crate) fn proof(bytes: &[u8]) -> Digest {
        let mut h = Sha256::new();
        h.update(bytes);
        Digest::new(&hex_digest(h)).unwrap()
    }

    #[test]
    fn verified_hash_readback_and_noreplace() {
        let root = RootFixture::new();
        let store = root.store();
        let id = BlobStore::fresh_id().unwrap();
        let mut stage = store.stage(id.clone(), 5).unwrap();
        store.append_stream(&mut stage, &mut &b"hello"[..]).unwrap();
        let final_name = BlobStore::internal_name(&id, "blob").unwrap();
        let verified = store.verify_publish(stage, &proof(b"hello")).unwrap();
        assert_eq!(verified.bytes(), 5);
        assert_eq!(fs::read(root.0.join(final_name)).unwrap(), b"hello");
        assert!(!root
            .0
            .join(BlobStore::internal_name(&id, "part").unwrap())
            .exists());
        let next = BlobStore::fresh_id().unwrap();
        let mut stage = store.stage(next.clone(), 1).unwrap();
        store.append_stream(&mut stage, &mut &b"a"[..]).unwrap();
        let final_name = BlobStore::internal_name(&next, "blob").unwrap();
        fs::write(root.0.join(&final_name), b"untouched").unwrap();
        assert!(matches!(
            store.verify_publish(stage, &proof(b"a")),
            Err(BlobError::Collision)
        ));
        assert_eq!(fs::read(root.0.join(final_name)).unwrap(), b"untouched");
    }

    #[test]
    fn wrong_hash_tampered_part_and_short_upload_never_publish() {
        let root = RootFixture::new();
        let store = root.store();
        for (bytes, expected, tamper) in [
            (&b"abc"[..], &b"abd"[..], false),
            (&b"abc"[..], &b"abc"[..], true),
            (&b"ab"[..], &b"abc"[..], false),
        ] {
            let id = BlobStore::fresh_id().unwrap();
            let mut stage = store.stage(id.clone(), 3).unwrap();
            store.append_stream(&mut stage, &mut &*bytes).unwrap();
            if tamper {
                fs::write(
                    root.0.join(BlobStore::internal_name(&id, "part").unwrap()),
                    b"abd",
                )
                .unwrap();
            }
            assert!(store.verify_publish(stage, &proof(expected)).is_err());
            assert!(!root
                .0
                .join(BlobStore::internal_name(&id, "blob").unwrap())
                .exists());
        }
    }
}
