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

#[cfg(windows)]
#[derive(Clone, Eq, PartialEq)]
pub struct RestoreReceipt {
    pub size_bytes: u64,
    pub source_sha256: [u8; 32],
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
    pub fn publish(
        self,
        cancel: &CancellationToken,
        mut authorize: impl FnMut() -> bool,
    ) -> Result<RestoreReceipt, RestoreFailure> {
        let free = super::windows::available(&self.dir, &self.destination)
            .map_err(|_| RestoreFailure::Refused)?;
        let mut part = stage(
            &self.download,
            &self.dir,
            &self.filename,
            free,
            cancel,
            &mut authorize,
        )?;
        let publish = (|| -> io::Result<()> {
            super::windows::available(&self.dir, &self.destination).map_err(io::Error::other)?;
            only_part(&self.dir)?;
            super::windows::revalidate_partial(&self.dir, &part)?;
            cancelled(cancel)?;
            if !authorize() {
                return Err(io::Error::other("Autorisation non confirmée"));
            }
            super::windows::publish(&mut part, &self.dir, self.filename.as_str())
        })();
        publish.map_err(|_| RestoreFailure::OutcomeUnconfirmed)?;
        Ok(RestoreReceipt {
            size_bytes: self.download.size_bytes(),
            source_sha256: self.download.digest,
        })
    }
}

#[cfg(test)]
mod tests {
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
            fs::create_dir(&dir).unwrap();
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

    #[cfg(windows)]
    #[test]
    fn windows_fixture_uses_native_handle_publication_and_refuses_late_collision() {
        let fixture = Fixture::new();
        let filename = DisplayName::new("safe.txt").unwrap();
        let plan =
            PreparedRemoteRestore::prepare(checked(b"abc"), fixture.0.clone(), filename.clone())
                .unwrap();
        assert!(plan.preview().contains("3 octets"));
        let receipt = plan
            .publish(&CancellationToken::default(), || true)
            .unwrap();
        assert_eq!(receipt.size_bytes, 3);
        assert_eq!(fs::read(fixture.0.join("safe.txt")).unwrap(), b"abc");
        assert!(!fixture.0.join(PART_NAME).exists());
        let collision = Fixture::new();
        let plan =
            PreparedRemoteRestore::prepare(checked(b"abc"), collision.0.clone(), filename).unwrap();
        fs::write(collision.0.join("safe.txt"), b"keep").unwrap();
        assert!(matches!(
            plan.publish(&CancellationToken::default(), || true),
            Err(RestoreFailure::DestinationNotEmpty)
        ));
        assert_eq!(fs::read(collision.0.join("safe.txt")).unwrap(), b"keep");
        assert!(!collision.0.join(PART_NAME).exists());
    }
}
