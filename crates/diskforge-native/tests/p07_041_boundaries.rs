//! P07-041: invalid public service calls with synthetic, bounded fixtures.
#![cfg(any(windows, target_os = "linux"))]

use diskforge_native::{transfer, FileFilters, NativeScanState};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "diskforge-p07-041-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let fixture = Self(path.canonicalize().unwrap());
        fs::create_dir(fixture.0.join("scan")).unwrap();
        fs::write(
            fixture.0.join("scan").join("secret-fixture.txt"),
            b"SYNTHETIC-NOT-A-SECRET",
        )
        .unwrap();
        fixture
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn rejects_malformed_requests_and_cache_cannot_authorize_hashing() {
    let fixture = Fixture::new();
    let state = NativeScanState::default();
    assert!(state
        .begin_selection()
        .unwrap()
        .start(PathBuf::from("relative"))
        .is_err());
    // Windows canonicalize() produces a verbatim path. PathBuf::join on
    // such paths normalizes dot segments, so join("..") would test a valid
    // directory instead of the malicious literal parent component.
    let mut raw = fixture.0.join("scan").into_os_string();
    raw.push(std::path::MAIN_SEPARATOR.to_string());
    raw.push("..");
    let malformed = PathBuf::from(raw);
    assert!(
        malformed
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir)),
        "fixture must retain literal parent component: {malformed:?}"
    );
    let error = state
        .begin_selection()
        .unwrap()
        .start(malformed)
        .err()
        .expect("literal parent component must be rejected before selecting a directory");
    assert_eq!(
        error,
        "Choisissez un dossier local, pas une racine de disque."
    );
    let scan = state
        .begin_selection()
        .unwrap()
        .start(fixture.0.join("scan"))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let snapshot = state.snapshot(scan.scan_id).unwrap();
        if snapshot.status != "running" {
            assert!(snapshot.complete);
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let defaults = FileFilters::default();
    assert!(state.snapshot(u64::MAX).is_err());
    assert!(state
        .files(scan.scan_id, "unsupported-sort", 0, false, &defaults)
        .is_err());
    assert!(state
        .files(scan.scan_id, "size-desc", usize::MAX, false, &defaults)
        .is_err());
    for f in [
        FileFilters {
            extension: Some("../bin".into()),
            ..Default::default()
        },
        FileFilters {
            path_contains: Some("bad\npath".into()),
            ..Default::default()
        },
        FileFilters {
            modified_from: Some(20),
            modified_before: Some(10),
            ..Default::default()
        },
        FileFilters {
            extension: Some("txt".into()),
            no_extension: true,
            ..Default::default()
        },
    ] {
        assert!(state
            .files(scan.scan_id, "size-desc", 0, false, &f)
            .is_err());
    }
    assert!(state
        .review_duplicate_group(u64::MAX, 0, None, true)
        .is_err());
    assert!(transfer::NativeTransferState::default()
        .cancel(u64::MAX)
        .is_err());
    // Cache contains only metadata (not the fixture bytes), and may not authorize a fresh hash.
    let cache = fixture.0.join("cache.sqlite3");
    state.save_cache(scan.scan_id, &cache).unwrap();
    let reloaded = NativeScanState::default();
    let snapshot = reloaded.load_cache(&cache).unwrap().unwrap();
    assert!(snapshot.cached);
    assert!(reloaded.start_duplicates(snapshot.scan_id).is_err());
    assert!(!fs::read(&cache)
        .unwrap()
        .windows(b"SYNTHETIC-NOT-A-SECRET".len())
        .any(|w| w == b"SYNTHETIC-NOT-A-SECRET"));
    assert_eq!(
        fs::read(fixture.0.join("scan").join("secret-fixture.txt")).unwrap(),
        b"SYNTHETIC-NOT-A-SECRET"
    );
}

#[test]
fn invalid_local_database_is_refused_without_overwriting() {
    let fixture = Fixture::new();
    let corrupt = fixture.0.join("invalid.sqlite3");
    let bytes = b"not a database - synthetic fixture";
    fs::write(&corrupt, bytes).unwrap();
    assert!(NativeScanState::default().load_cache(&corrupt).is_err());
    assert_eq!(fs::read(&corrupt).unwrap(), bytes);
    assert!(transfer::recent_transfers(&corrupt).is_err());
    assert_eq!(fs::read(&corrupt).unwrap(), bytes);
}

#[cfg(unix)]
#[test]
fn refuses_cache_and_journal_symlink_to_synthetic_outside_file() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let file = fixture.0.join("outside-fixture.txt");
    let alias = fixture.0.join("scan").join("alias.sqlite3");
    fs::write(&file, b"outside fixture, unchanged").unwrap();
    symlink(&file, &alias).unwrap();
    assert!(NativeScanState::default().load_cache(&alias).is_err());
    assert!(transfer::recent_transfers(&alias).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"outside fixture, unchanged");
}

#[cfg(windows)]
#[test]
fn windows_locked_regular_source_refuses_before_publication_and_releases_selection() {
    use diskforge_native::transfer::{prepare_transfer, NativeTransferState};
    use std::{os::windows::fs::OpenOptionsExt, os::windows::io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    const ERROR_SHARING_VIOLATION: i32 = 32;
    fn identity(file: &fs::File) -> (u32, u64) {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: held synthetic fixture file and initialized output structure.
        assert_ne!(
            unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) },
            0,
            "fixture identity must be available"
        );
        let id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        assert_ne!(id, 0, "fixture identity must be nonzero");
        (info.dwVolumeSerialNumber, id)
    }

    let fixture = Fixture::new();
    let source = fixture.0.join("scan").join("secret-fixture.txt");
    let destination = fixture.0.join("destination");
    let journal = fixture.0.join("journal.sqlite3");
    fs::create_dir(&destination).unwrap();
    let expected = fs::read(&source).unwrap();
    let state = NativeTransferState::default();

    // Real Windows-exclusive handle on synthetic data, opened read-only.
    // Independently establish the OS sharing violation before testing the
    // public transfer preparation service; no simulated errors or writes.
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&source)
        .unwrap();
    let original_identity = identity(&locked);
    let actual_os_refusal = fs::File::open(&source)
        .err()
        .expect("exclusive fixture must refuse an independent read handle");
    assert_eq!(
        actual_os_refusal.raw_os_error(),
        Some(ERROR_SHARING_VIOLATION),
        "must reproduce a real sharing violation, not just another error"
    );

    let permit = state.begin_selection().unwrap();
    assert!(
        prepare_transfer(source.clone(), destination.clone()).is_err(),
        "native preparation must refuse an exclusively opened source"
    );
    assert_eq!(identity(&locked), original_identity);
    assert!(state.snapshot().unwrap().is_none());
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
    assert!(!journal.exists());
    drop(permit);
    drop(locked);

    let reopened = fs::File::open(&source).unwrap();
    assert_eq!(identity(&reopened), original_identity);
    assert_eq!(fs::read(&source).unwrap(), expected);
    drop(reopened);

    // Positive control: the same path and destination now permit preparation.
    // While the plan holds the source, a competing writer must be refused.
    // Never call start: this is a proof before native confirmation/publication.
    let permit = state.begin_selection().unwrap();
    let plan = prepare_transfer(source.clone(), destination.clone()).unwrap();
    let writer_refusal = fs::OpenOptions::new()
        .write(true)
        .open(&source)
        .err()
        .expect("prepared source must exclude concurrent writers");
    assert_eq!(writer_refusal.raw_os_error(), Some(ERROR_SHARING_VIOLATION));
    drop(plan);
    drop(permit);

    let reopened = fs::File::open(&source).unwrap();
    assert_eq!(identity(&reopened), original_identity);
    assert_eq!(fs::read(&source).unwrap(), expected);
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
    assert!(!journal.exists());
    assert!(state.snapshot().unwrap().is_none());
    println!("P07-041_LOCKED_SOURCE_REAL_WINDOWS_REFUSAL_VERIFIED");
}
