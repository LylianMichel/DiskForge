//! Opt-in fixture only. Runner script attests two new bounded virtual disks.
use super::*;
use crate::transfer::{copy_to_partial, journal::execute_with_pause, pause::PauseControl, windows};
use std::io::Write;
use std::os::windows::fs::MetadataExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SOURCE_BYTES: usize = 16 * 1024 * 1024;
const EXPECTED: &str = "transfer::operations::tests::vhd_cloud::vhd83_capacity_and_crash";

fn roots() -> (PathBuf, PathBuf, PathBuf) {
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_OS", "Windows"),
        ("RUNNER_ARCH", "ARM64"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("GITHUB_REPOSITORY", "LylianMichel/DiskForge"),
        ("GITHUB_REF", "refs/heads/test/dfu-008-vhd-cloud-isolated"),
    ] {
        assert_eq!(std::env::var(name).as_deref(), Ok(value));
    }
    let source = PathBuf::from(std::env::var_os("DFU83_SOURCE").unwrap());
    let dest = PathBuf::from(std::env::var_os("DFU83_DEST").unwrap());
    let host = PathBuf::from(std::env::var_os("DFU83_HOST_ROOT").unwrap());
    assert_eq!(source.file_name().unwrap(), "dfu83-fixture");
    assert_eq!(dest.file_name().unwrap(), "dfu83-fixture");
    assert_ne!(source.components().next(), dest.components().next());
    assert_ne!(source.components().next(), host.components().next());
    assert_ne!(dest.components().next(), host.components().next());
    assert!(host.starts_with(PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap())));
    for path in [&source, &dest, &host] {
        let m = fs::symlink_metadata(path).unwrap();
        assert!(m.is_dir() && m.file_attributes() & 0x400 == 0);
    }
    assert!(
        windows::available(&windows::open_destination(&source).unwrap(), &source).unwrap()
            <= 128 * 1024 * 1024
    );
    assert!(
        windows::available(&windows::open_destination(&dest).unwrap(), &dest).unwrap()
            <= 256 * 1024 * 1024
    );
    (source, dest, host)
}

fn host_budget(host: &std::path::Path) {
    let dir = windows::open_destination(host).unwrap();
    assert!(windows::available(&dir, host).unwrap() >= 2 * 1024 * 1024 * 1024);
    let mut total = 0;
    for name in ["DFU83_SOURCE_IMAGE", "DFU83_DEST_IMAGE"] {
        let path = PathBuf::from(std::env::var_os(name).unwrap());
        assert_eq!(path.parent(), Some(host));
        let m = fs::symlink_metadata(path).unwrap();
        assert!(m.is_file() && m.file_attributes() & 0x400 == 0);
        total += m.len();
    }
    assert!(total <= 512 * 1024 * 1024);
}

fn fixture_folders(
    source: &std::path::Path,
    dest: &std::path::Path,
    name: &str,
) -> (PathBuf, PathBuf) {
    let source = source.join(name);
    let dest = dest.join(name);
    fs::create_dir(&source).unwrap();
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("sentinel.bin"), b"keep synthetic").unwrap();
    (source, dest)
}

fn filler(dest: &std::path::Path, host: &std::path::Path) {
    // At most the virtual destination's logical capacity in attempted writes.
    // Backing size and host margin are independently checked each series.
    let path = dest.join("capacity-filler.bin");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let block = vec![0xA7u8; 1024 * 1024];
    let mut attempted = 0usize;
    for size in [block.len(), 4096] {
        loop {
            assert!(Instant::now() < deadline, "VHD83_FILLER_TIMEOUT");
            host_budget(host);
            assert!(attempted + size <= 256 * 1024 * 1024, "VHD83_FILLER_LIMIT");
            attempted += size;
            match file.write_all(&block[..size]).and_then(|_| file.sync_all()) {
                Ok(()) => (),
                Err(error) if error.raw_os_error() == Some(112) => break,
                Err(error) => panic!("VHD83_FILLER_OTHER_ERROR: {:?}", error.raw_os_error()),
            }
        }
    }
    let m = file.metadata().unwrap();
    assert_eq!(m.file_attributes() & (0x200 | 0x800 | 0x400), 0);
    host_budget(host);
    println!("VHD83_FILLER_WIN32_112_ON_BOUNDED_DEST");
}

fn capacity_case(
    source: &std::path::Path,
    dest: &std::path::Path,
    host: &std::path::Path,
    journalled: bool,
) {
    let (source, dest) = fixture_folders(
        source,
        dest,
        if journalled { "journalled" } else { "direct" },
    );
    let payload = vec![0x53; SOURCE_BYTES];
    let path = source.join("source.bin");
    fs::write(&path, &payload).unwrap();
    let mut handle = windows::open_source(&path).unwrap();
    let directory = windows::open_destination(&dest).unwrap();
    let free = windows::available(&directory, &dest).unwrap();
    assert!(free >= SOURCE_BYTES as u64 + BLOCK_BYTES as u64);
    let mut filled = false;
    let progress = |progress: CopyProgress| {
        if !filled && progress.copied_bytes >= BLOCK_BYTES as u64 {
            filled = true;
            filler(&dest, host);
        }
    };
    let part_name = if journalled {
        let jpath = source.join("journal.sqlite3");
        let journal = Journal::open(&jpath).unwrap();
        let plan = journal
            .plan("source.bin", "dest/source.bin", SOURCE_BYTES as u64)
            .unwrap();
        let result = execute_with_publisher(
            &journal,
            plan,
            &mut handle,
            &directory,
            "source.bin",
            free,
            &CancellationToken::default(),
            progress,
            never_publish,
        )
        .unwrap();
        assert_eq!(result.status, "failed");
        let error = result.error.as_deref().unwrap();
        assert!(
            error.contains("StorageFull") && error.contains("(os error 112)"),
            "VHD83_NO_JOURNAL_WIN32_112"
        );
        assert!(result.sha256.is_none());
        assert!(
            result.copied_bytes >= BLOCK_BYTES as u64 && result.copied_bytes < SOURCE_BYTES as u64
        );
        drop(journal);
        for _ in 0..2 {
            let rows = recent_operation_observations(&jpath).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].status, OperationStatus::Failed);
            assert!(rows[0].manual_review_required && rows[0].partial_recorded);
            assert_eq!(rows[0].observed_copied_bytes, result.copied_bytes);
            assert_eq!(fs::read(&path).unwrap(), payload);
            assert!(!dest.join("source.bin").exists());
        }
        println!("VHD83_REAL_JOURNAL_WIN32_112");
        result.partial_name.unwrap()
    } else {
        let result = copy_to_partial(
            &mut handle,
            &directory,
            42,
            SOURCE_BYTES as u64,
            free,
            &CancellationToken::default(),
            progress,
        )
        .unwrap_err();
        assert_eq!(
            result.error.raw_os_error(),
            Some(112),
            "VHD83_NO_ENGINE_WIN32_112"
        );
        assert_eq!(result.error.kind(), io::ErrorKind::StorageFull);
        assert!(
            result.copied_bytes >= BLOCK_BYTES as u64 && result.copied_bytes < SOURCE_BYTES as u64
        );
        println!("VHD83_REAL_ENGINE_WIN32_112");
        result.partial_name.unwrap()
    };
    assert!(filled);
    assert_eq!(fs::read(&path).unwrap(), payload);
    assert_eq!(
        fs::read(dest.join("sentinel.bin")).unwrap(),
        b"keep synthetic"
    );
    assert!(!dest.join("source.bin").exists());
    assert!(crate::transfer::prepare_transfer(path.clone(), dest.clone()).is_err());
    println!("VHD83_REAL_FULL_PREFLIGHT_REFUSED");
    let part_path = dest.join(part_name);
    let part = fs::read(&part_path).unwrap();
    assert!(!part.is_empty() && part.len() <= payload.len());
    assert_eq!(part, payload[..part.len()]);
    drop(handle);
    drop(directory);
    // Delete only the exact, exclusively-created synthetic filler, never
    // the source, part, journal, sentinel, or any unrelated name.
    fs::remove_file(dest.join("capacity-filler.bin")).unwrap();
    host_budget(host);
    if journalled {
        let journal_path = source.join("journal.sqlite3");
        let old = crate::transfer::recent_transfers(&journal_path).unwrap();
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].status, "failed");
        let state = NativeTransferState::default();
        let selection = FileOperationSelection::begin(&state, FileAction::Copy).unwrap();
        let plan = crate::transfer::prepare_transfer(path.clone(), dest.clone()).unwrap();
        let fresh = selection
            .prepare(plan)
            .start_after_native_confirmation(&journal_path)
            .unwrap();
        assert_ne!(fresh.journal_id, old[0].id);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(snapshot) = active_operation(&state).unwrap() {
                if snapshot.status != OperationStatus::Running {
                    assert_eq!(snapshot.status, OperationStatus::CopyPublished);
                    assert_eq!(snapshot.journal_id, fresh.journal_id);
                    break;
                }
            }
            assert!(Instant::now() < deadline, "VHD83_FRESH_AFTER_FULL_TIMEOUT");
            std::thread::sleep(Duration::from_millis(10));
        }
        let rows = crate::transfer::recent_transfers(&journal_path).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].status, "published");
        assert_eq!(
            serde_json::to_value(&rows[1]).unwrap(),
            serde_json::to_value(&old[0]).unwrap()
        );
        use sha2::{Digest, Sha256};
        let destination = fs::read(dest.join("source.bin")).unwrap();
        let original = fs::read(&path).unwrap();
        assert_eq!(original, payload);
        assert_eq!(destination, original);
        assert_eq!(Sha256::digest(&destination), Sha256::digest(&original));
        assert_eq!(fs::read(&part_path).unwrap(), part);
        assert_eq!(
            fs::read(dest.join("sentinel.bin")).unwrap(),
            b"keep synthetic"
        );
        // New selection is refused at real existing destination. No write.
        assert!(crate::transfer::prepare_transfer(path.clone(), dest.clone()).is_err());
        assert_eq!(fs::read(dest.join("source.bin")).unwrap(), payload);
        assert_eq!(fs::read(&path).unwrap(), payload);
        println!("VHD83_NEW_CONSENT_AFTER_FULL_NATIVE_COPY_SHA_COLLISION_REFUSED");
    }
}

fn cancellation_and_fresh_plan(source: &std::path::Path, dest: &std::path::Path) {
    let (source, dest) = fixture_folders(source, dest, "cancel-retry");
    let path = source.join("source.bin");
    let payload = vec![0x31; BLOCK_BYTES * 4];
    fs::write(&path, &payload).unwrap();
    let mut handle = windows::open_source(&path).unwrap();
    let directory = windows::open_destination(&dest).unwrap();
    let free = windows::available(&directory, &dest).unwrap();
    let journal_path = source.join("journal.sqlite3");
    let journal = Journal::open(&journal_path).unwrap();
    let plan = journal
        .plan("source.bin", "dest/source.bin", payload.len() as u64)
        .unwrap();
    let gate = PauseControl::test_limit(Duration::from_secs(5));
    let token = CancellationToken::default();
    let mut resume_thread = None;
    let mut revalidated = false;
    let result = execute_with_pause(
        &journal,
        plan,
        &mut handle,
        &directory,
        "source.bin",
        free,
        &token,
        Some(&gate),
        |source_handle, dir, part| {
            let (part_handle, _, count) = part.expect("held native part required");
            assert_eq!(count, BLOCK_BYTES as u64);
            assert_eq!(part_handle.metadata()?.len(), count);
            windows::revalidate_source(source_handle, &path, payload.len() as u64)
                .map_err(io::Error::other)?;
            assert!(
                windows::available(dir, &dest).map_err(io::Error::other)? > payload.len() as u64
            );
            revalidated = true;
            Ok(())
        },
        |p| {
            if p.copied_bytes == BLOCK_BYTES as u64 && resume_thread.is_none() {
                gate.request(true).unwrap();
                let gate = gate.clone();
                resume_thread = Some(std::thread::spawn(move || {
                    let deadline = Instant::now() + Duration::from_secs(2);
                    while gate.phase().unwrap() != crate::transfer::TransferPhase::Paused {
                        assert!(Instant::now() < deadline, "VHD83_PAUSE_NOT_LIVE");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    gate.request(false).unwrap();
                }));
            } else if p.copied_bytes == (2 * BLOCK_BYTES) as u64 {
                gate.cancel(&token).unwrap();
            }
        },
        never_publish,
        never_publish,
    )
    .unwrap();
    resume_thread.unwrap().join().unwrap();
    assert!(revalidated && token.is_cancelled());
    assert_eq!(result.status, "interrupted");
    assert_eq!(result.copied_bytes, (2 * BLOCK_BYTES) as u64);
    let partial = dest.join(result.partial_name.as_deref().unwrap());
    assert_eq!(fs::read(&partial).unwrap(), payload[..2 * BLOCK_BYTES]);
    assert!(!dest.join("source.bin").exists());
    drop(journal);
    drop(handle);
    drop(directory);
    assert_eq!(
        recent_operation_observations(&journal_path).unwrap()[0].status,
        OperationStatus::Interrupted
    );
    // New bounded native plan and separate explicit fixture authorization.
    // The old ID/part is never resumed, re-used, removed or published.
    let state = NativeTransferState::default();
    let selection = FileOperationSelection::begin(&state, FileAction::Copy).unwrap();
    let new_plan = crate::transfer::prepare_transfer(path.clone(), dest.clone()).unwrap();
    let fresh = selection
        .prepare(new_plan)
        .start_after_native_confirmation(&journal_path)
        .unwrap();
    assert_ne!(fresh.journal_id, result.id);
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(snapshot) = active_operation(&state).unwrap() {
            if snapshot.status != OperationStatus::Running {
                assert_eq!(snapshot.status, OperationStatus::CopyPublished);
                assert_eq!(snapshot.journal_id, fresh.journal_id);
                break;
            }
        }
        assert!(Instant::now() < deadline, "VHD83_NEW_PLAN_TIMEOUT");
        std::thread::sleep(Duration::from_millis(10));
    }
    let history = recent_operation_observations(&journal_path).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].status, OperationStatus::CopyPublished);
    assert_eq!(history[1].status, OperationStatus::Interrupted);
    assert_eq!(fs::read(&partial).unwrap(), payload[..2 * BLOCK_BYTES]);
    assert_eq!(fs::read(path).unwrap(), payload);
    assert_eq!(fs::read(dest.join("source.bin")).unwrap(), payload);
    assert_eq!(
        fs::read(dest.join("sentinel.bin")).unwrap(),
        b"keep synthetic"
    );
    println!("VHD83_NATIVE_PAUSE_RESUME_CANCEL_NEW_CONFIRMED_PLAN");
}

struct OwnChild(Child);
impl Drop for OwnChild {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn crash_child(source: &std::path::Path, dest: &std::path::Path) -> ! {
    let (source, dest) = fixture_folders(source, dest, "native-crash");
    let path = source.join("source.bin");
    let payload = vec![0x63; BLOCK_BYTES * 3];
    fs::write(&path, &payload).unwrap();
    let mut handle = windows::open_source(&path).unwrap();
    let directory = windows::open_destination(&dest).unwrap();
    let free = windows::available(&directory, &dest).unwrap();
    let journal = Journal::open(&source.join("journal.sqlite3")).unwrap();
    let plan = journal
        .plan("source.bin", "dest/source.bin", payload.len() as u64)
        .unwrap();
    let id = plan.id;
    let _ = execute_with_publisher(
        &journal,
        plan,
        &mut handle,
        &directory,
        "source.bin",
        free,
        &CancellationToken::default(),
        |_| {},
        |part, dir, name| {
            assert_eq!(journal.get(id).unwrap().status, "verified");
            windows::publish(part, dir, name)?;
            let mut marker = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(source.join("ready"))
                .unwrap();
            marker.write_all(b"native-rename-done").unwrap();
            marker.sync_all().unwrap();
            std::thread::sleep(Duration::from_secs(60));
            panic!("own fixture child not terminated in time")
        },
    );
    panic!("native crash checkpoint not reached")
}

#[test]
#[ignore = "only dedicated attested disposable VHD runner"]
fn vhd83_capacity_and_crash() {
    let (source, dest, host) = roots();
    if std::env::var("DFU83_CRASH_CHILD").as_deref() == Ok("post-native-rename") {
        crash_child(&source, &dest);
    }
    host_budget(&host);
    capacity_case(&source, &dest, &host, false);
    capacity_case(&source, &dest, &host, true);
    cancellation_and_fresh_plan(&source, &dest);
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            EXPECTED,
            "--nocapture",
            "--test-threads=1",
        ])
        .env("DFU83_CRASH_CHILD", "post-native-rename")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut child = OwnChild(child);
    let deadline = Instant::now() + Duration::from_secs(30);
    let source = source.join("native-crash");
    let dest = dest.join("native-crash");
    loop {
        assert!(child.0.try_wait().unwrap().is_none());
        if fs::read(source.join("ready")).is_ok_and(|v| v == b"native-rename-done") {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
    let journal = source.join("journal.sqlite3");
    let payload = vec![0x63; BLOCK_BYTES * 3];
    let old = crate::transfer::recent_transfers(&journal).unwrap();
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].status, "verified");
    assert!(old[0].sha256.is_some() && old[0].partial_name.is_some());
    for _ in 0..2 {
        let observations = recent_operation_observations(&journal).unwrap();
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].status, OperationStatus::NeedsReview);
        assert!(observations[0].manual_review_required);
        assert_eq!(fs::read(source.join("source.bin")).unwrap(), payload);
        assert_eq!(fs::read(dest.join("source.bin")).unwrap(), payload);
        assert_eq!(
            fs::read(dest.join("sentinel.bin")).unwrap(),
            b"keep synthetic"
        );
        assert!(!dest.join(old[0].partial_name.as_deref().unwrap()).exists());
    }
    assert!(crate::transfer::prepare_transfer(source.join("source.bin"), dest).is_err());
    host_budget(&host);
    println!("VHD83_REAL_NATIVE_RENAME_CHILD_KILL_UNCERTAIN_RECOVERY");
}
