//! Linux-only direct local stage, no ambient path, no transport, no publication.
//! Requires a dedicated service-owned, non-shared 0700 directory capability.
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, MetadataExt, OpenOptions, OpenOptionsExt};
use diskforge_domain::homecloud::contract::BlobId;
use rand_core::{OsRng, RngCore};
use std::io::{Read, Write};

pub const MAX_BLOB_BYTES: u64 = 16 * 1024 * 1024;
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
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::{
        fs,
        os::unix::fs::DirBuilderExt,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    pub(crate) struct RootFixture(pub(crate) PathBuf);
    impl RootFixture {
        pub(crate) fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "diskforge-homecloud-storage-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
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
}
