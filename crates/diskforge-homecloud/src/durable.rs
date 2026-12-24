//! Trusted, explicit Linux server-local data store. No HTTP, desktop IPC,
//! implicit provisioning, arbitrary client paths, or automatic recovery writes.
use crate::{metadata::MetadataStore, storage_service::StorageService};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{
    ambient_authority,
    fs::{
        Dir, DirBuilder, DirBuilderExt, File, Metadata, MetadataExt, OpenOptions, OpenOptionsExt,
    },
};
use diskforge_domain::homecloud::contract::{AccountId, DisplayName, FolderId};
use rusqlite::{Connection, OpenFlags};
use std::path::{Component, Path};

const DATABASE: &str = "metadata.sqlite3";
const LOCK: &str = "server.lock";
const BLOBS: &str = "blobs";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurableError {
    Refused,
    Unavailable,
    Busy,
    RecoveryRequired { reservations: u64 },
}

// Keep the lock and root descriptor alive until after service and SQLite close.
// The owner-only directory protects against other OS users, not root or another
// malicious process running under the *same* service UID.
pub(crate) struct DurableLease {
    _lock: File,
    _root: Dir,
}
pub struct DurableService {
    service: StorageService,
}

fn private_dir(meta: &Metadata) -> bool {
    meta.is_dir()
        && meta.mode() & 0o777 == 0o700
        && meta.uid() == rustix::process::geteuid().as_raw()
}
fn private_file(meta: &Metadata) -> bool {
    meta.is_file()
        && meta.mode() & 0o777 == 0o600
        && meta.nlink() == 1
        && meta.uid() == rustix::process::geteuid().as_raw()
}
fn identity(meta: &Metadata) -> (u64, u64) {
    (meta.dev(), meta.ino())
}
fn supported_local_fs(root: &Dir) -> Result<bool, DurableError> {
    let fs = rustix::fs::fstatfs(root).map_err(|_| DurableError::Refused)?;
    // Linux magic values for ext2/3/4, XFS, Btrfs, tmpfs and overlayfs.
    // Unknown or remote filesystem types are refused rather than assuming
    // advisory locks and SQLite rollback journaling are dependable there.
    Ok(matches!(
        fs.f_type as u64,
        0xef53 | 0x58465342 | 0x9123683e | 0x01021994 | 0x794c7630
    ))
}

fn trusted_ancestor(meta: &Metadata) -> bool {
    let owner = meta.uid();
    let effective = rustix::process::geteuid().as_raw();
    // A root-owned sticky parent such as /tmp cannot have another user's
    // service-owned child removed by an unprivileged sibling. Otherwise no
    // group/other write permission is allowed on the walked ancestors.
    meta.is_dir()
        && (owner == 0 || owner == effective)
        && ((meta.mode() & 0o022 == 0) || (owner == 0 && meta.mode() & 0o1000 != 0))
}
fn open_root(path: &Path) -> Result<Dir, DurableError> {
    if !path.is_absolute() {
        return Err(DurableError::Refused);
    }
    let mut root =
        Dir::open_ambient_dir("/", ambient_authority()).map_err(|_| DurableError::Unavailable)?;
    if !trusted_ancestor(&root.dir_metadata().map_err(|_| DurableError::Refused)?) {
        return Err(DurableError::Refused);
    }
    let mut components = 0;
    for component in path.components() {
        match component {
            Component::RootDir => (),
            Component::Normal(name) => {
                components += 1;
                if components > 64 {
                    return Err(DurableError::Refused);
                }
                root = root
                    .open_dir_nofollow(name)
                    .map_err(|_| DurableError::Refused)?;
                if !trusted_ancestor(&root.dir_metadata().map_err(|_| DurableError::Refused)?) {
                    return Err(DurableError::Refused);
                }
            }
            _ => return Err(DurableError::Refused),
        }
    }
    if components == 0 || !private_dir(&root.dir_metadata().map_err(|_| DurableError::Unavailable)?)
    {
        return Err(DurableError::Refused);
    }
    Ok(root)
}
fn open_private(root: &Dir, name: &str, create: bool) -> Result<File, DurableError> {
    let before = if create {
        None
    } else {
        let named = root
            .symlink_metadata(name)
            .map_err(|_| DurableError::Refused)?;
        if !private_file(&named) {
            return Err(DurableError::Refused);
        }
        Some(identity(&named))
    };
    let mut opt = OpenOptions::new();
    opt.read(true)
        .write(true)
        .follow(FollowSymlinks::No)
        .mode(0o600);
    if create {
        opt.create_new(true);
    }
    let file = root
        .open_with(name, &opt)
        .map_err(|_| DurableError::Refused)?;
    let meta = file.metadata().map_err(|_| DurableError::Unavailable)?;
    let named = root
        .symlink_metadata(name)
        .map_err(|_| DurableError::Refused)?;
    if !private_file(&meta)
        || !private_file(&named)
        || identity(&meta) != identity(&named)
        || before.is_some_and(|id| id != identity(&meta))
    {
        return Err(DurableError::Refused);
    }
    Ok(file)
}

#[cfg(feature = "loopback-server")]
pub(crate) fn read_transport_material(
    path: &Path,
) -> Result<zeroize::Zeroizing<Vec<u8>>, DurableError> {
    use std::io::Read;
    let parent = path.parent().ok_or(DurableError::Refused)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(DurableError::Refused)?;
    let dir = open_root(parent)?;
    if !supported_local_fs(&dir)? {
        return Err(DurableError::Refused);
    }
    let file = open_private(&dir, name, false)?;
    // Cert/key input must be an explicit regular private file, never a URL,
    // a symlink, a device, stdin or a path supplied by a network client.
    let mut bytes = zeroize::Zeroizing::new(Vec::new());
    file.take(65_537)
        .read_to_end(&mut bytes)
        .map_err(|_| DurableError::Refused)?;
    if bytes.is_empty() || bytes.len() > 65_536 {
        return Err(DurableError::Refused);
    }
    Ok(bytes)
}

impl DurableService {
    /// Explicit initialization of an empty, already-created private directory.
    /// No default accounts or credentials; partial initialization is left intact.
    pub fn initialize(root: &Path) -> Result<Self, DurableError> {
        Self::open_mode(root, true)
    }
    /// Reopen existing store. Never creates the database, lock, or blob directory.
    pub fn reopen(root: &Path) -> Result<Self, DurableError> {
        Self::open_mode(root, false)
    }

    fn open_mode(path: &Path, initialize: bool) -> Result<Self, DurableError> {
        let root = open_root(path)?;
        if !supported_local_fs(&root)? {
            return Err(DurableError::Refused);
        }
        let device = root
            .dir_metadata()
            .map_err(|_| DurableError::Refused)?
            .dev();
        if initialize
            && root
                .entries()
                .map_err(|_| DurableError::Unavailable)?
                .next()
                .is_some()
        {
            return Err(DurableError::Refused);
        }
        let lock = open_private(&root, LOCK, initialize)?;
        if lock.metadata().map_err(|_| DurableError::Refused)?.dev() != device {
            return Err(DurableError::Refused);
        }
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive).map_err(
            |error| {
                if error == rustix::io::Errno::WOULDBLOCK {
                    DurableError::Busy
                } else {
                    DurableError::Unavailable
                }
            },
        )?;
        // Never accept foreign sidecars, WAL/SHM or extra files. A validated
        // rollback journal may be replayed by SQLite after a real interruption.
        for entry in root.entries().map_err(|_| DurableError::Unavailable)? {
            let name = entry.map_err(|_| DurableError::Unavailable)?.file_name();
            match name.to_str() {
                Some(LOCK | DATABASE | BLOBS) => (),
                Some("metadata.sqlite3-journal") if !initialize => {
                    let journal = open_private(&root, "metadata.sqlite3-journal", false)?;
                    if journal.metadata().map_err(|_| DurableError::Refused)?.dev() != device {
                        return Err(DurableError::Refused);
                    }
                }
                _ => return Err(DurableError::Refused),
            }
        }
        let handle = open_private(&root, DATABASE, initialize)?;
        if handle.metadata().map_err(|_| DurableError::Refused)?.dev() != device {
            return Err(DurableError::Refused);
        }
        if initialize {
            let mut options = DirBuilder::new();
            options.mode(0o700);
            root.create_dir_with(BLOBS, &options)
                .map_err(|_| DurableError::Unavailable)?;
        }
        let blobs = root
            .open_dir_nofollow(BLOBS)
            .map_err(|_| DurableError::Refused)?;
        if !private_dir(
            &blobs
                .dir_metadata()
                .map_err(|_| DurableError::Unavailable)?,
        ) {
            return Err(DurableError::Refused);
        }
        if blobs
            .dir_metadata()
            .map_err(|_| DurableError::Refused)?
            .dev()
            != device
            || !supported_local_fs(&blobs)?
        {
            return Err(DurableError::Refused);
        }
        // SQLite's NOFOLLOW VFS refuses /proc/self/fd aliases. Open a fixed
        // filename under the validated owner-only absolute path, and rewalk
        // every ancestor using NOFOLLOW to confirm the same held directory.
        // Untrusted other OS users cannot replace these ancestors; root and
        // hostile processes under the same service UID remain outside scope.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let db = Connection::open_with_flags(path.join(DATABASE), flags)
            .map_err(|_| DurableError::Refused)?;
        let before = handle.metadata().map_err(|_| DurableError::Unavailable)?;
        let after = root
            .symlink_metadata(DATABASE)
            .map_err(|_| DurableError::Refused)?;
        let checked = open_root(path)?;
        if identity(&checked.dir_metadata().map_err(|_| DurableError::Refused)?)
            != identity(&root.dir_metadata().map_err(|_| DurableError::Refused)?)
            || !private_file(&after)
            || identity(&before) != identity(&after)
        {
            return Err(DurableError::Refused);
        }
        let metadata = MetadataStore::from_durable_connection(db, initialize)
            .map_err(|_| DurableError::Refused)?;
        if initialize {
            let sync_dir = rustix::fs::openat(
                &root,
                ".",
                rustix::fs::OFlags::RDONLY
                    | rustix::fs::OFlags::DIRECTORY
                    | rustix::fs::OFlags::NOFOLLOW
                    | rustix::fs::OFlags::CLOEXEC,
                rustix::fs::Mode::empty(),
            )
            .map_err(|_| DurableError::Unavailable)?;
            rustix::fs::fsync(&sync_dir).map_err(|_| DurableError::Unavailable)?;
        }
        let service = StorageService::durable(
            metadata,
            blobs,
            DurableLease {
                _lock: lock,
                _root: root,
            },
        )?;
        Ok(Self { service })
    }

    /// Trusted operator provisioning; unique account, Argon2id material, quota,
    /// and root folder commit in one transaction. No registration route.
    pub fn provision_account(
        &mut self,
        owner: &AccountId,
        password: &[u8],
        label: &DisplayName,
        quota: u64,
    ) -> Result<FolderId, DurableError> {
        let id = crate::blob_store::BlobStore::fresh_id().map_err(|_| DurableError::Unavailable)?;
        let folder = FolderId::new(id.as_str()).map_err(|_| DurableError::Unavailable)?;
        self.service
            .provision_durable_account(owner, password, &folder, label, quota)?;
        Ok(folder)
    }

    /// Authenticated direct service operations; does not expose a DB or root.
    pub fn service(&mut self) -> &mut StorageService {
        &mut self.service
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        blob_store::tests::{proof, RootFixture},
        shares::SharePermission,
        storage_service::StorageError,
    };
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
        time::Duration,
    };

    const A: &[u8] = b"fixture-durable-password-A";
    const B: &[u8] = b"fixture-durable-password-B";
    fn id(s: &str) -> AccountId {
        AccountId::new(s).unwrap()
    }
    fn label(s: &str) -> DisplayName {
        DisplayName::new(s).unwrap()
    }
    fn account(store: &mut DurableService, name: &str, password: &[u8]) -> FolderId {
        store
            .provision_account(&id(name), password, &label(name), 256)
            .unwrap()
    }
    #[test]
    fn actual_private_restart_credentials_acl_and_bytes() {
        let root = RootFixture::new();
        let mut store = DurableService::initialize(&root.0).unwrap();
        assert!(store.service().login(&id("a"), A).is_err());
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::Busy)
        );
        let fa = account(&mut store, "a", A);
        let fb = account(&mut store, "b", B);
        // A failure after credential/account/quota insertion must rollback
        // all of those rows, not leave a partial login or quota.
        assert!(store
            .service()
            .provision_durable_account(&id("collision"), A, &fa, &label("collision"), 128)
            .is_err());
        assert!(store.service().login(&id("collision"), A).is_err());
        let _fc = account(&mut store, "collision", A);
        assert!(store
            .provision_account(&id("a"), B, &label("replacement"), 128)
            .is_err());
        assert!(store
            .provision_account(&id("short"), b"short", &label("short"), 128)
            .is_err());
        assert!(store.service().login(&id("a"), B).is_err());
        let ta = store.service().login(&id("a"), A).unwrap();
        let tb = store.service().login(&id("b"), B).unwrap();
        assert!(store.service().files(tb.bearer(), &fa).is_err());
        let data = b"durable synthetic file";
        let result = store
            .service()
            .upload(
                ta.bearer(),
                &fa,
                "file.txt",
                data.len() as u64,
                proof(data).as_str(),
                &mut &data[..],
            )
            .unwrap();
        assert!(store
            .service()
            .download(tb.bearer(), &result.file, &mut Vec::new())
            .is_err());
        let observed = store
            .service()
            .observe_file(ta.bearer(), &result.file)
            .unwrap();
        let share = store
            .service()
            .create_share(
                ta.bearer(),
                &result.file,
                observed.revision,
                Duration::from_secs(30),
                true,
            )
            .unwrap();
        drop(store);
        let raw = fs::read(root.0.join(DATABASE)).unwrap();
        assert!(!raw.windows(A.len()).any(|x| x == A));
        assert!(!raw.windows(B.len()).any(|x| x == B));
        assert_eq!(
            fs::metadata(root.0.join(DATABASE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let mut store = DurableService::reopen(&root.0).unwrap();
        assert!(store.service().roots(ta.bearer()).is_err());
        assert!(store.service().roots(tb.bearer()).is_err());
        // A fixture backup must never serialize private credential hashes.
        let backup = RootFixture::new();
        assert!(store.service().capture_backup(backup.dir(), true).is_err());
        assert_eq!(fs::read_dir(&backup.0).unwrap().count(), 0);
        let mut denied = Vec::new();
        assert!(store
            .service()
            .shared_download(
                share.token.bearer(),
                &result.file,
                SharePermission::Read,
                &mut denied
            )
            .is_err());
        assert!(denied.is_empty());
        let ta = store.service().login(&id("a"), A).unwrap();
        let tb = store.service().login(&id("b"), B).unwrap();
        assert_eq!(store.service().roots(ta.bearer()).unwrap()[0].id, fa);
        assert_eq!(store.service().roots(tb.bearer()).unwrap()[0].id, fb);
        let mut output = Vec::new();
        store
            .service()
            .download(ta.bearer(), &result.file, &mut output)
            .unwrap();
        assert_eq!(output, data);
        assert!(store
            .service()
            .download(tb.bearer(), &result.file, &mut Vec::new())
            .is_err());
        assert_eq!(
            store
                .service()
                .begin_upload(ta.bearer(), &fa, "too-big", 256, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
    }

    #[test]
    fn interrupted_upload_survives_and_restart_fails_closed() {
        let root = RootFixture::new();
        let mut store = DurableService::initialize(&root.0).unwrap();
        let fa = account(&mut store, "a", A);
        let ta = store.service().login(&id("a"), A).unwrap();
        let data = b"incomplete";
        let pending = store
            .service()
            .begin_upload(
                ta.bearer(),
                &fa,
                "paused.txt",
                data.len() as u64,
                proof(data).as_str(),
            )
            .unwrap();
        store
            .service()
            .append_upload(
                ta.bearer(),
                &pending.reference,
                0,
                &pending.prefix_sha256,
                &mut &data[..3],
            )
            .unwrap();
        drop(store);
        let names = fs::read_dir(root.0.join(BLOBS))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<Vec<_>>();
        let before = fs::read(root.0.join(DATABASE)).unwrap();
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::RecoveryRequired { reservations: 1 })
        );
        assert_eq!(fs::read(root.0.join(DATABASE)).unwrap(), before);
        assert_eq!(
            fs::read_dir(root.0.join(BLOBS))
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect::<Vec<_>>(),
            names
        );
    }

    #[test]
    fn do_not_follow_root_database_or_lock_symlinks_or_hardlinks() {
        let outside = RootFixture::new();
        let alias = RootFixture::new();
        let link = alias.0.join("alias");
        symlink(&outside.0, &link).unwrap();
        assert_eq!(
            DurableService::initialize(&link).err(),
            Some(DurableError::Refused)
        );
        let root = RootFixture::new();
        let store = DurableService::initialize(&root.0).unwrap();
        drop(store);
        let original = root.0.join(DATABASE);
        let external = outside.0.join("outside.db");
        fs::rename(&original, &external).unwrap();
        let before = fs::read(&external).unwrap();
        symlink(&external, &original).unwrap();
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::Refused)
        );
        fs::remove_file(&original).unwrap();
        fs::hard_link(&external, &original).unwrap();
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::Refused)
        );
        assert_eq!(fs::read(&external).unwrap(), before);
        fs::remove_file(&original).unwrap();
        fs::rename(&external, &original).unwrap();
        let lock = root.0.join(LOCK);
        fs::remove_file(&lock).unwrap();
        symlink(&original, &lock).unwrap();
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::Refused)
        );
    }
    fn legacy_fixture(with_account: bool) -> RootFixture {
        let fixture = RootFixture::new();
        let root = fixture.dir();
        open_private(&root, LOCK, true).unwrap();
        open_private(&root, DATABASE, true).unwrap();
        let mut builder = DirBuilder::new();
        builder.mode(0o700);
        root.create_dir_with(BLOBS, &builder).unwrap();
        let db = Connection::open(fixture.0.join(DATABASE)).unwrap();
        db.execute_batch(include_str!("../migrations/001_metadata_sqlite.sql"))
            .unwrap();
        db.execute_batch(include_str!("../migrations/002_upload_quota_sqlite.sql"))
            .unwrap();
        db.execute_batch(include_str!("../migrations/003_organization_sqlite.sql"))
            .unwrap();
        db.execute_batch(include_str!("../migrations/004_versions_trash_sqlite.sql"))
            .unwrap();
        if with_account {
            db.execute(
                "INSERT INTO metadata_accounts(id) VALUES ('old-fixture')",
                [],
            )
            .unwrap();
        }
        drop(db);
        fixture
    }

    #[test]
    fn migrate_only_empty_exact_legacy_schema_without_implicit_credentials() {
        let fixture = legacy_fixture(false);
        let mut store = DurableService::reopen(&fixture.0).unwrap();
        assert!(store.service().login(&id("old-fixture"), A).is_err());
        let _ = account(&mut store, "new", A);
        drop(store);
        let db = Connection::open(fixture.0.join(DATABASE)).unwrap();
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 5);
        drop(db);
        let fixture = legacy_fixture(true);
        let before = fs::read(fixture.0.join(DATABASE)).unwrap();
        assert_eq!(
            DurableService::reopen(&fixture.0).err(),
            Some(DurableError::Refused)
        );
        assert_eq!(fs::read(fixture.0.join(DATABASE)).unwrap(), before);
    }

    #[test]
    fn refuse_unknown_schema_wrong_modes_and_untrusted_ancestor() {
        let root = RootFixture::new();
        drop(DurableService::initialize(&root.0).unwrap());
        let db = Connection::open(root.0.join(DATABASE)).unwrap();
        db.execute_batch("CREATE TABLE unexpected_data(value TEXT)")
            .unwrap();
        drop(db);
        let before = fs::read(root.0.join(DATABASE)).unwrap();
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::Refused)
        );
        assert_eq!(fs::read(root.0.join(DATABASE)).unwrap(), before);
        let parent = RootFixture::new();
        let child = parent.0.join("child");
        std::fs::DirBuilder::new().create(&child).unwrap();
        fs::set_permissions(&child, fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&parent.0, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(DurableService::initialize(&child).is_err());
        fs::set_permissions(&parent.0, fs::Permissions::from_mode(0o700)).unwrap();
        let nested = DurableService::initialize(&child).unwrap();
        drop(nested);
        fs::set_permissions(child.join(DATABASE), fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            DurableService::reopen(&child).err(),
            Some(DurableError::Refused)
        );
    }

    // Only the harness below creates and passes the unique synthetic root.
    #[test]
    #[ignore = "subprocess fixture: executed by actual_process_exit_recovery"]
    fn crash_child() {
        let path = std::env::var_os("DISKFORGE_DURABLE_CRASH_FIXTURE").expect("fixture path");
        let p = std::path::PathBuf::from(path);
        assert!(p.starts_with(std::env::temp_dir()));
        assert!(p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("diskforge-homecloud-storage-"));
        let mut store = DurableService::initialize(&p).unwrap();
        let fa = account(&mut store, "a", A);
        let ta = store.service().login(&id("a"), A).unwrap();
        let data = b"process-exit fixture";
        let pending = store
            .service()
            .begin_upload(
                ta.bearer(),
                &fa,
                "pending.txt",
                data.len() as u64,
                proof(data).as_str(),
            )
            .unwrap();
        store
            .service()
            .append_upload(
                ta.bearer(),
                &pending.reference,
                0,
                &pending.prefix_sha256,
                &mut &data[..4],
            )
            .unwrap();
        // OS closes the DB/lock/blob descriptors, Rust destructors do not run.
        std::process::exit(67);
    }

    #[test]
    fn actual_process_exit_recovery() {
        let root = RootFixture::new();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "durable::tests::crash_child",
                "--ignored",
                "--nocapture",
            ])
            .env("DISKFORGE_DURABLE_CRASH_FIXTURE", &root.0)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(67));
        assert_eq!(
            DurableService::reopen(&root.0).err(),
            Some(DurableError::RecoveryRequired { reservations: 1 })
        );
        assert_eq!(fs::read_dir(root.0.join(BLOBS)).unwrap().count(), 1);
    }
}
