//! #39: deliberately test-only. No renderer, picker or runtime entry point.
//! Real NTFS proof for an owned synthetic single-stream fixture only.
use super::*;
use crate::transfer::{copy_to_partial, verify_partial};
use diskforge_scanner::CancellationToken;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    os::windows::ffi::OsStrExt,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::GENERIC_READ,
    Storage::FileSystem::{
        FileDispositionInfo, GetDiskFreeSpaceExW, SetFileInformationByHandle,
        FILE_DISPOSITION_INFO, FILE_WRITE_DATA,
    },
};

const NAME: &str = "synthetic.bin";
const CONTENT: &[u8] = b"DiskForge #39 synthetic fixture only";
const MAX: u64 = 4096;

// Never run deletion experiments on a developer workstation. These tests are
// compiled everywhere on Windows but performed only on a GitHub-hosted CI runner.
fn hosted_windows() -> bool {
    let ok = std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
        && std::env::var("RUNNER_OS").as_deref() == Ok("Windows")
        && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted");
    if !ok {
        eprintln!("#39 NOT RUN: GitHub-hosted Windows fixture only");
    }
    ok
}

struct OwnedRoot(PathBuf);
impl Drop for OwnedRoot {
    fn drop(&mut self) {
        // Exclusively created directory containing synthetic files only.
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Fixture {
    source: Dir,
    destination: Dir,
    root: Dir,
    owned: OwnedRoot, // Last: all handles are released before cleanup.
}
impl Fixture {
    fn new() -> Self {
        Self::with_setup(|_| {})
    }
    fn with_setup(setup: impl FnOnce(&Path)) -> Self {
        assert!(hosted_windows());
        let mut nonce = [0u8; 16];
        getrandom::getrandom(&mut nonce).unwrap();
        let name = format!("diskforge-39-{:032x}", u128::from_le_bytes(nonce));
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let root_path = temp.join(&name);
        fs::create_dir(&root_path).unwrap();
        let owned = OwnedRoot(root_path);
        fs::create_dir(owned.0.join("source")).unwrap();
        fs::create_dir(owned.0.join("destination")).unwrap();
        fs::write(owned.0.join("source").join(NAME), CONTENT).unwrap();
        // Construct pre-existing adverse fixture metadata before acquiring
        // the unchanged strict locks. Creating a hardlink afterwards is
        // itself denied by Windows (Win32 32), as observed in the first CI run.
        setup(&owned.0);
        let parent = Dir::open_ambient_dir(temp, ambient_authority()).unwrap();
        let root = locked_directory(&parent, &name).unwrap();
        require_ntfs(&root).unwrap();
        let source = locked_directory(&root, "source").unwrap();
        let destination = locked_directory(&root, "destination").unwrap();
        assert_ne!(identity(&source).unwrap(), identity(&destination).unwrap());
        Self {
            source,
            destination,
            root,
            owned,
        }
    }
    fn paths(&self) -> [PathBuf; 2] {
        [
            self.owned.0.join("source").join(NAME),
            self.owned.0.join("destination").join(NAME),
        ]
    }
    fn both(&self) {
        for p in self.paths() {
            assert_eq!(fs::read(p).unwrap(), CONTENT);
        }
    }
    fn free(&self) -> io::Result<u64> {
        let path: Vec<u16> = self
            .owned
            .0
            .join("destination")
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut available = 0;
        // SAFETY: NUL-terminated exclusively created fixture path, valid output.
        if unsafe {
            GetDiskFreeSpaceExW(
                path.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(available)
    }
}

fn read_proof(file: &mut File) -> io::Result<(Identity, [u8; 32])> {
    let before = info(file)?;
    let id = check_info(&before, false)?;
    let len = file_size(&before);
    if len > MAX || before.dwFileAttributes & FILE_ATTRIBUTE_READONLY != 0 {
        return Err(io::Error::other("Source ou copie refusée"));
    }
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    (&mut *file).take(MAX + 1).read_to_end(&mut bytes)?;
    let after = info(file)?;
    if check_info(&after, false)? != id
        || file_size(&after) != len
        || bytes.len() as u64 != len
        || after.dwFileAttributes != before.dwFileAttributes
    {
        return Err(io::Error::other("Preuve modifiée"));
    }
    Ok((id, Sha256::digest(&bytes).into()))
}

struct Receipt<'a> {
    fixture: &'a Fixture,
    roots: [Identity; 3],
    source: Identity,
    destination: Identity,
    digest: [u8; 32],
    created: Instant,
}
fn roots(f: &Fixture) -> io::Result<[Identity; 3]> {
    let id = |d: &Dir| identity(d).map_err(|_| io::Error::other("Dossier modifié"));
    let ids = [id(&f.root)?, id(&f.source)?, id(&f.destination)?];
    if ids[0].0 != ids[1].0 || ids[0].0 != ids[2].0 || ids[1] == ids[2] {
        return Err(io::Error::other("Dossiers incompatibles"));
    }
    Ok(ids)
}

// First confirmation in the fixture: copy only. Never use DELETE on source.
fn confirmed_copy(f: &Fixture, confirmed: bool) -> io::Result<Receipt<'_>> {
    if !confirmed {
        return Err(io::Error::other("Copie annulée"));
    }
    let ids = roots(f)?;
    require_absent(&f.destination, NAME)?;
    let mut source = open_object(&f.source, NAME, false, GENERIC_READ, FILE_SHARE_READ)?;
    let (source_id, digest) = read_proof(&mut source)?;
    // Only the known payload in this exclusively constructed CI fixture.
    let expected: [u8; 32] = Sha256::digest(CONTENT).into();
    if digest != expected {
        return Err(io::Error::other("Contenu synthétique inattendu"));
    }
    let cancel = CancellationToken::default();
    let mut partial = copy_to_partial(
        &mut source,
        &f.destination,
        39,
        CONTENT.len() as u64,
        f.free()?,
        &cancel,
        |_| {},
    )
    .map_err(|e| e.error)?;
    let verified = verify_partial(&mut source, &mut partial, &cancel)?;
    let (destination_id, reopened_hash) = read_proof(&mut partial.file)?;
    if verified.sha256 != digest
        || reopened_hash != digest
        || destination_id == source_id
        || roots(f)? != ids
    {
        return Err(io::Error::other("Copie non concordante"));
    }
    require_absent(&f.destination, NAME)?;
    crate::transfer::windows::rename_handle_no_replace(&partial.file, NAME)?;
    // Independent read from a separate no-follow handle after publication;
    // share flags match the incumbent writer but its own FILE_SHARE_READ
    // remains unchanged until both handles have been checked.
    let mut published = open_object(
        &f.destination,
        NAME,
        false,
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )?;
    if read_proof(&mut published)? != (destination_id, digest) {
        return Err(io::Error::other("Publication non confirmée"));
    }
    Ok(Receipt {
        fixture: f,
        roots: ids,
        source: source_id,
        destination: destination_id,
        digest,
        created: Instant::now(),
    })
}

struct Removal<'a> {
    receipt: Receipt<'a>,
    source: File,
    destination: File,
}
impl<'a> Receipt<'a> {
    // Separate phase, explicit proof refreshed before presenting the final
    // confirmation. Lock both objects across that confirmation and disposition.
    fn prepare_removal(self) -> io::Result<Removal<'a>> {
        let source = open_object(
            &self.fixture.source,
            NAME,
            false,
            GENERIC_READ | DELETE,
            FILE_SHARE_READ,
        )?;
        let destination = open_object(
            &self.fixture.destination,
            NAME,
            false,
            GENERIC_READ,
            FILE_SHARE_READ,
        )?;
        let mut prepared = Removal {
            receipt: self,
            source,
            destination,
        };
        prepared.revalidate()?;
        Ok(prepared)
    }
}
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    CancelledKeepBoth,
    RemovedVerified,
}
impl Removal<'_> {
    fn revalidate(&mut self) -> io::Result<()> {
        let r = &self.receipt;
        if r.created.elapsed() >= Duration::from_secs(60)
            || roots(r.fixture)? != r.roots
            || read_proof(&mut self.source)? != (r.source, r.digest)
            || read_proof(&mut self.destination)? != (r.destination, r.digest)
            || opened_identity(&r.fixture.source, NAME, false)? != r.source
            || opened_identity(&r.fixture.destination, NAME, false)? != r.destination
        {
            return Err(io::Error::other("Preuve expirée, modifiée ou étrangère"));
        }
        Ok(())
    }
    // Consumes the non-serializable in-memory confirmation candidate: no retry
    // or fallback by pathname, no delete-on-close flag, no implicit cleanup.
    fn decide(mut self, confirmed: bool) -> io::Result<Outcome> {
        if !confirmed {
            return Ok(Outcome::CancelledKeepBoth);
        }
        self.revalidate()?;
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: exact locked regular synthetic source, separate confirmation,
        // valid SDK structure and checked destination. No destination DELETE.
        if unsafe {
            SetFileInformationByHandle(
                self.source.as_raw_handle(),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        drop(self.source);
        // No success if disposition is pending on another handle or the path
        // was recreated. Never remove by name to force a desired outcome.
        require_absent(&self.receipt.fixture.source, NAME)?;
        if read_proof(&mut self.destination)? != (self.receipt.destination, self.receipt.digest) {
            return Err(io::Error::other("Retrait non confirmé"));
        }
        Ok(Outcome::RemovedVerified)
    }
}

#[test]
#[ignore = "Explicit #39 hosted Windows fixture only"]
fn ntfs_two_step_cancel_and_confirm_synthetic_only() {
    assert!(hosted_windows(), "refused: hosted Windows fixture only");
    let f = Fixture::new();
    assert!(confirmed_copy(&f, false).is_err());
    assert!(!f.paths()[1].exists());
    let receipt = confirmed_copy(&f, true).unwrap();
    f.both();
    assert_eq!(
        receipt.prepare_removal().unwrap().decide(false).unwrap(),
        Outcome::CancelledKeepBoth
    );
    f.both();
    // Fresh fixture for the separately confirmed positive path, never retry
    // an already consumed receipt after cancellation.
    let f = Fixture::new();
    let receipt = confirmed_copy(&f, true).unwrap();
    let prepared = receipt.prepare_removal().unwrap();
    for dir in [&f.source, &f.destination] {
        assert!(open_object(
            dir,
            NAME,
            false,
            FILE_WRITE_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        )
        .is_err());
        assert!(open_object(
            dir,
            NAME,
            false,
            DELETE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        )
        .is_err());
    }
    assert_eq!(prepared.decide(true).unwrap(), Outcome::RemovedVerified);
    assert!(!f.paths()[0].exists());
    assert_eq!(fs::read(&f.paths()[1]).unwrap(), CONTENT);
    eprintln!("#39 synthetic verified copy + separate cancelled/confirmed source disposition");
}

#[test]
#[ignore = "Explicit #39 hosted Windows fixture only"]
fn ntfs_two_step_refuses_collision_and_changed_source_or_destination() {
    assert!(hosted_windows(), "refused: hosted Windows fixture only");
    let f = Fixture::new();
    fs::write(&f.paths()[1], b"collision").unwrap();
    assert!(confirmed_copy(&f, true).is_err());
    assert_eq!(fs::read(&f.paths()[1]).unwrap(), b"collision");
    assert_eq!(fs::read(&f.paths()[0]).unwrap(), CONTENT);
    for side in [0, 1] {
        let f = Fixture::new();
        let receipt = confirmed_copy(&f, true).unwrap();
        fs::write(&f.paths()[side], b"changed").unwrap();
        assert!(receipt.prepare_removal().is_err());
        assert!(f.paths()[0].exists());
        assert!(f.paths()[1].exists());
    }
    // Same bytes but a distinct file identity: keep the original linked under
    // another name to prevent reuse of its file ID.
    for side in [0, 1] {
        let f = Fixture::new();
        let receipt = confirmed_copy(&f, true).unwrap();
        let dir = if side == 0 { &f.source } else { &f.destination };
        let old = open_object(
            dir,
            NAME,
            false,
            DELETE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ,
        )
        .unwrap();
        crate::transfer::windows::rename_handle_no_replace(&old, "original.bin").unwrap();
        drop(old);
        fs::write(&f.paths()[side], CONTENT).unwrap();
        assert!(receipt.prepare_removal().is_err());
        f.both();
    }
    // A hard-linked source is not an ordinary uniquely owned fixture file.
    let f = Fixture::with_setup(|root| {
        let dir = root.join("source");
        fs::hard_link(dir.join(NAME), dir.join("alias.bin")).unwrap();
    });
    let alias = f.owned.0.join("source").join("alias.bin");
    assert!(confirmed_copy(&f, true).is_err());
    assert_eq!(fs::read(&alias).unwrap(), CONTENT);
    assert!(!f.paths()[1].exists());
    // Simulate SYSTEM attribute only on the synthetic fixture.
    let f = Fixture::new();
    let wide: Vec<u16> = f.paths()[0]
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    use windows_sys::Win32::Storage::FileSystem::{
        SetFileAttributesW, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_SYSTEM,
    };
    // SAFETY: NUL-terminated exclusively created fixture path, never an OS file.
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_SYSTEM) },
        0
    );
    let refused = confirmed_copy(&f, true).is_err();
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_NORMAL) },
        0
    );
    assert!(refused);
    assert_eq!(fs::read(&f.paths()[0]).unwrap(), CONTENT);
    assert!(!f.paths()[1].exists());
    eprintln!("#39 collision, changed bytes, and identical-byte substitution refused");
}

#[test]
#[ignore = "Explicit #39 hosted Windows fixture only"]
fn ntfs_two_step_refuses_busy_source_and_target() {
    assert!(hosted_windows(), "refused: hosted Windows fixture only");
    for side in [0, 1] {
        let f = Fixture::new();
        let receipt = confirmed_copy(&f, true).unwrap();
        let dir = if side == 0 { &f.source } else { &f.destination };
        let writer = open_object(
            dir,
            NAME,
            false,
            FILE_WRITE_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )
        .unwrap();
        assert!(receipt.prepare_removal().is_err());
        drop(writer);
        f.both();
    }
    eprintln!("#39 competing writers refused before disposition");
}
