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
