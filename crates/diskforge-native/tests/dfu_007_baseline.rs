#![cfg(any(windows, target_os = "linux"))]

use diskforge_native::{FileFilters, NativeScanState, ScanSnapshot};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-dfu007-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("tree")).unwrap();
        fs::create_dir(root.join("db")).unwrap();
        fs::create_dir(root.join("tree/sub")).unwrap();
        fs::write(root.join("tree/a.txt"), b"abc").unwrap();
        fs::write(root.join("tree/sub/b.bin"), b"12345").unwrap();
        fs::write(root.join("tree/sub/c.txt"), b"12").unwrap();
        Self(root.canonicalize().unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn finished(state: &NativeScanState, id: u64) -> ScanSnapshot {
    let now = Instant::now();
    loop {
        let result = state.snapshot(id).unwrap();
        if result.status != "running" {
            return result;
        }
        assert!(now.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
}

// This same test is run against the untouched candidate and the extracted index.
#[test]
fn existing_api_preserves_fixture_aggregates_filters_and_cache() {
    let f = Fixture::new();
    let state = NativeScanState::default();
    let root = f.0.join("tree");
    let db = f.0.join("db/scan-cache.sqlite3");
    assert!(state.snapshot(1).is_err());
    let permit = state.begin_selection().unwrap();
    drop(permit); // cancelled picker must not scan
    assert!(state.snapshot(1).is_err());
    let scan = state
        .begin_selection()
        .unwrap()
        .start(root.clone())
        .unwrap();
    let report = finished(&state, scan.scan_id);
    assert!(report.complete);
    assert_eq!(report.status, "completed");
    assert_eq!(
        (report.entry_count, report.file_count, report.logical_bytes),
        (4, 3, Some(10))
    );
    let vis = report.visualization.unwrap();
    let folders: Vec<_> = vis
        .folders
        .iter()
        .map(|b| (b.label.as_str(), b.file_count, b.logical_bytes))
        .collect();
    assert_eq!(
        folders,
        vec![("sub", 2, Some(7)), ("Fichiers à la racine", 1, Some(3))]
    );
    let types: Vec<_> = vis
        .types
        .iter()
        .map(|b| (b.label.as_str(), b.file_count, b.logical_bytes))
        .collect();
    assert_eq!(types, vec![(".bin", 1, Some(5)), (".txt", 2, Some(5))]);
    let page = state
        .files(scan.scan_id, "size-desc", 0, false, &FileFilters::default())
        .unwrap();
    let sizes: Vec<_> = page.files.iter().map(|f| f.size).collect();
    assert_eq!(
        (page.total, page.page_size, sizes),
        (3, 100, vec![Some(5), Some(3), Some(2)])
    );
    let filtered = state
        .files(
            scan.scan_id,
            "size-desc",
            0,
            false,
            &FileFilters {
                extension: Some("txt".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(filtered.total, 2);
    assert!(state
        .files(scan.scan_id, "invalid", 0, false, &FileFilters::default())
        .is_err());
    state.save_cache(scan.scan_id, &db).unwrap();
    fs::write(root.join("a.txt"), b"changed").unwrap();
    let restored = state.load_cache(&db).unwrap().unwrap();
    assert!(restored.cached);
    assert_eq!(restored.logical_bytes, Some(10)); // never reopened the old root
    assert_eq!(restored.scanned_at, report.scanned_at);
    assert!(state.start_duplicates(restored.scan_id).is_err());
    assert!(state.snapshot(scan.scan_id).is_err());
    state.clear_cache(&db).unwrap();
    assert!(state.load_cache(&db).unwrap().is_none());
    assert!(state.snapshot(restored.scan_id).unwrap().cached); // documented display semantics
    let fresh = state
        .begin_selection()
        .unwrap()
        .start(root.clone())
        .unwrap();
    assert_eq!(finished(&state, fresh.scan_id).logical_bytes, Some(14));
    assert_eq!(fs::read(root.join("a.txt")).unwrap(), b"changed");
}
