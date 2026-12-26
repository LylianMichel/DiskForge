//! #39: deliberately test-only. No renderer, picker or runtime entry point.
//! Real NTFS proof for owned synthetic fixtures only; nontrivial streams refused.
use super::*;
use crate::transfer::{copy_to_partial, verify_partial};
use diskforge_scanner::CancellationToken;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    mem::offset_of,
    os::windows::ffi::OsStrExt,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::GENERIC_READ,
    Storage::FileSystem::{
        FileDispositionInfo, FileStreamInfo, GetDiskFreeSpaceExW, GetFileInformationByHandleEx,
        SetFileInformationByHandle, FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_NORMAL,
        FILE_DISPOSITION_INFO, FILE_STREAM_INFO, FILE_WRITE_DATA,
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

// A known ordinary file must expose precisely the unnamed data stream.
// No enumeration by path, unbounded allocations, ADS reads or alternate names.
fn exact_default_stream(bytes: &[u8], expected: u64) -> io::Result<()> {
    const HEADER: usize = offset_of!(FILE_STREAM_INFO, StreamName);
    const DEFAULT_NAME: [u8; 14] = [58, 0, 58, 0, 36, 0, 68, 0, 65, 0, 84, 0, 65, 0];
    const _: () = {
        assert!(offset_of!(FILE_STREAM_INFO, NextEntryOffset) == 0);
        assert!(offset_of!(FILE_STREAM_INFO, StreamNameLength) == 4);
        assert!(offset_of!(FILE_STREAM_INFO, StreamSize) == 8);
        assert!(offset_of!(FILE_STREAM_INFO, StreamAllocationSize) == 16);
        assert!(HEADER == 24);
    };
    let refused = || io::Error::other("Flux additionnel, inconnu ou preuve ambiguë");
    if bytes.len() < HEADER + DEFAULT_NAME.len() {
        return Err(refused());
    }
    let next = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let name_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let stream_len = i64::from_le_bytes(bytes[8..16].try_into().unwrap());
    let allocation = i64::from_le_bytes(bytes[16..24].try_into().unwrap());
    if next != 0
        || name_len != DEFAULT_NAME.len() as u32
        || u64::try_from(stream_len).ok() != Some(expected)
        || allocation < 0
        || bytes[HEADER..HEADER + DEFAULT_NAME.len()] != DEFAULT_NAME
    {
        return Err(refused());
    }
    Ok(())
}

fn require_simple_stream(file: &File, expected: u64) -> io::Result<()> {
    // FILE_STREAM_INFO requires eight-byte alignment. All storage initialized,
    // a fixed 4096-byte bound; overflow, unsupported, EOF and every error refuse.
    let mut buffer = [u64::MAX; 512];
    // SAFETY: held file handle, aligned initialized buffer of the stated size.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileStreamInfo,
            buffer.as_mut_ptr().cast(),
            size_of::<[u64; 512]>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: buffer completely initialized, byte view within allocation.
    let bytes = unsafe {
        std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), size_of::<[u64; 512]>())
    };
    exact_default_stream(bytes, expected)
}

fn read_proof(file: &mut File) -> io::Result<(Identity, [u8; 32])> {
    let before = info(file)?;
    let id = check_info(&before, false)?;
    let len = file_size(&before);
    if len > MAX
        || !matches!(
            before.dwFileAttributes,
            FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NORMAL
        )
    {
        return Err(io::Error::other("Source ou copie refusée"));
    }
    require_simple_stream(file, len)?;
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
    require_simple_stream(file, len)?;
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
    use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_SYSTEM};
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

#[test]
#[ignore = "Explicit #39 hosted Windows fixture only"]
fn ntfs_two_step_refuses_ads_before_copy_and_removal() {
    assert!(hosted_windows(), "refused: hosted Windows fixture only");
    // Parse failure must never become authorization. A bounded incomplete,
    // multi-record, oversized-name or incorrect-size response is refused.
    let mut wire = [0u8; 38];
    wire[4..8].copy_from_slice(&14u32.to_le_bytes());
    wire[8..16].copy_from_slice(&(CONTENT.len() as i64).to_le_bytes());
    wire[24..38].copy_from_slice(&[58, 0, 58, 0, 36, 0, 68, 0, 65, 0, 84, 0, 65, 0]);
    assert!(exact_default_stream(&wire, CONTENT.len() as u64).is_ok());
    assert!(exact_default_stream(&wire[..37], CONTENT.len() as u64).is_err());
    assert!(exact_default_stream(&wire, CONTENT.len() as u64 + 1).is_err());
    let mut invalid = wire;
    invalid[0..4].copy_from_slice(&40u32.to_le_bytes());
    assert!(exact_default_stream(&invalid, CONTENT.len() as u64).is_err());
    let mut invalid = wire;
    invalid[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(exact_default_stream(&invalid, CONTENT.len() as u64).is_err());
    let mut invalid = wire;
    invalid[24] = 0;
    assert!(exact_default_stream(&invalid, CONTENT.len() as u64).is_err());

    const ADS: &str = "synthetic.bin:fixture-metadata";
    const EXTRA: &[u8] = b"synthetic extra data";
    let f = Fixture::with_setup(|root| {
        fs::write(root.join("source").join(ADS), EXTRA).unwrap();
    });
    let extra = f.owned.0.join("source").join(ADS);
    // Verify the exact stream gate fails on a real ADS-bearing file, not just
    // a generic selection failure. Neither stream is ever copied or removed.
    let source = open_object(&f.source, NAME, false, GENERIC_READ, FILE_SHARE_READ).unwrap();
    assert!(require_simple_stream(&source, CONTENT.len() as u64).is_err());
    drop(source);
    assert!(confirmed_copy(&f, true).is_err());
    assert_eq!(fs::read(&extra).unwrap(), EXTRA);
    assert_eq!(fs::read(&f.paths()[0]).unwrap(), CONTENT);
    assert!(!f.paths()[1].exists());

    // A named stream added after the verified copy, on either exact file,
    // must invalidate the second confirmation even if default bytes/IDs match.
    for side in [0, 1] {
        let f = Fixture::new();
        let receipt = confirmed_copy(&f, true).unwrap();
        let dir = if side == 0 { &f.source } else { &f.destination };
        let folder = if side == 0 { "source" } else { "destination" };
        let extra = f.owned.0.join(folder).join(ADS);
        fs::write(&extra, EXTRA).unwrap();
        let file = open_object(dir, NAME, false, GENERIC_READ, FILE_SHARE_READ).unwrap();
        assert_eq!(
            info_id(&info(&file).unwrap()).unwrap(),
            if side == 0 {
                receipt.source
            } else {
                receipt.destination
            }
        );
        assert!(require_simple_stream(&file, CONTENT.len() as u64).is_err());
        drop(file);
        assert!(receipt.prepare_removal().is_err());
        f.both();
        assert_eq!(fs::read(&extra).unwrap(), EXTRA);
    }
    eprintln!(
        "#39 ADS before copy and after either side's publication refused; both streams intact"
    );
}
