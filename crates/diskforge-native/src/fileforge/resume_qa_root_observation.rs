//! Private test seam for a one-use observation of a fixed synthetic directory.
//! The caller supplies a fresh fixture anchor. This module has no volume
//! provider, inherited pipe, desktop adapter or authority in product builds.

use super::{identity, open_child, require_listable, Dir, Identity};

const FIXTURE: &str = "fixed-resume-fixture";
const VERSION: u8 = 1;
const FRAME_BYTES: usize = 21;

#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    Consumed,
    MissingFrame,
    WrongFrame,
    AnchorUnavailable,
    AnchorChanged,
    FixtureUnavailable,
    FixtureChanged,
}

struct PendingObservation {
    frame: [u8; FRAME_BYTES],
    anchor: Identity,
    fixture: Identity,
}

struct FreshFixtureRoot(Dir);

#[derive(Default)]
struct ObservationSlot(Option<PendingObservation>);

impl ObservationSlot {
    fn observe(
        &mut self,
        frame: Option<&[u8]>,
        open_fresh_anchor: impl FnOnce() -> Result<Dir, Refusal>,
    ) -> Result<FreshFixtureRoot, Refusal> {
        // Take before validation. Even an absent or invalid frame spends the
        // one fixture attempt. Nothing in a frame can mint a new slot.
        let pending = self.0.take().ok_or(Refusal::Consumed)?;
        let frame = frame.ok_or(Refusal::MissingFrame)?;
        if frame != pending.frame {
            return Err(Refusal::WrongFrame);
        }
        let fresh_anchor = open_fresh_anchor()?;
        if identity(&fresh_anchor).ok() != Some(pending.anchor) {
            return Err(Refusal::AnchorChanged);
        }
        let fixture =
            open_child(&fresh_anchor, FIXTURE).map_err(|_| Refusal::FixtureUnavailable)?;
        if identity(&fixture).ok() != Some(pending.fixture) {
            return Err(Refusal::FixtureChanged);
        }
        require_listable(&fixture).map_err(|_| Refusal::FixtureUnavailable)?;
        Ok(FreshFixtureRoot(fixture))
    }
}

fn frame(pid: u32, nonce: [u8; 16]) -> [u8; FRAME_BYTES] {
    let mut frame = [0; FRAME_BYTES];
    frame[0] = VERSION;
    frame[1..5].copy_from_slice(&pid.to_le_bytes());
    frame[5..].copy_from_slice(&nonce);
    frame
}

// The private recipe must obtain this value from a future, independently
// reviewed controller that attests its dedicated QA root. No ambient path,
// renderer input, environment flag or early-success bypass can create one.
struct TrustedFixtureParent(Dir);

fn acquire_trusted_fixture_parent() -> io::Result<TrustedFixtureParent> {
    Err(io::Error::other(
        "V3_NOT_RUN: no trusted isolated fixture parent provider",
    ))
}

use cap_std::fs::File;
use std::{
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::null,
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            NtCreateFile, FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE,
            FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT,
        },
    },
    Win32::{
        Foundation::{
            CloseHandle, RtlNtStatusToDosError, INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE,
            STATUS_PENDING, STATUS_SUCCESS, UNICODE_STRING, WAIT_OBJECT_0,
        },
        Storage::FileSystem::{
            FileDispositionInfo, GetFileInformationByHandle, SetFileInformationByHandle,
            BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_LIST_DIRECTORY,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_TRAVERSE, SYNCHRONIZE,
        },
        System::{Threading::WaitForSingleObject, IO::IO_STATUS_BLOCK},
    },
};

#[derive(PartialEq, Eq)]
struct FixtureStamp {
    identity: Identity,
    directory: bool,
}

fn fixture_stamp(file: &File) -> io::Result<FixtureStamp> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: live handle and initialized output of the correct type.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    let directory = info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0;
    if id == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (!directory && info.nNumberOfLinks != 1)
    {
        return Err(io::Error::other("unexpected fixture object"));
    }
    Ok(FixtureStamp {
        identity: (u64::from(info.dwVolumeSerialNumber), id),
        directory,
    })
}

/// Exclusive atomic creation, using the existing native edits primitive's
/// FILE_CREATE contract, but retaining DELETE on the original owned handle.
/// The parent is a held Dir, the name a single checked component. No reopening
/// by name can ever establish cleanup ownership. This is not a product API.
fn create_owned(parent: &Dir, name: &str, directory: bool) -> io::Result<OwnedEntry> {
    diskforge_domain::fileforge::ChildName::new(name)
        .map_err(|_| io::Error::other("invalid fixture component"))?;
    let mut units: Vec<u16> = name.encode_utf16().collect();
    let length = u16::try_from(units.len() * 2)
        .map_err(|_| io::Error::other("fixture component too long"))?;
    let unicode = Box::new(UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: units.as_mut_ptr(),
    });
    let attrs = Box::new(OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &*unicode,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    });
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    let mut handle = Box::new(INVALID_HANDLE_VALUE);
    let (access, attributes, kind) = if directory {
        (
            FILE_LIST_DIRECTORY | FILE_TRAVERSE,
            FILE_ATTRIBUTE_DIRECTORY,
            FILE_DIRECTORY_FILE,
        )
    } else {
        (0, FILE_ATTRIBUTE_NORMAL, FILE_NON_DIRECTORY_FILE)
    };
    // SAFETY: live parent, bounded single-component UTF-16, buffers remain live
    // through synchronous completion. FILE_CREATE cannot open a preexisting
    // object. Denying SHARE_DELETE and SHARE_WRITE locks the created object
    // against competing namespace replacement and metadata-write handles.
    let mut status = unsafe {
        NtCreateFile(
            &mut *handle,
            access | FILE_READ_ATTRIBUTES | DELETE | SYNCHRONIZE,
            &*attrs,
            &mut *iosb,
            null(),
            attributes,
            FILE_SHARE_READ,
            FILE_CREATE,
            kind | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT,
            null(),
            0,
        )
    };
    if status == STATUS_PENDING {
        // Defensive only: synchronous creation normally does not pend. On
        // uncertainty do not guess ownership or delete by name. Keep the
        // buffers alive rather than risk a late kernel write into freed memory.
        if *handle == INVALID_HANDLE_VALUE
            || (*handle).is_null()
            || unsafe { WaitForSingleObject(*handle, 10_000) } != WAIT_OBJECT_0
        {
            std::mem::forget(iosb);
            std::mem::forget(attrs);
            std::mem::forget(unicode);
            std::mem::forget(units);
            std::mem::forget(handle);
            return Err(io::Error::other("fixture creation uncertain"));
        }
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS {
        if *handle != INVALID_HANDLE_VALUE && !(*handle).is_null() {
            // SAFETY: unexpected non-null native handle on failure.
            unsafe { CloseHandle(*handle) };
        }
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    if *handle == INVALID_HANDLE_VALUE || (*handle).is_null() {
        return Err(io::Error::other("invalid fixture creation handle"));
    }
    // SAFETY: successful exclusive creation produced the unique owned handle.
    let file = File::from_std(unsafe { std::fs::File::from_raw_handle(*handle) });
    let stamp = fixture_stamp(&file)?;
    if stamp.directory != directory {
        // Uncertain object: preserve it, never try a pathname cleanup.
        return Err(io::Error::other("created fixture type mismatch"));
    }
    Ok(OwnedEntry { file, stamp })
}

struct OwnedEntry {
    file: File,
    stamp: FixtureStamp,
}

impl OwnedEntry {
    fn directory(&self) -> io::Result<Dir> {
        if !self.stamp.directory || fixture_stamp(&self.file)? != self.stamp {
            return Err(io::Error::other("fixture directory identity changed"));
        }
        Ok(Dir::from_std_file(self.file.try_clone()?.into_std()))
    }

    fn remove(self) -> io::Result<()> {
        if fixture_stamp(&self.file)? != self.stamp {
            return Err(io::Error::other(
                "fixture identity changed; preserving entry",
            ));
        }
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: original exclusive creation handle with DELETE; no second
        // path lookup. Windows rejects deletion of a nonempty directory.
        if unsafe {
            SetFileInformationByHandle(
                self.file.as_raw_handle(),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

struct Fixture {
    name: String,
    parent: Dir,
    owned: Vec<OwnedEntry>,
}

impl Fixture {
    fn new() -> Self {
        // Until a controller is implemented this always refuses BEFORE I/O,
        // even on --include-ignored or with crafted environment variables.
        let TrustedFixtureParent(parent) = acquire_trusted_fixture_parent().unwrap();
        let mut random = [0; 16];
        getrandom::getrandom(&mut random).unwrap();
        let name = format!("df106-root-{:032x}", u128::from_le_bytes(random));
        let root = create_owned(&parent, &name, true).unwrap();
        let mut fixture = Self {
            name,
            parent,
            owned: vec![root],
        };
        let root = fixture.owned[0].directory().unwrap();
        for name in ["a", "b", "absent", "file", "mismatch"] {
            let anchor = create_owned(&root, name, true).unwrap();
            let directory = anchor.directory().unwrap();
            fixture.owned.push(anchor);
            match name {
                "absent" => {}
                "file" => fixture
                    .owned
                    .push(create_owned(&directory, FIXTURE, false).unwrap()),
                _ => fixture
                    .owned
                    .push(create_owned(&directory, FIXTURE, true).unwrap()),
            }
            if name == "mismatch" {
                fixture
                    .owned
                    .push(create_owned(&directory, "comparison-original", true).unwrap());
            }
        }
        fixture
    }

    fn fresh_anchor(&self, name: &str) -> Dir {
        assert!(matches!(name, "a" | "b" | "absent" | "file" | "mismatch"));
        open_child(&self.owned[0].directory().unwrap(), name).unwrap()
    }

    fn arm(&self, frame: [u8; FRAME_BYTES]) -> ObservationSlot {
        let anchor = self.fresh_anchor("a");
        let fixture = open_child(&anchor, FIXTURE).unwrap();
        self.arm_with(frame, &anchor, identity(&fixture).unwrap())
    }

    fn arm_with(
        &self,
        frame: [u8; FRAME_BYTES],
        anchor: &Dir,
        fixture: Identity,
    ) -> ObservationSlot {
        ObservationSlot(Some(PendingObservation {
            frame,
            anchor: identity(anchor).unwrap(),
            fixture,
        }))
    }

    fn identity_witness(&self) -> (Dir, String) {
        (self.parent.try_clone().unwrap(), self.name.clone())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        while let Some(entry) = self.owned.pop() {
            if let Err(error) = entry.remove() {
                eprintln!("synthetic root observation fixture cleanup refused: {error}");
            }
        }
    }
}

fn absent_or_invalid_slot(frame: [u8; FRAME_BYTES]) -> ObservationSlot {
    ObservationSlot(Some(PendingObservation {
        frame,
        anchor: (1, 2),
        fixture: (1, 3),
    }))
}

#[test]
#[ignore = "NOT_RUN until a trusted isolated parent provider exists"]
fn exact_frame_returns_fresh_listable_child_once() {
    let fixture = Fixture::new();
    let expected = frame(std::process::id(), [7; 16]);
    let mut slot = fixture.arm(expected);
    let prior = slot.0.as_ref().unwrap().fixture;
    let FreshFixtureRoot(dir) = slot
        .observe(Some(&expected), || Ok(fixture.fresh_anchor("a")))
        .unwrap();
    assert_eq!(identity(&dir).unwrap(), prior);
    assert_eq!(dir.entries().unwrap().count(), 0);
    assert_eq!(
        slot.observe(Some(&expected), || panic!("replay must not open an anchor"))
            .err(),
        Some(Refusal::Consumed)
    );
}

#[test]
fn absent_malformed_foreign_and_oversized_frames_are_consumed() {
    let pid = std::process::id();
    let expected = frame(pid, [7; 16]);
    let wrong_pid = frame(pid ^ 1, [7; 16]);
    let wrong_nonce = frame(pid, [8; 16]);
    let mut wrong_version = expected;
    wrong_version[0] += 1;
    let oversized = [expected.as_slice(), &[0]].concat();
    for (input, reason) in [
        (None, Refusal::MissingFrame),
        (Some(&expected[..20]), Refusal::WrongFrame),
        (Some(oversized.as_slice()), Refusal::WrongFrame),
        (Some(wrong_pid.as_slice()), Refusal::WrongFrame),
        (Some(wrong_nonce.as_slice()), Refusal::WrongFrame),
        (Some(wrong_version.as_slice()), Refusal::WrongFrame),
    ] {
        let mut slot = absent_or_invalid_slot(expected);
        assert_eq!(
            slot.observe(input, || panic!("invalid frame must not open an anchor"))
                .err(),
            Some(reason)
        );
        assert_eq!(
            slot.observe(Some(&expected), || panic!("replay must not open an anchor"))
                .err(),
            Some(Refusal::Consumed)
        );
    }
}

#[test]
#[ignore = "NOT_RUN until a trusted isolated parent provider exists"]
fn different_anchor_is_refused_even_with_the_same_fixed_child_name() {
    let fixture = Fixture::new();
    let expected = frame(std::process::id(), [7; 16]);
    let mut slot = fixture.arm(expected);
    assert_eq!(
        slot.observe(Some(&expected), || Ok(fixture.fresh_anchor("b")))
            .err(),
        Some(Refusal::AnchorChanged)
    );
}

#[test]
#[ignore = "NOT_RUN until a trusted isolated parent provider exists"]
fn missing_wrong_kind_and_mismatched_child_are_refused_on_exact_anchor() {
    let fixture = Fixture::new();
    let expected = frame(std::process::id(), [7; 16]);
    let expected_fixture = fixture.arm(expected).0.unwrap().fixture;
    for (name, reason) in [
        ("absent", Refusal::FixtureUnavailable),
        ("file", Refusal::FixtureUnavailable),
        ("mismatch", Refusal::FixtureChanged),
    ] {
        let anchor = fixture.fresh_anchor(name);
        let comparison = if name == "mismatch" {
            identity(&open_child(&anchor, "comparison-original").unwrap()).unwrap()
        } else {
            expected_fixture
        };
        let mut slot = fixture.arm_with(expected, &anchor, comparison);
        assert_eq!(
            slot.observe(Some(&expected), || Ok(fixture.fresh_anchor(name)))
                .err(),
            Some(reason)
        );
    }
    // No rename/replacement race: the mismatch is a distinct, preserved
    // comparison object, not evidence that a live replacement was blocked.
}

#[test]
fn absent_anchor_does_not_rearm_the_original_observation() {
    let expected = frame(std::process::id(), [7; 16]);
    let mut slot = absent_or_invalid_slot(expected);
    assert_eq!(
        slot.observe(Some(&expected), || Err(Refusal::AnchorUnavailable))
            .err(),
        Some(Refusal::AnchorUnavailable)
    );
    assert_eq!(
        slot.observe(Some(&expected), || panic!("failed opening spent the slot"))
            .err(),
        Some(Refusal::Consumed)
    );
}

#[test]
#[ignore = "NOT_RUN until a trusted isolated parent provider exists"]
fn cleanup_owns_only_its_fixture_after_success_refusal_and_unwind() {
    let witness = Fixture::new();
    let (parent, name) = witness.identity_witness();
    let expected = frame(std::process::id(), [7; 16]);
    let complete = Fixture::new();
    let (completed_parent, completed_name) = complete.identity_witness();
    let result = complete
        .arm(expected)
        .observe(Some(&expected), || Ok(complete.fresh_anchor("a")));
    assert!(result.is_ok());
    drop(result);
    drop(complete);
    assert_eq!(
        completed_parent
            .symlink_metadata(&completed_name)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    assert!(parent.symlink_metadata(&name).unwrap().is_dir());
    let refused = Fixture::new();
    let (refused_parent, refused_name) = refused.identity_witness();
    assert_eq!(
        refused
            .arm(expected)
            .observe(None, || panic!("no open"))
            .err(),
        Some(Refusal::MissingFrame)
    );
    drop(refused);
    assert_eq!(
        refused_parent
            .symlink_metadata(&refused_name)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    assert!(parent.symlink_metadata(&name).unwrap().is_dir());
    let unwind = Fixture::new();
    let (unwind_parent, unwind_name) = unwind.identity_witness();
    assert!(std::panic::catch_unwind(move || {
        let _held = unwind;
        panic!("synthetic setup failure");
    })
    .is_err());
    assert_eq!(
        unwind_parent
            .symlink_metadata(&unwind_name)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    assert!(parent.symlink_metadata(&name).unwrap().is_dir());
    drop(witness);
    assert_eq!(
        parent.symlink_metadata(&name).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
#[ignore = "NOT_RUN until a trusted isolated parent provider exists"]
fn cleanup_refuses_stamp_mismatch_on_original_handle() {
    let fixture = Fixture::new();
    let root = &fixture.owned[0];
    let wrong = OwnedEntry {
        file: root.file.try_clone().unwrap(),
        stamp: FixtureStamp {
            identity: (root.stamp.identity.0, root.stamp.identity.1 ^ 1),
            directory: true,
        },
    };
    assert!(wrong.remove().is_err());
    let (parent, name) = fixture.identity_witness();
    assert!(parent.symlink_metadata(&name).unwrap().is_dir());
    drop(fixture);
    assert_eq!(
        parent.symlink_metadata(&name).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn no_provider_cannot_authorize_fixture_io() {
    assert!(acquire_trusted_fixture_parent().is_err());
}

#[path = "resume_qa_provider_contract.rs"]
mod provider_contract;
