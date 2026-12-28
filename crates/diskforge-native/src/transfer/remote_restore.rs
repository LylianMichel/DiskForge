//! Unregistered local publication contract for a bounded remote download.
//! No network, Tauri IPC, automatic selection, or path from a remote name.
//! The Windows plan uses the existing NTFS handle/no-replace primitives.
use super::{cancelled, hash_exact, journal, PartialCopy, BLOCK_BYTES, SPACE_MARGIN};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use diskforge_domain::{homecloud::contract::DisplayName, syncforge::sync_contract::Digest};
use diskforge_scanner::CancellationToken;
use sha2::{Digest as _, Sha256};
use std::io::{self, Seek, SeekFrom, Write};

// Dormant local ownership candidate; not connected to the existing publisher.
mod owner_confirmation;
pub use owner_confirmation::OwnerRevocations;

const MAX_REMOTE_BYTES: usize = 16 * 1024 * 1024;
const PART_NAME: &str = ".diskforge-homecloud-restore.part";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestoreFailure {
    Refused,
    Integrity,
    Capacity,
    DestinationNotEmpty,
    Cancelled,
    /// An exclusive part may remain, or the final publication is unconfirmed.
    /// No automatic removal, overwrite, retry or claim of rollback.
    OutcomeUnconfirmed,
}

/// Only a trusted Rust caller can construct this from the client's bounded
/// verified memory buffer. The independent expected source digest must be
/// obtained separately; a digest header from the same response is insufficient.
/// Borrowed bytes stay owned by the caller's zeroizing TLS buffer.
pub struct CheckedRemoteDownload<'a> {
    bytes: &'a [u8],
    digest: [u8; 32],
}
impl<'a> CheckedRemoteDownload<'a> {
    pub fn from_verified_response(
        bytes: &'a [u8],
        size: u64,
        transport_digest: &Digest,
        independent_source_digest: &Digest,
    ) -> Result<Self, RestoreFailure> {
        if bytes.len() > MAX_REMOTE_BYTES {
            return Err(RestoreFailure::Capacity);
        }
        let actual: [u8; 32] = Sha256::digest(bytes).into();
        let actual_hex: String = actual.iter().map(|b| format!("{b:02x}")).collect();
        if bytes.len() as u64 != size
            || transport_digest != independent_source_digest
            || actual_hex != independent_source_digest.as_str()
        {
            return Err(RestoreFailure::Integrity);
        }
        Ok(Self {
            bytes,
            digest: actual,
        })
    }

    pub fn size_bytes(&self) -> u64 {
        self.bytes.len() as u64
    }
}

fn empty(dir: &Dir) -> Result<(), RestoreFailure> {
    let mut entries = dir.entries().map_err(|_| RestoreFailure::Refused)?;
    if entries.next().is_some() {
        return Err(RestoreFailure::DestinationNotEmpty);
    }
    Ok(())
}

fn only_part(dir: &Dir) -> io::Result<()> {
    let mut entries = dir.entries()?;
    if entries
        .next()
        .transpose()?
        .is_none_or(|entry| entry.file_name() != std::ffi::OsStr::new(PART_NAME))
        || entries.next().is_some()
    {
        return Err(io::Error::other("Destination de restauration modifiée"));
    }
    Ok(())
}

fn preflight(
    dir: &Dir,
    filename: &DisplayName,
    size: u64,
    free: u64,
    cancel: &CancellationToken,
    authorize: &mut impl FnMut() -> bool,
) -> Result<(), RestoreFailure> {
    if cancel.is_cancelled() {
        return Err(RestoreFailure::Cancelled);
    }
    if !authorize() || !journal::safe_name(filename.as_str()) {
        return Err(RestoreFailure::Refused);
    }
    if size.checked_add(SPACE_MARGIN).is_none_or(|n| n > free) {
        return Err(RestoreFailure::Capacity);
    }
    // A dedicated empty destination, never an existing source/backup folder.
    empty(dir)?;
    journal::require_absent(dir, filename.as_str()).map_err(|_| RestoreFailure::Refused)
}

fn stage(
    data: &CheckedRemoteDownload<'_>,
    dir: &Dir,
    filename: &DisplayName,
    free: u64,
    cancel: &CancellationToken,
    authorize: &mut impl FnMut() -> bool,
) -> Result<PartialCopy, RestoreFailure> {
    preflight(dir, filename, data.size_bytes(), free, cancel, authorize)?;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Storage::FileSystem::{DELETE, FILE_SHARE_READ},
        };
        // Same as the common native copier: DELETE only for the fresh part
        // handle so it can be renamed, not for any existing destination.
        options
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_READ);
    }
    let mut file = dir
        .open_with(PART_NAME, &options)
        .map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
    let prepared = (|| -> io::Result<()> {
        for chunk in data.bytes.chunks(BLOCK_BYTES) {
            cancelled(cancel)?;
            if !authorize() {
                return Err(io::Error::other("Autorisation non confirmée"));
            }
            file.write_all(chunk)?;
        }
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let actual = hash_exact(&mut file, data.size_bytes(), cancel)?;
        if actual != data.digest {
            return Err(io::Error::other(
                "Intégrité de la restauration non confirmée",
            ));
        }
        cancelled(cancel)?;
        if !authorize() {
            return Err(io::Error::other("Autorisation non confirmée"));
        }
        only_part(dir)?;
        Ok(())
    })();
    prepared.map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
    Ok(PartialCopy {
        name: PART_NAME.into(),
        bytes: data.size_bytes(),
        file,
    })
}

#[cfg(windows)]
pub struct PreparedRemoteRestore<'a> {
    download: CheckedRemoteDownload<'a>,
    filename: DisplayName,
    dir: Dir,
    destination: std::path::PathBuf,
    free: u64,
}

#[derive(Clone, Eq, PartialEq)]
pub struct RestoreReceipt {
    pub journal_id: u64,
    pub size_bytes: u64,
    pub source_sha256: [u8; 32],
}

/// Same worker for the native publication and isolated filesystem tests.
/// Record the intent before staging and durable verified state before the
/// final no-replace publication. Journal failure never grants authority or
/// a retry. The callback remains the separate live native authority gate.
#[cfg(any(windows, test))]
fn execute_journaled<A: FnMut() -> bool>(
    journal: &journal::RemoteRestoreJournal,
    download: &CheckedRemoteDownload<'_>,
    dir: &Dir,
    filename: &DisplayName,
    free: Result<u64, RestoreFailure>,
    cancel: &CancellationToken,
    mut authorize: A,
    publish: impl FnOnce(&mut PartialCopy, &Dir, &str, &mut A) -> io::Result<()>,
) -> Result<RestoreReceipt, RestoreFailure> {
    let mut attempt = journal
        .begin(download.size_bytes())
        .map_err(|_| RestoreFailure::Refused)?;
    let free = match free {
        Ok(free) => free,
        Err(error) => {
            attempt
                .refused(error == RestoreFailure::Cancelled)
                .map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
            return Err(error);
        }
    };
    let mut part = match stage(download, dir, filename, free, cancel, &mut authorize) {
        Ok(part) => part,
        Err(error) => {
            let logged = if error == RestoreFailure::OutcomeUnconfirmed {
                attempt.uncertain()
            } else {
                attempt.refused(error == RestoreFailure::Cancelled)
            };
            logged.map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
            return Err(error);
        }
    };
    // Stage returned only after full hash/length re-read. Persist this
    // before publication; on failure the already-created part is retained.
    attempt
        .verified()
        .map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
    if publish(&mut part, dir, filename.as_str(), &mut authorize).is_err() {
        attempt
            .uncertain()
            .map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
        return Err(RestoreFailure::OutcomeUnconfirmed);
    }
    // A rename may already have happened if this durable update fails.
    // Never return success or start another attempt automatically.
    let journal_id = attempt
        .published()
        .map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
    Ok(RestoreReceipt {
        journal_id,
        size_bytes: download.size_bytes(),
        source_sha256: download.digest,
    })
}

#[cfg(windows)]
impl<'a> PreparedRemoteRestore<'a> {
    /// Called only after an explicit native destination picker. This path
    /// originates in the native dialog, never in remote metadata or renderer.
    /// Prepare does not write or reserve a destination file.
    pub fn prepare(
        download: CheckedRemoteDownload<'a>,
        destination: std::path::PathBuf,
        filename: DisplayName,
    ) -> Result<Self, RestoreFailure> {
        if !journal::safe_display_path(&destination) || !journal::safe_name(filename.as_str()) {
            return Err(RestoreFailure::Refused);
        }
        let dir =
            super::windows::open_destination(&destination).map_err(|_| RestoreFailure::Refused)?;
        empty(&dir)?;
        let free =
            super::windows::available(&dir, &destination).map_err(|_| RestoreFailure::Refused)?;
        if download
            .size_bytes()
            .checked_add(SPACE_MARGIN)
            .is_none_or(|required| required > free)
        {
            return Err(RestoreFailure::Capacity);
        }
        Ok(Self {
            download,
            filename,
            dir,
            destination,
            free,
        })
    }

    /// Show this in the separate native confirmation. No bytes are written yet.
    pub fn preview(&self) -> String {
        format!(
            "Restaurer {} octets vérifiés vers {}. Dossier distinct vide sélectionné. Contenu uniquement, pas les ACL ni métadonnées du fichier distant. Aucun remplacement. Espace disponible observé : {} octets. Confirmer ?",
            self.download.size_bytes(),
            self.destination.join(self.filename.as_str()).display(),
            self.free,
        )
    }

    /// Only a future trusted host may call this following the native
    /// confirmation, with a live local/session authority check. The callback
    /// is NOT a substitute for an actual server ACL or remote grant.
    /// No desktop/IPC call path exists yet. The local check and commit are
    /// not an atomic distributed revocation primitive.
    pub(super) fn publish(
        self,
        journal: &journal::RemoteRestoreJournal,
        cancel: &CancellationToken,
        authorize: impl FnMut() -> bool,
    ) -> Result<RestoreReceipt, RestoreFailure> {
        let free = super::windows::available(&self.dir, &self.destination)
            .map_err(|_| RestoreFailure::Refused);
        execute_journaled(
            journal,
            &self.download,
            &self.dir,
            &self.filename,
            free,
            cancel,
            authorize,
            |part, dir, name, authorize| {
                super::windows::available(dir, &self.destination).map_err(io::Error::other)?;
                only_part(dir)?;
                super::windows::revalidate_partial(dir, part)?;
                cancelled(cancel)?;
                if !authorize() {
                    return Err(io::Error::other("Autorisation non confirmée"));
                }
                super::windows::publish(part, dir, name)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    mod sync_publication;

    use super::*;
    use cap_std::ambient_authority;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "df-remote-restore-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(&dir).unwrap();
            Self(dir)
        }
        fn dir(&self) -> Dir {
            Dir::open_ambient_dir(&self.0, ambient_authority()).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn digest(bytes: &[u8]) -> Digest {
        Digest::new(
            &Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        )
        .unwrap()
    }
    fn checked(bytes: &[u8]) -> CheckedRemoteDownload<'_> {
        let independent = digest(bytes);
        CheckedRemoteDownload::from_verified_response(
            bytes,
            bytes.len() as u64,
            &independent,
            &independent,
        )
        .unwrap()
    }

    #[test]
    fn download_requires_independent_matching_digest_and_exact_size() {
        let hash = digest(b"abc");
        let other = digest(b"abd");
        assert!(matches!(
            CheckedRemoteDownload::from_verified_response(b"abc", 3, &hash, &other),
            Err(RestoreFailure::Integrity)
        ));
        assert!(matches!(
            CheckedRemoteDownload::from_verified_response(b"abd", 3, &hash, &hash),
            Err(RestoreFailure::Integrity)
        ));
        assert!(matches!(
            CheckedRemoteDownload::from_verified_response(b"abc", 2, &hash, &hash),
            Err(RestoreFailure::Integrity)
        ));
        assert!(DisplayName::new("../private").is_err());
        assert_eq!(checked(b"").size_bytes(), 0);
        let oversized = vec![0; MAX_REMOTE_BYTES + 1];
        assert!(matches!(
            CheckedRemoteDownload::from_verified_response(
                &oversized,
                oversized.len() as u64,
                &hash,
                &hash
            ),
            Err(RestoreFailure::Capacity)
        ));
    }

    #[test]
    fn refused_capacity_and_collision_leave_no_part() {
        let fixture = Fixture::new();
        let dir = fixture.dir();
        let name = DisplayName::new("safe.txt").unwrap();
        let data = checked(b"abc");
        let cancel = CancellationToken::default();
        assert!(matches!(
            stage(&data, &dir, &name, u64::MAX, &cancel, &mut || false),
            Err(RestoreFailure::Refused)
        ));
        assert!(matches!(
            stage(&data, &dir, &name, 0, &cancel, &mut || true),
            Err(RestoreFailure::Capacity)
        ));
        let cancelled = CancellationToken::default();
        cancelled.cancel();
        assert!(matches!(
            stage(&data, &dir, &name, u64::MAX, &cancelled, &mut || true),
            Err(RestoreFailure::Cancelled)
        ));
        assert!(dir.entries().unwrap().next().is_none());
        dir.write(name.as_str(), b"keep").unwrap();
        assert!(matches!(
            stage(&data, &dir, &name, u64::MAX, &cancel, &mut || true),
            Err(RestoreFailure::DestinationNotEmpty)
        ));
        assert_eq!(dir.read(name.as_str()).unwrap(), b"keep");
        assert!(dir.symlink_metadata(PART_NAME).is_err());
    }

    #[test]
    fn revoked_after_preflight_never_has_a_published_name() {
        let fixture = Fixture::new();
        let dir = fixture.dir();
        let name = DisplayName::new("safe.txt").unwrap();
        let data = checked(b"abc");
        let mut checks = 0;
        assert!(matches!(
            stage(
                &data,
                &dir,
                &name,
                u64::MAX,
                &CancellationToken::default(),
                &mut || {
                    checks += 1;
                    checks == 1
                }
            ),
            Err(RestoreFailure::OutcomeUnconfirmed)
        ));
        assert!(dir.symlink_metadata(name.as_str()).is_err());
        assert!(dir.symlink_metadata(PART_NAME).unwrap().is_file());
    }

    #[cfg(not(windows))]
    #[test]
    fn isolated_fixture_verifies_partial_and_refuses_late_collision() {
        let fixture = Fixture::new();
        let dir = fixture.dir();
        let name = DisplayName::new("safe.txt").unwrap();
        let data = checked(b"abc");
        let part = stage(
            &data,
            &dir,
            &name,
            u64::MAX,
            &CancellationToken::default(),
            &mut || true,
        )
        .unwrap();
        assert_eq!(dir.read(&part.name).unwrap(), b"abc");
        dir.write(name.as_str(), b"keep").unwrap();
        assert!(only_part(&dir).is_err());
        // Test-only link primitive; Linux production publication is not
        // implemented. It must not replace the independently created target.
        assert!(dir.hard_link(&part.name, &dir, name.as_str()).is_err());
        assert_eq!(dir.read(name.as_str()).unwrap(), b"keep");
        assert_eq!(dir.read(&part.name).unwrap(), b"abc");
    }

    #[cfg(not(windows))]
    #[test]
    fn isolated_fixture_publishes_to_distinct_name_without_replace() {
        let fixture = Fixture::new();
        let dir = fixture.dir();
        let name = DisplayName::new("safe.txt").unwrap();
        let data = checked(b"abc");
        let part = stage(
            &data,
            &dir,
            &name,
            u64::MAX,
            &CancellationToken::default(),
            &mut || true,
        )
        .unwrap();
        only_part(&dir).unwrap();
        // Test-only Linux fixture, no production fallback to path rename.
        dir.hard_link(&part.name, &dir, name.as_str()).unwrap();
        assert_eq!(dir.read(name.as_str()).unwrap(), b"abc");
        assert_eq!(digest(&dir.read(name.as_str()).unwrap()), digest(b"abc"));
        assert!(dir.hard_link(&part.name, &dir, name.as_str()).is_err());
    }

    #[test]
    fn remote_journal_refuses_wrong_name_and_ordinary_transfer_rows() {
        let fixture = Fixture::new();
        let other = fixture.0.join("ordinary-journal.sqlite3");
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&other).is_err());
        assert!(!other.exists());
        let path = fixture.0.join("homecloud-restore-journal.sqlite3");
        let generic = journal::Journal::open(&path).unwrap();
        generic
            .plan("synthetic-source", "synthetic-destination", 1)
            .unwrap();
        drop(generic);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let original = fs::read(&path).unwrap();
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&path).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn remote_journal_never_migrates_existing_legacy_database_or_hardlink() {
        let fixture = Fixture::new();
        let legacy = fixture.0.join("legacy.sqlite3");
        let connection = rusqlite::Connection::open(&legacy).unwrap();
        // An existing v1 transfer table. The HomeCloud fixture must never
        // open it via the ordinary Journal::new migration path.
        connection.execute_batch(
            "CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL);
             PRAGMA user_version=1;",
        ).unwrap();
        drop(connection);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&legacy, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let path = fixture.0.join("homecloud-restore-journal.sqlite3");
        let original = fs::read(&legacy).unwrap();
        fs::hard_link(&legacy, &path).unwrap();
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&path).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&path).is_err());
        assert_eq!(fs::read(&legacy).unwrap(), original);
        assert_eq!(fs::read(&path).unwrap(), original);
        // Existing ordinary file also refuses; no alias-related shortcut.
        fs::remove_file(&path).unwrap();
        fs::rename(&legacy, &path).unwrap();
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&path).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        let connection = rusqlite::Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn remote_journal_refuses_existing_wal_format_without_sidecar_creation() {
        let fixture = Fixture::new();
        let path = fixture.0.join("homecloud-restore-journal.sqlite3");
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE foreign_db(id INTEGER);")
            .unwrap();
        drop(connection);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[18..20], &[2, 2]);
        for suffix in ["-wal", "-shm", "-journal"] {
            assert!(!fixture
                .0
                .join(format!("homecloud-restore-journal.sqlite3{suffix}"))
                .exists());
        }
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&path).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        for suffix in ["-wal", "-shm", "-journal"] {
            assert!(!fixture
                .0
                .join(format!("homecloud-restore-journal.sqlite3{suffix}"))
                .exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn remote_journal_refuses_file_symlink_and_symlink_parent() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let target = fixture.0.join("foreign");
        fs::write(&target, b"synthetic immutable marker").unwrap();
        let path = fixture.0.join("homecloud-restore-journal.sqlite3");
        symlink(&target, &path).unwrap();
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&path).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&path).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"synthetic immutable marker");
        let real_parent = Fixture::new();
        let alias = fixture.0.join("aliased-parent");
        symlink(&real_parent.0, &alias).unwrap();
        let aliased = alias.join("homecloud-restore-journal.sqlite3");
        assert!(journal::RemoteRestoreJournal::fixture_create_new(&aliased).is_err());
        assert!(journal::RemoteRestoreJournal::fixture_read_rows(&aliased).is_err());
        assert!(real_parent.dir().entries().unwrap().next().is_none());
    }

    // Only the Linux fixture uses a no-replace hard link then removes its
    // own synthetic part. There is still no production Linux publisher.
    #[cfg(not(windows))]
    pub(super) fn fixture_publish(part: &mut PartialCopy, dir: &Dir, name: &str) -> io::Result<()> {
        only_part(dir)?;
        dir.hard_link(&part.name, dir, name)?;
        dir.remove_file(&part.name)
    }

    #[cfg(not(windows))]
    #[test]
    fn journaled_download_records_verified_before_effect_and_refusals() {
        let journal_fixture = Fixture::new();
        let path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
        let journal = journal::RemoteRestoreJournal::fixture_create_new(&path).unwrap();
        let success = Fixture::new();
        let name = DisplayName::new("safe.txt").unwrap();
        let cancel = CancellationToken::default();
        let receipt = execute_journaled(
            &journal,
            &checked(b"abc"),
            &success.dir(),
            &name,
            Ok(u64::MAX),
            &cancel,
            || true,
            |part, dir, name, authorize| {
                let rows = journal.fixture_rows();
                assert_eq!(rows[0].status, "verified");
                assert_eq!(rows[0].copied_bytes, 3);
                assert!(rows[0].sha256.is_none());
                assert!(authorize());
                fixture_publish(part, dir, name)
            },
        )
        .unwrap();
        assert_eq!(success.dir().read("safe.txt").unwrap(), b"abc");
        assert!(success.dir().symlink_metadata(PART_NAME).is_err());

        let refusal = Fixture::new();
        assert!(matches!(
            execute_journaled(
                &journal,
                &checked(b"abc"),
                &refusal.dir(),
                &name,
                Ok(u64::MAX),
                &cancel,
                || false,
                |_, _, _, _| panic!("unauthorized publisher"),
            ),
            Err(RestoreFailure::Refused)
        ));
        assert!(refusal.dir().entries().unwrap().next().is_none());

        let late = Fixture::new();
        assert!(matches!(
            execute_journaled(
                &journal,
                &checked(b"abc"),
                &late.dir(),
                &name,
                Ok(u64::MAX),
                &cancel,
                || true,
                |part, dir, name, _| {
                    dir.write(name, b"keep")?;
                    fixture_publish(part, dir, name)
                },
            ),
            Err(RestoreFailure::OutcomeUnconfirmed)
        ));
        assert_eq!(late.dir().read("safe.txt").unwrap(), b"keep");
        assert_eq!(late.dir().read(PART_NAME).unwrap(), b"abc");

        drop(journal);
        let rows = journal::RemoteRestoreJournal::fixture_read_rows(&path).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[0].id > rows[1].id && rows[1].id > rows[2].id);
        assert_eq!(rows[0].status, "verified");
        assert!(rows[0].error.is_some());
        assert!(rows[0].partial_name.is_some());
        assert_eq!(rows[1].status, "failed");
        assert_eq!(rows[1].copied_bytes, 0);
        assert!(rows[1].partial_name.is_none());
        assert_eq!(rows[2].id, receipt.journal_id);
        assert_eq!(rows[2].status, "published");
        assert_eq!(rows[2].copied_bytes, 3);
        assert!(rows[2].partial_name.is_none());
        for row in rows {
            assert_eq!(row.source, "homecloud_remote_download");
            assert_eq!(row.destination, "native_selected_destination");
            assert!(row.sha256.is_none());
            assert!(
                !super::super::reports::ReportRow::try_from(&row)
                    .unwrap()
                    .restore_candidate
            );
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn journal_verification_write_failure_prevents_publication() {
        let journal_fixture = Fixture::new();
        let path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
        let journal = journal::RemoteRestoreJournal::fixture_create_new(&path).unwrap();
        journal.fixture_refuse_verification_record();
        let destination = Fixture::new();
        let name = DisplayName::new("safe.txt").unwrap();
        assert!(matches!(
            execute_journaled(
                &journal,
                &checked(b"abc"),
                &destination.dir(),
                &name,
                Ok(u64::MAX),
                &CancellationToken::default(),
                || true,
                |_, _, _, _| panic!("unrecorded verification must not publish"),
            ),
            Err(RestoreFailure::OutcomeUnconfirmed)
        ));
        assert!(destination.dir().symlink_metadata("safe.txt").is_err());
        assert_eq!(destination.dir().read(PART_NAME).unwrap(), b"abc");
        drop(journal);
        let rows = journal::RemoteRestoreJournal::fixture_read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "copying");
        assert_eq!(rows[0].copied_bytes, 0);
        assert!(rows[0].partial_name.is_some());
    }

    #[cfg(not(windows))]
    #[test]
    fn journal_final_write_failure_never_fabricates_success_or_retries() {
        let journal_fixture = Fixture::new();
        let path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
        let journal = journal::RemoteRestoreJournal::fixture_create_new(&path).unwrap();
        journal.fixture_refuse_publication_record();
        let destination = Fixture::new();
        let name = DisplayName::new("safe.txt").unwrap();
        assert!(matches!(
            execute_journaled(
                &journal,
                &checked(b"abc"),
                &destination.dir(),
                &name,
                Ok(u64::MAX),
                &CancellationToken::default(),
                || true,
                |part, dir, name, _| fixture_publish(part, dir, name),
            ),
            Err(RestoreFailure::OutcomeUnconfirmed)
        ));
        // The disk effect actually happened, but the verified record cannot
        // be promoted to published. No automatic retry or rollback.
        assert_eq!(destination.dir().read("safe.txt").unwrap(), b"abc");
        assert!(destination.dir().symlink_metadata(PART_NAME).is_err());
        drop(journal);
        let rows = journal::RemoteRestoreJournal::fixture_read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "verified");
        assert!(rows[0].partial_name.is_some());
        assert!(rows[0].sha256.is_none());
        assert!(
            !super::super::reports::ReportRow::try_from(&rows[0])
                .unwrap()
                .restore_candidate
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_fixture_uses_native_handle_publication_and_refuses_late_collision() {
        let fixture = Fixture::new();
        let journal_fixture = Fixture::new();
        let journal_path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
        let journal = journal::RemoteRestoreJournal::fixture_create_new(&journal_path).unwrap();
        let filename = DisplayName::new("safe.txt").unwrap();
        let plan =
            PreparedRemoteRestore::prepare(checked(b"abc"), fixture.0.clone(), filename.clone())
                .unwrap();
        assert!(plan.preview().contains("3 octets"));
        let receipt = plan
            .publish(&journal, &CancellationToken::default(), || true)
            .unwrap();
        assert_eq!(receipt.size_bytes, 3);
        let expected: [u8; 32] = Sha256::digest(b"abc").into();
        assert_eq!(receipt.source_sha256, expected);
        assert_eq!(fs::read(fixture.0.join("safe.txt")).unwrap(), b"abc");
        assert!(!fixture.0.join(PART_NAME).exists());
        let collision = Fixture::new();
        let plan =
            PreparedRemoteRestore::prepare(checked(b"abc"), collision.0.clone(), filename).unwrap();
        fs::write(collision.0.join("safe.txt"), b"keep").unwrap();
        assert!(matches!(
            plan.publish(&journal, &CancellationToken::default(), || true),
            Err(RestoreFailure::DestinationNotEmpty)
        ));
        assert_eq!(fs::read(collision.0.join("safe.txt")).unwrap(), b"keep");
        assert!(!collision.0.join(PART_NAME).exists());

        drop(journal);
        let rows = journal::RemoteRestoreJournal::fixture_read_rows(&journal_path).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].status, "failed");
        assert_eq!(rows[0].copied_bytes, 0);
        assert!(rows[0].partial_name.is_none());
        assert_eq!(rows[1].id, receipt.journal_id);
        assert_eq!(rows[1].status, "published");
        assert_eq!(rows[1].copied_bytes, 3);
        assert!(rows[1].partial_name.is_none());
        for row in rows {
            assert_eq!(row.source, "homecloud_remote_download");
            assert_eq!(row.destination, "native_selected_destination");
            assert!(row.sha256.is_none());
            assert!(
                !super::super::reports::ReportRow::try_from(&row)
                    .unwrap()
                    .restore_candidate
            );
        }
    }
}
