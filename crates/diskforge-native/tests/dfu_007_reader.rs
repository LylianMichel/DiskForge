#![cfg(any(windows, target_os = "linux"))]

use diskforge_native::{FileFilters, NativeScanState};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-dfu007-reader-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("tree")).unwrap();
        fs::write(root.join("tree/a.txt"), b"abc").unwrap();
        Self(root.canonicalize().unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn shared_reader_is_generation_scoped_and_cache_failure_keeps_current_index() {
    let fixture = Fixture::new();
    let state = NativeScanState::default();
    let reader = state.index_reader();
    assert!(reader.snapshot(1).is_err());
    let scan = state
        .begin_selection()
        .unwrap()
        .start(fixture.0.join("tree"))
        .unwrap();
    let now = Instant::now();
    loop {
        if reader.snapshot(scan.scan_id).unwrap().status != "running" {
            break;
        }
        assert!(now.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    let report = reader.snapshot(scan.scan_id).unwrap();
    assert!(report.complete);
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        serde_json::to_value(state.snapshot(scan.scan_id).unwrap()).unwrap()
    );
    let filters = FileFilters::default();
    assert_eq!(
        serde_json::to_value(
            reader
                .files(scan.scan_id, "size-desc", 0, false, &filters)
                .unwrap()
        )
        .unwrap(),
        serde_json::to_value(
            state
                .files(scan.scan_id, "size-desc", 0, false, &filters)
                .unwrap()
        )
        .unwrap()
    );
    let valid_db = fixture.0.join("scan.sqlite3");
    state.save_cache(scan.scan_id, &valid_db).unwrap();
    let bad_db = fixture.0.join("invalid.sqlite3");
    fs::write(&bad_db, b"not a database").unwrap();
    assert!(state.load_cache(&bad_db).is_err());
    assert!(state.clear_cache(&bad_db).is_err());
    assert_eq!(fs::read(&bad_db).unwrap(), b"not a database");
    assert_eq!(
        reader.snapshot(scan.scan_id).unwrap().logical_bytes,
        Some(3)
    );
    let cached = state.load_cache(&valid_db).unwrap().unwrap();
    assert!(reader.snapshot(scan.scan_id).is_err());
    assert!(reader.snapshot(cached.scan_id).unwrap().cached);
    assert!(reader
        .files(scan.scan_id, "size-desc", 0, false, &filters)
        .is_err());
    assert!(state.start_duplicates(cached.scan_id).is_err());
    state.clear_cache(&valid_db).unwrap();
    state.clear_cache(&valid_db).unwrap(); // idempotent and no data corruption
    assert!(state.load_cache(&valid_db).unwrap().is_none());
    assert_eq!(
        reader
            .files(cached.scan_id, "size-desc", 0, false, &filters)
            .unwrap()
            .total,
        1
    );
    // DiskForge intentionally preserves the displayed cached projection; it stays marked stale.
    assert!(reader.snapshot(cached.scan_id).unwrap().cached);
    assert_eq!(fs::read(fixture.0.join("tree/a.txt")).unwrap(), b"abc");
}
