//! Windows fixture-only observation of a PE through a retained read handle.
//! WinVerifyTrust is an offline observation, never approval of any reader.
//! No process, runtime/IPC caller, certificate import, signer pin or fallback.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    io::{Seek, SeekFrom, Write},
    path::Prefix,
};
use windows_sys::Win32::{
    Security::WinTrust::{
        WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
        WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_DISABLE_MD2_MD4,
        WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    },
    Storage::FileSystem::{GetFinalPathNameByHandleW, FILE_NAME_NORMALIZED, VOLUME_NAME_DOS},
};

const MAX_PE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WIDE: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PeMachine {
    X64,
    Arm64,
}

// Header observation only, not validation of executable image semantics.
// No data is mapped or run. No other architecture or format is inspected.
fn pe_machine(bytes: &[u8]) -> Option<PeMachine> {
    if bytes.get(..2)? != b"MZ" {
        return None;
    }
    let header = u32::from_le_bytes(bytes.get(60..64)?.try_into().ok()?) as usize;
    if !(64..=1024 * 1024).contains(&header) || bytes.get(header..header + 4)? != b"PE\0\0" {
        return None;
    }
    let optional = u16::from_le_bytes(bytes.get(header + 20..header + 22)?.try_into().ok()?);
    if optional < 2 || bytes.get(header + 24..header + 26)? != b"\x0b\x02" {
        return None;
    }
    bytes.get(header + 24..header + 24 + usize::from(optional))?;
    match bytes.get(header + 4..header + 6)? {
        [0x64, 0x86] => Some(PeMachine::X64),
        [0x64, 0xaa] => Some(PeMachine::Arm64),
        _ => None,
    }
}

// Syntax must be checked before volume or filesystem calls. All callers are
// private tests: an exclusively owned fixture or the one fixed hosted OS path.
fn reader_parts(path: &Path) -> Result<(PathBuf, Vec<String>, String), Refusal> {
    crate::path_policy::conservative_subfolder_syntax(path).map_err(|_| "path refused")?;
    let mut base = PathBuf::new();
    let mut names = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix)
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) =>
            {
                base.push(prefix.as_os_str());
            }
            Component::RootDir => base.push(component.as_os_str()),
            Component::Normal(name) => {
                let name = checked_name(name).map_err(|_| "name refused")?;
                if name.contains('~') || name.starts_with([' ', '.']) {
                    return Err("alias refused");
                }
                names.push(name.to_owned());
            }
            _ => return Err("path refused"),
        }
    }
    let leaf = names.pop().ok_or("file required")?;
    let (stem, extension) = leaf.rsplit_once('.').ok_or("not PE name")?;
    if names.is_empty()
        || stem.is_empty()
        || stem.contains('.')
        || !extension.eq_ignore_ascii_case("exe")
    {
        return Err("not PE name");
    }
    Ok((base, names, leaf))
}

fn final_path(file: &File, requested: &Path) -> Result<Vec<u16>, Refusal> {
    let mut buffer = vec![0u16; MAX_WIDE];
    // SAFETY: held read handle and bounded writable UTF-16 output buffer.
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
        )
    } as usize;
    if length == 0 || length >= buffer.len() || buffer[length] != 0 {
        return Err("final path unavailable");
    }
    let observed = String::from_utf16(&buffer[..length]).map_err(|_| "final path invalid")?;
    let observed = observed.strip_prefix(r"\\?\").ok_or("final path not DOS")?;
    let requested = requested.to_str().ok_or("path invalid")?;
    let requested = requested.strip_prefix(r"\\?\").unwrap_or(requested);
    // Mismatched aliases/canonical spelling refuse. The relative re-open
    // also verifies actual object identity, not merely this path equality.
    if !observed.eq_ignore_ascii_case(requested) {
        return Err("final path changed");
    }
    buffer.truncate(length + 1);
    Ok(buffer)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct MetadataFingerprint {
    parent: Identity,
    executable: Identity,
    length: u64,
    attributes: u32,
    last_write: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PeFingerprint {
    metadata: MetadataFingerprint,
    machine: PeMachine,
    hash: [u8; 32],
}

struct LockedReader {
    ancestors: Vec<Dir>,
    ancestor_ids: Vec<Identity>,
    file: File,
    requested: PathBuf,
    leaf: String,
}

impl LockedReader {
    fn open(path: &Path) -> Result<Self, Refusal> {
        let (base, names, leaf) = reader_parts(path)?;
        crate::volume::validate_local_folder(path).map_err(|_| "volume refused")?;
        let mut ancestors =
            vec![Dir::open_ambient_dir(base, ambient_authority())
                .map_err(|_| "volume unavailable")?];
        let mut ancestor_ids = Vec::new();
        for name in names {
            let directory = locked_directory(ancestors.last().unwrap(), &name)
                .map_err(|_| "ancestor unavailable or busy")?;
            ancestor_ids.push(identity(&directory).map_err(|_| "ancestor identity unavailable")?);
            ancestors.push(directory);
        }
        let parent = ancestors.last().unwrap();
        require_ntfs(parent).map_err(|_| "not NTFS")?;
        let file = open_object(
            parent,
            &leaf,
            false,
            FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            FILE_SHARE_READ,
        )
        .map_err(|_| "executable unavailable or busy")?;
        let lock = Self {
            ancestors,
            ancestor_ids,
            file,
            requested: path.to_owned(),
            leaf,
        };
        lock.metadata()?;
        Ok(lock)
    }

    fn metadata(&self) -> Result<MetadataFingerprint, Refusal> {
        crate::volume::validate_local_folder(&self.requested).map_err(|_| "volume refused")?;
        let parent = self.ancestors.last().unwrap();
        require_ntfs(parent).map_err(|_| "not NTFS")?;
        for (dir, expected) in self.ancestors.iter().skip(1).zip(&self.ancestor_ids) {
            if identity(dir).map_err(|_| "ancestor identity unavailable")? != *expected {
                return Err("ancestor changed");
            }
        }
        let parent_id = identity(parent).map_err(|_| "parent identity unavailable")?;
        let observed = info(&self.file).map_err(|_| "file identity unavailable")?;
        let executable = check_info(&observed, false).map_err(|_| {
            if crate::path_policy::forbidden_content_attributes(observed.dwFileAttributes) {
                "forbidden reader attributes"
            } else if observed.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
                "reader is directory"
            } else if observed.nNumberOfLinks != 1 {
                "reader link count is not exactly one"
            } else {
                "reader identity unavailable"
            }
        })?;
        if parent_id.0 != executable.0
            || opened_identity(parent, &self.leaf, false)
                .map_err(|_| "file identity unavailable")?
                != executable
        {
            return Err("executable binding changed");
        }
        final_path(&self.file, &self.requested)?;
        let length = file_size(&observed);
        if length == 0 || length > MAX_PE_BYTES {
            return Err("PE size refused");
        }
        Ok(MetadataFingerprint {
            parent: parent_id,
            executable,
            length,
            attributes: observed.dwFileAttributes,
            last_write: (u64::from(observed.ftLastWriteTime.dwHighDateTime) << 32)
                | u64::from(observed.ftLastWriteTime.dwLowDateTime),
        })
    }

    fn fingerprint(&mut self) -> Result<PeFingerprint, Refusal> {
        let metadata = self.metadata()?;
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|_| "seek refused")?;
        let mut bytes = Vec::new();
        (&mut self.file)
            .take(MAX_PE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "PE read refused")?;
        if bytes.len() as u64 != metadata.length || self.metadata()? != metadata {
            return Err("PE changed");
        }
        let machine = pe_machine(&bytes).ok_or("PE header refused")?;
        Ok(PeFingerprint {
            metadata,
            machine,
            hash: Sha256::digest(&bytes).into(),
        })
    }
}

// Even a zero return is not revocation freshness, signer identity, a trusted
// independent manifest, protected install evidence, or the absence of mapping
// and TOCTOU races. The provider result is not converted into ReaderEvidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OfflineProviderObservation {
    verify_status: i32,
    close_status: i32,
}

fn offline_provider(lock: &mut LockedReader) -> Result<OfflineProviderObservation, Refusal> {
    let file_path = final_path(&lock.file, &lock.requested)?;
    lock.file
        .seek(SeekFrom::Start(0))
        .map_err(|_| "seek refused")?;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: file_path.as_ptr(),
        hFile: lock.file.as_raw_handle(),
        ..Default::default()
    };
    let mut trust = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL
            | WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT
            | WTD_DISABLE_MD2_MD4,
        ..Default::default()
    };
    // SAFETY: the documented SDK structures, path buffer and exact retained
    // read handle live through verification and close. No UI, no network URL
    // retrieval, no trust-store or association modification by this code.
    let verify_status = unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action,
            (&mut trust as *mut WINTRUST_DATA).cast(),
        )
    };
    // VERIFY allocates opaque provider state; always request CLOSE, including
    // on a nonzero verify status. A failed close remains uncertainty.
    trust.dwStateAction = WTD_STATEACTION_CLOSE;
    let close_status = unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action,
            (&mut trust as *mut WINTRUST_DATA).cast(),
        )
    };
    Ok(OfflineProviderObservation {
        verify_status,
        close_status,
    })
}

#[derive(Debug, Eq, PartialEq)]
struct BlockedReaderObservation {
    fingerprint: PeFingerprint,
    provider: OfflineProviderObservation,
}

// No success/authorization variant, no caller besides fixtures. Two full
// independent SHA-256 reads around the actual provider call ensure the
// observation did not see different bytes, but cannot exclude all ABA races.
fn observe_reader(lock: &mut LockedReader) -> Result<BlockedReaderObservation, Refusal> {
    let before = lock.fingerprint()?;
    let provider = offline_provider(lock)?;
    if lock.fingerprint()? != before {
        return Err("PE or identity changed");
    }
    Ok(BlockedReaderObservation {
        fingerprint: before,
        provider,
    })
}

mod tests {
    use super::*;
    use std::{
        env, fs,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT: AtomicU64 = AtomicU64::new(1);

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = env::temp_dir().canonicalize().unwrap().join(format!(
                "df-reader-proof-{}-{stamp}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // Intentionally non-runnable PE-shaped bytes, no code, no certificate.
    // They exercise actual local trust refusal; no claim of a valid image.
    fn synthetic_pe() -> Vec<u8> {
        let mut body = vec![0u8; 512];
        body[..2].copy_from_slice(b"MZ");
        body[60..64].copy_from_slice(&0x80u32.to_le_bytes());
        body[0x80..0x84].copy_from_slice(b"PE\0\0");
        body[0x84..0x86].copy_from_slice(&0xaa64u16.to_le_bytes());
        body[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
        body[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        body
    }

    fn signature_refusal(status: i32) -> bool {
        // Missing/unsupported signature, subject not trusted, or bad digest.
        // Parameter failures, unknown provider and arbitrary nonzero values
        // must not be mistaken for an exercised signature rejection.
        matches!(
            status as u32,
            0x800b0100 | 0x800b0003 | 0x800b0004 | 0x80096010
        )
    }

    #[test]
    fn p11_013_reader_fixture_real_provider_refuses_unsigned_and_tampered_pe() {
        let fixture = Fixture::new();
        let path = fixture.0.join("reader.exe");
        let body = synthetic_pe();
        fs::write(&path, &body).unwrap();
        let mut locked = LockedReader::open(&path).unwrap();
        // Ask for competing write only, without modifying fixture content.
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        let initial = observe_reader(&mut locked).unwrap();
        let independent: [u8; 32] = Sha256::digest(&body).into();
        assert_eq!(initial.fingerprint.hash, independent);
        assert!(
            signature_refusal(initial.provider.verify_status),
            "unexpected provider status {:#010x}",
            initial.provider.verify_status as u32
        );
        drop(locked);
        assert_eq!(fs::read(&path).unwrap(), body);

        // Only mutate this test's own fixture, retaining length and identity.
        let mut tampered = body;
        tampered[511] ^= 0x80;
        fs::write(&path, &tampered).unwrap();
        let mut locked = LockedReader::open(&path).unwrap();
        let later = observe_reader(&mut locked).unwrap();
        assert_eq!(
            later.fingerprint.metadata.executable,
            initial.fingerprint.metadata.executable
        );
        assert_eq!(
            later.fingerprint.metadata.length,
            initial.fingerprint.metadata.length
        );
        assert_ne!(later.fingerprint.hash, initial.fingerprint.hash);
        assert!(
            signature_refusal(later.provider.verify_status),
            "unexpected provider status {:#010x}",
            later.provider.verify_status as u32
        );
        drop(locked);
        assert_eq!(fs::read(&path).unwrap(), tampered);
        writeln!(
            std::io::stderr().lock(),
            "P11_013_READER_PROVIDER synthetic_verifies=2 blocked=true initial_status={:#010x} initial_close={:#010x} tampered_status={:#010x} tampered_close={:#010x}",
            initial.provider.verify_status as u32,
            initial.provider.close_status as u32,
            later.provider.verify_status as u32,
            later.provider.close_status as u32
        )
        .unwrap();
    }

    #[test]
    fn p11_013_reader_identical_bytes_replaced_identity_and_link_refuse() {
        let fixture = Fixture::new();
        let path = fixture.0.join("reader.exe");
        let retained = fixture.0.join("retained.exe");
        let body = synthetic_pe();
        fs::write(&path, &body).unwrap();
        let mut lock = LockedReader::open(&path).unwrap();
        let first = lock.fingerprint().unwrap();
        drop(lock);
        // Keep the original file alive: the replacement cannot reuse its ID.
        fs::rename(&path, &retained).unwrap();
        fs::write(&path, &body).unwrap();
        let mut lock = LockedReader::open(&path).unwrap();
        let second = lock.fingerprint().unwrap();
        assert_eq!(first.hash, second.hash);
        assert_ne!(first.metadata.executable, second.metadata.executable);
        drop(lock);
        fs::hard_link(&path, fixture.0.join("linked.exe")).unwrap();
        assert!(LockedReader::open(&path).is_err());
        assert_eq!(fs::read(&retained).unwrap(), body);
    }

    #[test]
    fn p11_013_reader_unsafe_syntax_and_non_pe_never_enter_provider() {
        for path in [
            r"\\server\share\reader.exe",
            r"\\?\UNC\server\share\reader.exe",
            r"C:reader.exe",
            r"C:\Fixture\..\reader.exe",
            r"C:\Fixture\reader.exe:alt",
            r"C:\Fixture\READER~1.EXE",
            r"C:\Fixture\double.txt.exe",
            r"C:\Fixture\script.txt",
        ] {
            assert!(reader_parts(Path::new(path)).is_err());
        }
        assert_eq!(pe_machine(b"not PE"), None);
        let mut changed = synthetic_pe();
        changed[0x98] = 0;
        assert_eq!(pe_machine(&changed), None);
    }

    #[test]
    fn p11_013_reader_hosted_fixed_system_candidate_only_observation() {
        // Never open non-fixture executable bytes on user/self-hosted PCs.
        // No path comes from the registry, renderer or environment.
        let is = |name, expected| env::var(name).ok().as_deref() == Some(expected);
        if !is("GITHUB_ACTIONS", "true")
            || !is("RUNNER_ENVIRONMENT", "github-hosted")
            || !is("RUNNER_OS", "Windows")
            || !is("GITHUB_REPOSITORY", "LylianMichel/DiskForge")
            || !is("GITHUB_EVENT_NAME", "pull_request")
            || !is(
                "GITHUB_HEAD_REF",
                "test/p11-013-offline-reader-observation-100",
            )
            || !is("GITHUB_BASE_REF", "dev")
        {
            writeln!(
                std::io::stderr().lock(),
                "P11_013_READER_HOSTED NOT_RUN_OUTSIDE_HOSTED_PR"
            )
            .unwrap();
            return;
        }

        // At most this one familiar system reader name. It is not necessarily
        // installed, a direct .txt association, signed, protected or single
        // link (Windows component-store files may be hard-linked).
        let result = LockedReader::open(Path::new(r"C:\Windows\System32\notepad.exe"))
            .and_then(|mut lock| observe_reader(&mut lock));
        match result {
            Ok(observed) => {
                writeln!(
                    std::io::stderr().lock(),
                    "P11_013_READER_HOSTED stable_pe=true machine={:?} provider_status={:#010x} close_status={:#010x} signer_pin=UNKNOWN blocked=true",
                    observed.fingerprint.machine,
                    observed.provider.verify_status as u32,
                    observed.provider.close_status as u32
                )
                .unwrap();
            }
            Err(reason) => {
                // Refusal/unknown is honest evidence, not an Authenticode
                // success. No executable path, SHA or identity is emitted.
                writeln!(
                    std::io::stderr().lock(),
                    "P11_013_READER_HOSTED blocked=true observation_unavailable={reason}"
                )
                .unwrap();
            }
        }
    }

    // Explicit hosted QA observation; never a runtime reader grant.
    #[test]
    #[ignore = "explicit isolated hosted Windows fixture only"]
    fn p11_013_reader_actual_built_candidate_observation() {
        let is = |name, expected| env::var(name).ok().as_deref() == Some(expected);
        assert!(is("GITHUB_ACTIONS", "true"));
        assert!(is("RUNNER_ENVIRONMENT", "github-hosted"));
        assert!(is("RUNNER_OS", "Windows"));
        assert!(is("RUNNER_ARCH", "ARM64"));
        assert!(is("GITHUB_REPOSITORY", "LylianMichel/DiskForge"));
        assert!(is("GITHUB_EVENT_NAME", "pull_request"));
        assert!(is(
            "GITHUB_HEAD_REF",
            "test/p11-013-reader-candidate-observation-100",
        ));
        assert!(is("GITHUB_BASE_REF", "dev"));

        // The script creates this unique fixed directory from scratch.
        // No path from registry, command line, renderer or environment.
        let path = Path::new(
            r"C:\df-reader-proof-9e2ce873\target\aarch64-pc-windows-msvc\release\examples\controlled_text_reader_candidate.exe",
        );
        let expected = env::var("DF_QA_EXPECTED_SHA256").expect("missing build fixture hash");
        assert!(expected.len() == 64 && expected.as_bytes().iter().all(u8::is_ascii_hexdigit));

        // The build output must remain refused; the separate QA clone
        // does not change or establish trust in the original executable.
        assert_eq!(
            LockedReader::open(path).err(),
            Some("reader link count is not exactly one")
        );
        let copy_path = Path::new(r"C:\df-reader-proof-9e2ce873\isolated-copy\candidate.exe");

        fn fixed_parent(path: &Path) -> (Vec<Dir>, Vec<Identity>, String) {
            let (base, names, leaf) = reader_parts(path).unwrap();
            crate::volume::validate_local_folder(path).unwrap();
            let mut ancestors = vec![Dir::open_ambient_dir(base, ambient_authority()).unwrap()];
            let mut ancestor_ids = Vec::new();
            for name in names {
                let directory = locked_directory(ancestors.last().unwrap(), &name).unwrap();
                ancestor_ids.push(identity(&directory).unwrap());
                ancestors.push(directory);
            }
            require_ntfs(ancestors.last().unwrap()).unwrap();
            (ancestors, ancestor_ids, leaf)
        }

        fn original_metadata(
            original: &File,
            ancestors: &[Dir],
            ancestor_ids: &[Identity],
            leaf: &str,
            path: &Path,
        ) -> (Identity, u32, u32, u64, u64) {
            crate::volume::validate_local_folder(path).unwrap();
            let parent = ancestors.last().unwrap();
            require_ntfs(parent).unwrap();
            for (dir, expected) in ancestors.iter().skip(1).zip(ancestor_ids) {
                assert_eq!(identity(dir).unwrap(), *expected);
            }
            let o = info(original).unwrap();
            assert!(!crate::path_policy::forbidden_content_attributes(
                o.dwFileAttributes
            ));
            assert_eq!(o.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY, 0);
            assert!(o.nNumberOfLinks > 1);
            let id = info_id(&o).unwrap();
            assert_eq!(identity(parent).unwrap().0, id.0);
            let size = file_size(&o);
            assert!(size > 0 && size <= MAX_PE_BYTES);
            let stamp = |i: &BY_HANDLE_FILE_INFORMATION| {
                (u64::from(i.ftLastWriteTime.dwHighDateTime) << 32)
                    | u64::from(i.ftLastWriteTime.dwLowDateTime)
            };
            let snapshot = (id, o.dwFileAttributes, o.nNumberOfLinks, size, stamp(&o));
            final_path(original, path).unwrap();
            let rebound =
                open_object(parent, leaf, false, FILE_READ_ATTRIBUTES, FILE_SHARE_READ).unwrap();
            let r = info(&rebound).unwrap();
            assert_eq!(
                snapshot,
                (
                    info_id(&r).unwrap(),
                    r.dwFileAttributes,
                    r.nNumberOfLinks,
                    file_size(&r),
                    stamp(&r),
                )
            );
            final_path(&rebound, path).unwrap();
            snapshot
        }

        fn read_bounded(file: &mut File, expected_length: u64) -> Vec<u8> {
            file.seek(SeekFrom::Start(0)).unwrap();
            let mut bytes = Vec::new();
            (&mut *file)
                .take(MAX_PE_BYTES + 1)
                .read_to_end(&mut bytes)
                .unwrap();
            assert_eq!(bytes.len() as u64, expected_length);
            assert_eq!(pe_machine(&bytes), Some(PeMachine::Arm64));
            bytes
        }

        let (source_dirs, source_ids, source_leaf) = fixed_parent(path);
        let source_parent = source_dirs.last().unwrap();
        let mut source = open_object(
            source_parent,
            &source_leaf,
            false,
            FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            FILE_SHARE_READ,
        )
        .unwrap();
        let before = original_metadata(&source, &source_dirs, &source_ids, &source_leaf, path);
        let bytes = read_bounded(&mut source, before.3);
        let expected_digest: [u8; 32] = Sha256::digest(&bytes).into();
        let digest: String = expected_digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert!(digest.eq_ignore_ascii_case(&expected));
        assert_eq!(
            original_metadata(&source, &source_dirs, &source_ids, &source_leaf, path),
            before
        );

        // Only a new file under the separately created hosted fixture folder.
        // The source is not passed to WinTrust, and is never approved.
        let (copy_dirs, copy_ids, copy_leaf) = fixed_parent(copy_path);
        let copy_parent = copy_dirs.last().unwrap();
        assert!(copy_parent.entries().unwrap().next().is_none());
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .share_mode(0)
            .follow(FollowSymlinks::No);
        let mut output = copy_parent.open_with(&copy_leaf, &options).unwrap();
        let initial_copy = info(&output).unwrap();
        let copy_id = check_info(&initial_copy, false).unwrap();
        assert_ne!(copy_id, before.0);
        assert_eq!(copy_id.0, identity(copy_parent).unwrap().0);
        assert_eq!(file_size(&initial_copy), 0);
        output.write_all(&bytes).unwrap();
        output.sync_all().unwrap();
        let written = info(&output).unwrap();
        assert_eq!(check_info(&written, false).unwrap(), copy_id);
        assert_eq!(file_size(&written), before.3);
        drop(output);
        for (dir, expected) in copy_dirs.iter().skip(1).zip(&copy_ids) {
            assert_eq!(identity(dir).unwrap(), *expected);
        }

        let mut locked = LockedReader::open(copy_path).expect("copy not uniquely observable");
        let observation = observe_reader(&mut locked).expect("copy observation failed");
        assert_eq!(observation.fingerprint.metadata.executable, copy_id);
        assert_eq!(observation.fingerprint.metadata.length, before.3);
        assert_eq!(observation.fingerprint.machine, PeMachine::Arm64);
        assert_eq!(observation.fingerprint.hash, expected_digest);
        assert_eq!(
            observation.provider.close_status, 0,
            "WinTrust CLOSE failed"
        );
        assert_eq!(locked.fingerprint().unwrap(), observation.fingerprint);
        assert_eq!(read_bounded(&mut source, before.3), bytes);
        assert_eq!(
            original_metadata(&source, &source_dirs, &source_ids, &source_leaf, path),
            before
        );
        assert_eq!(
            LockedReader::open(path).err(),
            Some("reader link count is not exactly one")
        );

        let status = observation.provider.verify_status;
        let result = if status == 0 {
            "provider_accepted_unpinned"
        } else if signature_refusal(status) {
            "provider_signature_rejected"
        } else {
            "provider_uncertain"
        };
        writeln!(
            std::io::stderr().lock(),
            "P11_013_ACTUAL_READER stable_pe=true architecture=ARM64 original_strict_rejected=true original_links={} copy_single_link=true distinct_identity=true sha_equal=true copied_fixture=true length={} fixture_sha256={} verify_status={:#010x} close_status={:#010x} result={} signer_pin=UNKNOWN blocked=true launched=false",
            before.2,
            observation.fingerprint.metadata.length,
            digest,
            status as u32,
            observation.provider.close_status as u32,
            result
        )
        .unwrap();
    }
}
