//! Private non-volume Windows launch witness. Two read-only anonymous pipe
//! endpoints stand in for the two handle slots. No catalogue, volume, GUI,
//! or trusted directory provider is opened or activated.
use super::{CanonicalGuid, ExpectedFacts, HostedControllerAdmission, PendingFrame, FRAME_BYTES};
use cap_std::fs::Dir;
use std::{
    fs::File,
    io::{self, Read, Write},
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::{null, null_mut},
    sync::mpsc,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{
        DuplicateHandle, GetHandleInformation, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT,
        WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    Storage::FileSystem::{
        GetFileType, FILE_ADD_SUBDIRECTORY, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES,
        FILE_TRAVERSE, FILE_TYPE_DISK, FILE_TYPE_PIPE, SYNCHRONIZE,
    },
    System::{
        Pipes::CreatePipe,
        Threading::{
            CreateProcessW, DeleteProcThreadAttributeList, GetCurrentProcess, GetExitCodeProcess,
            InitializeProcThreadAttributeList, TerminateProcess, UpdateProcThreadAttribute,
            WaitForSingleObject, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT,
            EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST, STARTUPINFOEXW,
        },
    },
};

const CHILD: &str =
    "fileforge::resume::qa_root_observation::provider_contract::launch::two_pipe_child";
const TIMEOUT: u32 = 10_000;

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct Attributes(Vec<usize>);

impl Attributes {
    fn new() -> io::Result<Self> {
        let mut bytes = 0;
        // SAFETY: documented size query with no allocated attribute list.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut bytes) };
        if bytes == 0 || bytes > 65536 {
            return Err(io::Error::other("unexpected attribute list size"));
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        // SAFETY: aligned storage with at least the requested size.
        check(unsafe {
            InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), 1, 0, &mut bytes)
        })?;
        Ok(Self(storage))
    }

    fn pointer(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: successful initialization and live backing storage.
        unsafe { DeleteProcThreadAttributeList(self.pointer()) };
    }
}

struct Child {
    handle: OwnedHandle,
    pid: u32,
}

impl Child {
    fn wait(&self) -> io::Result<u32> {
        let handle = self.handle.as_raw_handle();
        // SAFETY: live process handle obtained from CreateProcessW.
        match unsafe { WaitForSingleObject(handle, TIMEOUT) } {
            WAIT_OBJECT_0 => {
                let mut exit = 0;
                // SAFETY: terminal process handle and valid output pointer.
                check(unsafe { GetExitCodeProcess(handle, &mut exit) })?;
                Ok(exit)
            }
            WAIT_TIMEOUT => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "QA child timed out",
            )),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Child {
    fn stop_if_running(&self) -> io::Result<()> {
        let handle = self.handle.as_raw_handle();
        // SAFETY: this is only the directly owned exact QA child process.
        match unsafe { WaitForSingleObject(handle, 0) } {
            WAIT_OBJECT_0 => return Ok(()),
            WAIT_TIMEOUT => {}
            _ => return Err(io::Error::last_os_error()),
        }
        // The child may race to exit after the zero-time observation.
        // Confirm terminal state even if TerminateProcess reports failure.
        if unsafe { TerminateProcess(handle, 1) } == 0
            && unsafe { WaitForSingleObject(handle, 0) } != WAIT_OBJECT_0
        {
            return Err(io::Error::last_os_error());
        }
        match unsafe { WaitForSingleObject(handle, TIMEOUT) } {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "owned QA child exit not confirmed",
            )),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if let Err(error) = self.stop_if_running() {
            eprintln!("owned QA child cleanup refused/unconfirmed: {error}");
        }
    }
}

fn inheritable(handle: HANDLE) -> io::Result<bool> {
    let mut flags = 0;
    // SAFETY: live test-owned handle and initialized output.
    check(unsafe { GetHandleInformation(handle, &mut flags) })?;
    Ok(flags & HANDLE_FLAG_INHERIT != 0)
}

fn pipe() -> io::Result<(OwnedHandle, File)> {
    let mut read = null_mut();
    let mut write = null_mut();
    // SAFETY: valid output pointers; default non-inheritable endpoints.
    check(unsafe { CreatePipe(&mut read, &mut write, null(), 4096) })?;
    // SAFETY: successful CreatePipe returned two independently owned handles.
    let pair = unsafe {
        (
            OwnedHandle::from_raw_handle(read),
            File::from_raw_handle(write),
        )
    };
    // SAFETY: mark only this new reader inheritable.
    check(unsafe { SetHandleInformation(read, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) })?;
    if !inheritable(read)? || inheritable(write)? {
        return Err(io::Error::other("unexpected pipe endpoint inheritance"));
    }
    Ok(pair)
}

#[derive(Clone, Copy)]
enum WitnessSelection {
    Both,
    OmitSecond,
    OmitFirst,
}

fn spawn_witness(
    first: &OwnedHandle,
    second: &OwnedHandle,
    sentinel: &OwnedHandle,
    nonce: u128,
    selection: WitnessSelection,
) -> io::Result<Child> {
    let path = std::env::current_exe()?;
    let executable: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let named = path
        .to_str()
        .ok_or_else(|| io::Error::other("unsupported test path"))?;
    let mut command: Vec<_> = format!(r#""{named}" --ignored --exact {CHILD}"#)
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut environment = Vec::new();
    for assignment in [
        format!("DF106_WITNESS_FIRST={}", first.as_raw_handle() as usize),
        format!("DF106_WITNESS_NONCE={nonce:032x}"),
        format!("DF106_WITNESS_SECOND={}", second.as_raw_handle() as usize),
        format!(
            "DF106_WITNESS_SENTINEL={}",
            sentinel.as_raw_handle() as usize
        ),
    ] {
        environment.extend(assignment.encode_utf16().chain(Some(0)));
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        environment.extend("SystemRoot=".encode_utf16());
        environment.extend(root.encode_wide().chain(Some(0)));
    }
    environment.push(0);

    // Only the two explicitly allowed readers (or one in either negative
    // witness) may be inherited. The third inheritable pipe is excluded
    // from all lists. No writer is ever in an allowlist.
    let handles = [first.as_raw_handle(), second.as_raw_handle()];
    if handles[0] == handles[1]
        || handles.contains(&sentinel.as_raw_handle())
        || !inheritable(handles[0])?
        || !inheritable(handles[1])?
        || !inheritable(sentinel.as_raw_handle())?
    {
        return Err(io::Error::other("ambiguous witness handles"));
    }
    let allowed = match selection {
        WitnessSelection::Both => &handles[..],
        WitnessSelection::OmitSecond => &handles[..1],
        WitnessSelection::OmitFirst => &handles[1..],
    };
    let mut attributes = Attributes::new()?;
    // SAFETY: initialized attribute list and handle array live through spawn.
    check(unsafe {
        UpdateProcThreadAttribute(
            attributes.pointer(),
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            allowed.as_ptr().cast(),
            size_of_val(allowed),
            null_mut(),
            null(),
        )
    })?;
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.lpAttributeList = attributes.pointer();
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: exact executable, terminated buffers and valid extended
    // startup info. Inheritance is scoped by the handle-list attribute.
    check(unsafe {
        CreateProcessW(
            executable.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT,
            environment.as_ptr().cast(),
            null(),
            &startup.StartupInfo,
            &mut process,
        )
    })?;
    // SAFETY: CreateProcessW succeeded and transferred both handles.
    let handle = unsafe { OwnedHandle::from_raw_handle(process.hProcess) };
    drop(unsafe { OwnedHandle::from_raw_handle(process.hThread) });
    Ok(Child {
        handle,
        pid: process.dwProcessId,
    })
}

fn env_handle(name: &str) -> HANDLE {
    let raw: usize = std::env::var(name)
        .expect("private QA metadata")
        .parse()
        .unwrap();
    assert!(raw != 0 && raw != usize::MAX);
    raw as HANDLE
}

// Future real directory capability: no public constructor, never derived from
// an ambient path or a raw handle number in a child environment. The
// independently attested HostedControllerAdmission is presently uninhabited.
// A duplicated directory handle grants listing/traversal/metadata and
// FILE_ADD_SUBDIRECTORY, which permits creating child directories in the
// attested parent at kernel level. Restriction to one fixed component is
// the future relative exclusive V3 helper's contract, not an access-mask
// property. It grants no DELETE, WRITE_DAC, WRITE_OWNER or file-content write.
#[allow(dead_code)]
struct AttestedDirectoryHandle(OwnedHandle);

#[allow(dead_code)]
fn duplicate_attested_directory(
    _admission: &HostedControllerAdmission,
    parent: &Dir,
    expected: &ExpectedFacts,
) -> io::Result<AttestedDirectoryHandle> {
    super::native::validate_parent_handle(parent, expected)
        .map_err(|_| io::Error::other("hosted parent identity refused"))?;
    super::super::require_listable(parent)
        .map_err(|_| io::Error::other("hosted parent not listable"))?;
    let mut duplicated = null_mut();
    // SAFETY: live parent handle; current-process pseudo handle; valid output
    // pointer. Explicit desired access with options=0 (not SAME_ACCESS).
    let process = unsafe { GetCurrentProcess() };
    check(unsafe {
        DuplicateHandle(
            process,
            parent.as_raw_handle(),
            process,
            &mut duplicated,
            FILE_LIST_DIRECTORY
                | FILE_READ_ATTRIBUTES
                | FILE_TRAVERSE
                | FILE_ADD_SUBDIRECTORY
                | SYNCHRONIZE,
            1,
            0,
        )
    })?;
    if duplicated.is_null() || duplicated as usize == usize::MAX {
        return Err(io::Error::other("invalid duplicated directory handle"));
    }
    // SAFETY: successful duplicate transfers independent handle ownership.
    let handle = unsafe { OwnedHandle::from_raw_handle(duplicated) };
    // SAFETY: live owned handle.
    if unsafe { GetFileType(handle.as_raw_handle()) } != FILE_TYPE_DISK
        || !inheritable(handle.as_raw_handle())?
    {
        return Err(io::Error::other("wrong directory handle type or flags"));
    }
    super::native::validate_parent_handle(parent, expected)
        .map_err(|_| io::Error::other("hosted parent changed after duplication"))?;
    Ok(AttestedDirectoryHandle(handle))
}

fn synthetic_facts(pid: u32, nonce: [u8; 16]) -> ExpectedFacts {
    // These are synthetic correlation fields only, never actual volume proof.
    ExpectedFacts {
        pid,
        nonce,
        guid: CanonicalGuid::new(*b"01234567-89ab-cdef-0123-456789abcdef").unwrap(),
        root_identity: (87, 100),
        parent_identity: (87, 101),
    }
}

fn witness_marker(nonce: [u8; 16]) -> [u8; 17] {
    let mut marker = [0; 17];
    marker[0] = 0xA2;
    marker[1..].copy_from_slice(&nonce);
    marker
}

#[test]
#[ignore = "exact synthetic two-pipe witness child only; never filesystem QA"]
fn two_pipe_child() {
    // Numeric handles are witness locators only, never a trusted directory
    // capability. This child refuses non-pipes before taking ownership.
    let first = env_handle("DF106_WITNESS_FIRST");
    let second = env_handle("DF106_WITNESS_SECOND");
    let sentinel = env_handle("DF106_WITNESS_SENTINEL");
    assert_ne!(first, second);
    assert_ne!(first, sentinel);
    assert_ne!(second, sentinel);
    // SAFETY: GetFileType accepts invalid numeric handles in this process.
    // The sentinel discriminates its known numeric pipe slot only; it is
    // not an exhaustive enumeration of unrelated child handles.
    if unsafe { GetFileType(sentinel) } == FILE_TYPE_PIPE {
        std::process::exit(77);
    }
    // A missing second reader is evidence only after the first slot passes
    // its pipe-type check. Both absent must be classified as missing first.
    if unsafe { GetFileType(first) } != FILE_TYPE_PIPE {
        std::process::exit(79);
    }
    if unsafe { GetFileType(second) } != FILE_TYPE_PIPE {
        std::process::exit(78);
    }
    // SAFETY: the exact witness child takes each inherited reader just once.
    let mut frame_reader = unsafe { File::from_raw_handle(first) };
    let marker_reader = unsafe { File::from_raw_handle(second) };
    let nonce = u128::from_str_radix(&std::env::var("DF106_WITNESS_NONCE").unwrap(), 16)
        .unwrap()
        .to_le_bytes();
    let expected = synthetic_facts(std::process::id(), nonce);
    let mut pending = PendingFrame::new(expected.clone()).unwrap();
    // Exact 90-byte frame and EOF, bound to actual child PID and fresh nonce.
    assert_eq!(
        pending.consume(Some(&mut frame_reader)).unwrap().0,
        expected
    );
    let mut marker = Vec::new();
    marker_reader.take(18).read_to_end(&mut marker).unwrap();
    assert_eq!(marker, witness_marker(nonce));
}

/// The parent remains free to enforce its child deadline even if a writer
/// unexpectedly stalls. The two payloads are fixed-size and below the 4 KiB
/// requested buffer; both writers are closed after their bounded writes.
/// This is not a general asynchronous/production transport.
fn write_witness(
    mut first: File,
    mut second: File,
    frame: [u8; FRAME_BYTES],
    marker: [u8; 17],
) -> mpsc::Receiver<io::Result<()>> {
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let first_result = first.write_all(&frame);
        drop(first);
        let second_result = second.write_all(&marker);
        drop(second);
        let _ = send.send(first_result.and(second_result));
    });
    receive
}

#[test]
#[ignore = "run this exact private synthetic controller alone: inheritable handles; no volume or filesystem tests"]
fn exact_two_handle_witness_excludes_sentinel_and_requires_both() {
    for selection in [
        WitnessSelection::Both,
        WitnessSelection::OmitSecond,
        WitnessSelection::OmitFirst,
    ] {
        let (first, first_writer) = pipe().unwrap();
        let (second, second_writer) = pipe().unwrap();
        let (sentinel, sentinel_writer) = pipe().unwrap();
        let mut nonce = [0; 16];
        getrandom::getrandom(&mut nonce).unwrap();
        let child = spawn_witness(
            &first,
            &second,
            &sentinel,
            u128::from_le_bytes(nonce),
            selection,
        )
        .unwrap();
        drop(first);
        drop(second);
        drop(sentinel);
        drop(sentinel_writer);
        let expected_missing = match selection {
            WitnessSelection::Both => None,
            WitnessSelection::OmitSecond => Some((78, "second")),
            WitnessSelection::OmitFirst => Some((79, "first")),
        };
        if let Some((code, missing)) = expected_missing {
            // Never send bytes in negative scenarios. The distinct exit
            // codes distinguish which inherited reader was missing.
            drop(first_writer);
            drop(second_writer);
            assert_eq!(
                child.wait().unwrap(),
                code,
                "missing {missing} reader not refused"
            );
            eprintln!("QA witness missing {missing} reader: refused ({code})");
        } else {
            let frame = synthetic_facts(child.pid, nonce).envelope();
            let receiver = write_witness(first_writer, second_writer, frame, witness_marker(nonce));
            // No writer join can block the parent's deadline. On timeout Drop
            // terminates only this exact owned test child. Closing the child's
            // reader endpoints releases any writer waiting on these pipes.
            let outcome = child.wait();
            if outcome.is_err() {
                child
                    .stop_if_running()
                    .expect("owned QA child exit must be confirmed");
            }
            drop(child);
            assert_eq!(outcome.unwrap(), 0, "two-reader witness child failed");
            receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("bounded writer completion")
                .unwrap();
            eprintln!("QA witness exact two readers and excluded sentinel: verified");
        }
    }
}
