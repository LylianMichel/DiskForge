//! Opt-in Windows diagnostic only. This does not call or change FileForge,
//! and does not authorize or enable a production move.
#![cfg(windows)]

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    mem::{offset_of, size_of},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::{
    Wdk::Storage::FileSystem::{
        FileRenameInformation, NtSetInformationFile, FILE_RENAME_INFORMATION,
    },
    Win32::{
        Foundation::{
            RtlNtStatusToDosError, HANDLE, STATUS_PENDING, STATUS_SUCCESS, WAIT_OBJECT_0,
        },
        Storage::FileSystem::{
            GetDriveTypeW, GetFileInformationByHandle, GetVolumeInformationByHandleW,
            BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
            FILE_SHARE_WRITE, FILE_TRAVERSE, FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, SYNCHRONIZE,
        },
        System::{
            Threading::{WaitForSingleObject, INFINITE},
            WindowsProgramming::DRIVE_FIXED,
            IO::IO_STATUS_BLOCK,
        },
    },
};

const ALL_SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
const DIRECTORY_ACCESS: u32 =
    FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;
const SOURCE_BYTES: &[u8] = b"synthetic move probe";
const OCCUPIED_BYTES: &[u8] = b"collision witness";
const WITNESS_BYTES: &[u8] = b"untouched sibling witness";

struct Fixture {
    root: PathBuf,
    root_handle: File,
    root_id: (u32, u64),
}
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let drive = match temp.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
                _ => panic!("Fixture requires a local fixed drive"),
            },
            _ => panic!("Fixture requires a local fixed drive"),
        };
        let drive_root = [u16::from(drive), b':' as u16, b'\\' as u16, 0];
        // SAFETY: bounded NUL-terminated drive root, no arbitrary path.
        assert_eq!(unsafe { GetDriveTypeW(drive_root.as_ptr()) }, DRIVE_FIXED);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock before UNIX epoch")
            .as_nanos();
        let root = temp.join(format!(
            "df418-probe-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // Never reuse a directory if creation fails.
        fs::create_dir(&root).expect("exclusive synthetic fixture directory");
        let root_handle = directory(&root, DIRECTORY_ACCESS, FILE_SHARE_READ).unwrap();
        let information = info(&root_handle).unwrap();
        assert_ne!(information.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY, 0);
        assert_eq!(
            information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
            0
        );
        require_ntfs(&root_handle);
        Self {
            root,
            root_handle,
            root_id: identity(&information),
        }
    }

    fn verify_root(&self) {
        // Recheck the retained handle and a fresh no-follow open at the
        // original name. No deletion, recursive cleanup, or path fallback:
        // a few synthetic bytes remain on the disposable hosted runner.
        let named = directory(&self.root, FILE_READ_ATTRIBUTES, ALL_SHARE).unwrap();
        for handle in [&self.root_handle, &named] {
            let attributes = info(handle).unwrap();
            assert_eq!(identity(&attributes), self.root_id);
            assert_ne!(attributes.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY, 0);
            assert_eq!(
                attributes.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
                0
            );
        }
    }
}

fn new_file(path: &Path, bytes: &[u8]) {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

fn directory(path: &Path, access: u32, sharing: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(sharing)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn info(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: valid borrowed handle, writable SDK output structure.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut information) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(information)
}

fn identity(info: &BY_HANDLE_FILE_INFORMATION) -> (u32, u64) {
    let id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    assert_ne!(id, 0);
    (info.dwVolumeSerialNumber, id)
}

fn require_ntfs(file: &File) {
    let mut name = [0u16; 64];
    // SAFETY: valid borrowed handle, bounded writable name buffer,
    // unused information outputs may be null.
    assert_ne!(
        unsafe {
            GetVolumeInformationByHandleW(
                file.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                name.as_mut_ptr(),
                name.len() as u32,
            )
        },
        0
    );
    let n = name.iter().position(|v| *v == 0).unwrap();
    assert_eq!(String::from_utf16_lossy(&name[..n]), "NTFS");
}

fn open_source(path: &Path) -> File {
    OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .unwrap()
}

/// Separate test primitive with only constant names supplied by the two
/// scenarios below. No production function, renderer input, or fallback.
fn rename_probe(source: &File, target: &File, name: &'static str) -> io::Result<()> {
    assert!(matches!(name, "moved.bin" | "occupied.bin"));
    #[repr(C)]
    struct RenameBuffer {
        replace: u32,
        root: HANDLE,
        length: u32,
        name: [u16; 32],
    }
    assert_eq!(
        offset_of!(RenameBuffer, root),
        offset_of!(FILE_RENAME_INFORMATION, RootDirectory)
    );
    assert_eq!(
        offset_of!(RenameBuffer, length),
        offset_of!(FILE_RENAME_INFORMATION, FileNameLength)
    );
    assert_eq!(
        offset_of!(RenameBuffer, name),
        offset_of!(FILE_RENAME_INFORMATION, FileName)
    );
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut buffer = Box::new(RenameBuffer {
        replace: 0,
        root: target.as_raw_handle(),
        length: (units.len() * 2) as u32,
        name: [0; 32],
    });
    buffer.name[..units.len()].copy_from_slice(&units);
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    // SAFETY: synchronous handle, validated SDK offsets, constant component,
    // bounded live buffer, no replacement, exact synthetic target handle.
    let mut status = unsafe {
        NtSetInformationFile(
            source.as_raw_handle(),
            &mut *iosb,
            (&*buffer as *const RenameBuffer).cast(),
            size_of::<RenameBuffer>() as u32,
            FileRenameInformation,
        )
    };
    if status == STATUS_PENDING {
        // Keep buffers alive until completion even if a driver returns
        // pending for a synchronous handle, as in the production primitive.
        if unsafe { WaitForSingleObject(source.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
            std::mem::forget(iosb);
            std::mem::forget(buffer);
            // Do not continue/clean up while the kernel outcome is unknown.
            std::process::abort();
        }
        // SAFETY: completed request owns and initialized its status block.
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS {
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    Ok(())
}

fn access_probe(path: &Path, access: u32) -> String {
    // Diagnostic opens only; no metadata or reparse state is changed.
    // These are NOT claims about authorization or race-proof locking.
    match directory(path, access | SYNCHRONIZE, ALL_SHARE) {
        Ok(_handle) => "opened".into(),
        Err(error) => format!("refused Win32 {:?}", error.raw_os_error()),
    }
}

fn probe_case(sharing: u32, label: &'static str) {
    let f = Fixture::new();
    let origin = f.root.join("origin");
    let target = f.root.join("target");
    let sibling = f.root.join("unrelated");
    let empty = f.root.join("empty-access-probe");
    fs::create_dir(&origin).unwrap();
    fs::create_dir(&target).unwrap();
    fs::create_dir(&sibling).unwrap();
    fs::create_dir(&empty).unwrap();
    let from = origin.join("source.bin");
    let moved = target.join("moved.bin");
    let occupied = target.join("occupied.bin");
    let witness = sibling.join("witness.bin");
    new_file(&from, SOURCE_BYTES);
    new_file(&witness, WITNESS_BYTES);
    new_file(&occupied, OCCUPIED_BYTES);

    // Separate empty directory while observing opens. FSCTL_SET_REPARSE_POINT is NOT
    // called, and an allowed attribute handle means neither proven ability
    // nor proven inability to transform a directory.
    let empty_handle = directory(&empty, DIRECTORY_ACCESS, sharing).unwrap();
    println!(
        "{label}: competing metadata={}, data={}, delete={}",
        access_probe(&empty, FILE_WRITE_ATTRIBUTES),
        access_probe(&empty, FILE_WRITE_DATA),
        access_probe(&empty, DELETE),
    );
    drop(empty_handle);
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);

    let target_handle = directory(&target, DIRECTORY_ACCESS, sharing).unwrap();
    let target_information = info(&target_handle).unwrap();
    let target_id = identity(&target_information);
    assert_eq!(
        target_information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
        0
    );
    assert_ne!(
        target_information.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY,
        0
    );
    let source_handle = open_source(&from);
    let source_information = info(&source_handle).unwrap();
    let source_id = identity(&source_information);
    assert_eq!(source_id.0, target_id.0);
    assert_eq!(source_information.nNumberOfLinks, 1);
    assert_eq!(
        source_information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
        0
    );

    // The occupied target is never replaced, whichever refusal is observed.
    let collision = rename_probe(&source_handle, &target_handle, "occupied.bin");
    assert!(collision.is_err(), "collision must be refused");
    assert_eq!(identity(&info(&source_handle).unwrap()), source_id);
    assert_eq!(identity(&info(&target_handle).unwrap()), target_id);
    assert_eq!(fs::read(&occupied).unwrap(), OCCUPIED_BYTES);

    // One diagnostic call on the fresh name, no fallback or retry. This
    // does NOT replace the required positive product test in PR #418.
    let publication = rename_probe(&source_handle, &target_handle, "moved.bin");
    println!(
        "{label}: collision={:?}; publication={:?}",
        collision.err().and_then(|e| e.raw_os_error()),
        publication.as_ref().err().and_then(io::Error::raw_os_error)
    );
    assert_eq!(identity(&info(&source_handle).unwrap()), source_id);
    assert_eq!(identity(&info(&target_handle).unwrap()), target_id);
    drop(source_handle);
    drop(target_handle);
    let expected = if publication.is_ok() {
        assert!(!from.exists());
        &moved
    } else {
        assert!(!moved.exists());
        &from
    };
    assert_eq!(fs::read(expected).unwrap(), SOURCE_BYTES);
    let checked = File::open(expected).unwrap();
    assert_eq!(identity(&info(&checked).unwrap()), source_id);
    drop(checked);
    assert_eq!(fs::read(&occupied).unwrap(), OCCUPIED_BYTES);
    assert_eq!(fs::read(&witness).unwrap(), WITNESS_BYTES);
    f.verify_root();
    println!("{label}: exclusive verified fixture retained; no cleanup attempted");
}

#[test]
#[ignore = "Windows NTFS synthetic diagnostic; explicit opt-in, not a feature or security proof"]
fn observe_cross_parent_target_share_compatibility() {
    probe_case(FILE_SHARE_READ, "strict existing share");
    // Deliberately separate synthetic control, NEVER a production policy.
    probe_case(FILE_SHARE_READ | FILE_SHARE_WRITE, "experimental control");
}

// The nonempty-target hypothesis is tested only on this hosted branch.
// No production sharing policy, command, or path authority is changed.
const PINNED_BRANCH: &str = "test/P07-039-pinned-target-ntfs";
const PIN_BYTES: &[u8] = b"synthetic immutable directory witness";
const OUTSIDE_BYTES: &[u8] = b"synthetic outside selected root witness";

fn require_hosted_pinned_fixture() {
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_OS", "Windows"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("GITHUB_HEAD_REF", PINNED_BRANCH),
        ("GITHUB_EVENT_NAME", "pull_request"),
    ] {
        assert_eq!(std::env::var(name).as_deref(), Ok(value));
    }
}

fn open_pinned_witness(path: &Path) -> File {
    use windows_sys::Win32::Storage::FileSystem::FILE_READ_DATA;

    let handle = OpenOptions::new()
        .access_mode(FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .unwrap();
    let metadata = info(&handle).unwrap();
    assert_eq!(
        metadata.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT),
        0
    );
    assert_eq!(metadata.nNumberOfLinks, 1);
    handle
}

fn assert_named_ordinary_directory(path: &Path, retained: &File, expected: (u32, u64)) {
    let named = directory(path, FILE_READ_ATTRIBUTES, ALL_SHARE).unwrap();
    for handle in [retained, &named] {
        let metadata = info(handle).unwrap();
        assert_eq!(identity(&metadata), expected);
        assert_ne!(metadata.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY, 0);
        assert_eq!(
            metadata.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
            0
        );
    }
}

fn assert_pinned_witness(path: &Path, retained: &File, expected: (u32, u64)) {
    let named = open_pinned_witness(path);
    for handle in [retained, &named] {
        let metadata = info(handle).unwrap();
        assert_eq!(identity(&metadata), expected);
        assert_eq!(metadata.nNumberOfLinks, 1);
        assert_eq!(
            metadata.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT),
            0
        );
    }
    assert_eq!(fs::read(path).unwrap(), PIN_BYTES);
}

fn junction_buffer(f: &Fixture, outside: &Path) -> Vec<u8> {
    // The only allowed substitute target is a known sibling of the selected
    // root, created by this fixture. It is not outside the disposable fixture.
    assert_eq!(outside, f.root.join("outside").as_path());
    f.verify_root();
    let text = outside.to_str().expect("synthetic paths are Unicode");
    let dos = text.strip_prefix(r"\\?\").unwrap_or(text);
    let bytes = dos.as_bytes();
    assert!(bytes.len() > 3 && bytes[0].is_ascii_alphabetic());
    assert_eq!(&bytes[1..3], b":\\");
    assert!(!dos.contains('\0'));
    let substitute: Vec<u16> = format!(r"\??\{dos}").encode_utf16().collect();
    let print: Vec<u16> = dos.encode_utf16().collect();
    let substitute_len = u16::try_from(substitute.len() * 2).unwrap();
    let print_len = u16::try_from(print.len() * 2).unwrap();
    let print_offset = substitute_len.checked_add(2).unwrap();
    let data_len =
        u16::try_from(8 + usize::from(print_offset) + usize::from(print_len) + 2).unwrap();
    assert!(usize::from(data_len) + 8 <= 16_384);
    let mut buffer = Vec::new();
    buffer.extend_from_slice(&0xa0000003u32.to_le_bytes()); // IO_REPARSE_TAG_MOUNT_POINT
    buffer.extend_from_slice(&data_len.to_le_bytes());
    buffer.extend_from_slice(&0u16.to_le_bytes());
    buffer.extend_from_slice(&0u16.to_le_bytes()); // substitute offset
    buffer.extend_from_slice(&substitute_len.to_le_bytes());
    buffer.extend_from_slice(&print_offset.to_le_bytes());
    buffer.extend_from_slice(&print_len.to_le_bytes());
    for units in [&substitute, &print] {
        for unit in units {
            buffer.extend_from_slice(&unit.to_le_bytes());
        }
        buffer.extend_from_slice(&0u16.to_le_bytes());
    }
    assert_eq!(buffer.len(), usize::from(data_len) + 8);
    buffer
}

fn set_fixture_junction(handle: &File, buffer: &[u8]) -> io::Result<()> {
    use windows_sys::Win32::System::{Ioctl::FSCTL_SET_REPARSE_POINT, IO::DeviceIoControl};

    let mut returned = 0u32;
    // SAFETY: the retained directory handle and bounded buffer belong to the
    // exclusively generated synthetic fixture. This is a synchronous request.
    if unsafe {
        DeviceIoControl(
            handle.as_raw_handle(),
            FSCTL_SET_REPARSE_POINT,
            buffer.as_ptr().cast(),
            u32::try_from(buffer.len()).unwrap(),
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[test]
#[ignore = "Hosted Windows only; synthetic pin experiment, not a feature or security proof"]
fn observe_pinned_nonempty_target_and_atomic_move() {
    use std::{os::windows::ffi::OsStrExt, sync::Barrier};
    use windows_sys::Win32::Storage::FileSystem::{
        SetFileAttributesW, FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL,
        WRITE_DAC,
    };

    require_hosted_pinned_fixture();
    let f = Fixture::new();
    let selected = f.root.join("selected");
    let origin = selected.join("origin");
    let target = selected.join("target");
    let outside = f.root.join("outside");
    let empty_control = f.root.join("empty-control");
    fs::create_dir(&selected).unwrap();
    for path in [&origin, &target, &outside, &empty_control] {
        fs::create_dir(path).unwrap();
    }
    let from = origin.join("source.bin");
    let moved = target.join("moved.bin");
    let occupied = target.join("occupied.bin");
    let witness = target.join("directory-witness.bin");
    let external = outside.join("outside-witness.bin");
    new_file(&from, SOURCE_BYTES);
    new_file(&occupied, OCCUPIED_BYTES);
    new_file(&witness, PIN_BYTES);
    new_file(&external, OUTSIDE_BYTES);

    let selected_handle = directory(&selected, DIRECTORY_ACCESS, FILE_SHARE_READ).unwrap();
    let origin_handle = directory(&origin, DIRECTORY_ACCESS, FILE_SHARE_READ).unwrap();
    // Only the synthetic target permits compatible WRITE opens. This does
    // NOT authorize applying the change to FileForge or user directories.
    let target_handle = directory(
        &target,
        DIRECTORY_ACCESS,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
    )
    .unwrap();
    let selected_id = identity(&info(&selected_handle).unwrap());
    let origin_id = identity(&info(&origin_handle).unwrap());
    let target_id = identity(&info(&target_handle).unwrap());
    assert_eq!(selected_id.0, f.root_id.0);
    assert_eq!(origin_id.0, selected_id.0);
    assert_eq!(target_id.0, selected_id.0);
    let pin = open_pinned_witness(&witness);
    let pin_id = identity(&info(&pin).unwrap());
    assert_eq!(pin_id.0, target_id.0);
    let source = open_source(&from);
    let source_id = identity(&info(&source).unwrap());
    assert_eq!(source_id.0, origin_id.0);
    assert_eq!(info(&source).unwrap().nNumberOfLinks, 1);

    // Empty control proves the FSCTL actually has authority and valid data.
    // It points at a sibling only; it is retained untouched on the disposable
    // runner. Never recurse into it, and never perform destructive cleanup.
    let junction = junction_buffer(&f, &outside);
    let mutation_access = FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES | SYNCHRONIZE;
    let control = directory(
        &empty_control,
        mutation_access,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
    )
    .unwrap();
    assert_eq!(fs::read_dir(&empty_control).unwrap().count(), 0);
    set_fixture_junction(&control, &junction).expect("empty control must accept junction");
    assert_ne!(
        info(&control).unwrap().dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT,
        0
    );
    drop(control);

    let mutator = directory(&target, mutation_access, ALL_SHARE).unwrap();
    assert_eq!(identity(&info(&mutator).unwrap()), target_id);
    let refusal = set_fixture_junction(&mutator, &junction).unwrap_err();
    assert_eq!(refusal.raw_os_error(), Some(145)); // ERROR_DIR_NOT_EMPTY
    assert_pinned_witness(&witness, &pin, pin_id);
    // Real rename/delete attempts on the synthetic witness only.
    let witness_other = target.join("directory-witness-other.bin");
    let rename_refusal = fs::rename(&witness, &witness_other).unwrap_err();
    let delete_refusal = fs::remove_file(&witness).unwrap_err();
    assert_eq!(rename_refusal.raw_os_error(), Some(32));
    assert_eq!(delete_refusal.raw_os_error(), Some(32));
    assert!(!witness_other.exists());
    assert_pinned_witness(&witness, &pin, pin_id);
    let target_other = selected.join("target-other");
    assert!(fs::rename(&target, &target_other).is_err());
    assert!(!target_other.exists());
    assert_named_ordinary_directory(&target, &target_handle, target_id);

    // A pin does NOT seal attributes or ACLs. Exercise a real attribute
    // mutation on this synthetic target, then restore it before the rename.
    // WRITE_DAC is only observed by opening a handle; no ACL is changed.
    let writable_acl = access_probe(&target, WRITE_DAC);
    let wide: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    let original_attrs = info(&target_handle).unwrap().dwFileAttributes;
    assert_eq!(
        original_attrs
            & !(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NORMAL),
        0
    );
    let old_mutable = original_attrs & FILE_ATTRIBUTE_ARCHIVE;
    let restore_attrs = if old_mutable == 0 {
        FILE_ATTRIBUTE_NORMAL
    } else {
        old_mutable
    };
    // SAFETY: the generated exact synthetic directory path is NUL-terminated.
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), old_mutable | FILE_ATTRIBUTE_HIDDEN) },
        0
    );
    assert_ne!(
        info(&target_handle).unwrap().dwFileAttributes & FILE_ATTRIBUTE_HIDDEN,
        0
    );
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), restore_attrs) },
        0
    );
    assert_eq!(
        info(&target_handle).unwrap().dwFileAttributes,
        original_attrs
    );
    println!("PINNED_TARGET_METADATA_MUTABLE; WRITE_DAC observation: {writable_acl}");

    // Collision refusal must not replace a single byte or change source ID.
    assert!(rename_probe(&source, &target_handle, "occupied.bin").is_err());
    assert_eq!(identity(&info(&source).unwrap()), source_id);
    assert_eq!(fs::read(&occupied).unwrap(), OCCUPIED_BYTES);
    assert_named_ordinary_directory(&selected, &selected_handle, selected_id);
    assert_named_ordinary_directory(&origin, &origin_handle, origin_id);
    assert_named_ordinary_directory(&target, &target_handle, target_id);
    assert_pinned_witness(&witness, &pin, pin_id);

    // Both threads start from the same barrier; the mutator makes 64 real
    // FSCTL attempts and all must fail specifically because the directory is
    // nonempty. This is a bounded concurrent experiment, not a proof of
    // exact scheduling of any particular kernel instruction.
    let barrier = Barrier::new(2);
    std::thread::scope(|scope| {
        let competing = scope.spawn(|| {
            barrier.wait();
            for _ in 0..64 {
                let error = set_fixture_junction(&mutator, &junction).unwrap_err();
                assert_eq!(error.raw_os_error(), Some(145));
            }
        });
        barrier.wait();
        let publication = rename_probe(&source, &target_handle, "moved.bin");
        competing.join().unwrap();
        publication.expect("synthetic pinned target must support atomic rename");
    });

    assert_eq!(identity(&info(&source).unwrap()), source_id);
    drop(source);
    assert!(!from.exists());
    assert_eq!(fs::read(&moved).unwrap(), SOURCE_BYTES);
    let checked = File::open(&moved).unwrap();
    assert_eq!(identity(&info(&checked).unwrap()), source_id);
    assert_eq!(info(&checked).unwrap().nNumberOfLinks, 1);
    assert_eq!(fs::read(&occupied).unwrap(), OCCUPIED_BYTES);
    assert_eq!(fs::read(&external).unwrap(), OUTSIDE_BYTES);
    assert!(!outside.join("moved.bin").exists());
    f.verify_root();
    assert_named_ordinary_directory(&selected, &selected_handle, selected_id);
    assert_named_ordinary_directory(&origin, &origin_handle, origin_id);
    assert_named_ordinary_directory(&target, &target_handle, target_id);
    assert_pinned_witness(&witness, &pin, pin_id);
    println!("PINNED_TARGET_FIXTURE_VERIFIED; no cleanup, runtime remains disabled");
}
