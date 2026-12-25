use diskforge_native::{
    fileforge_live::NativeFileForgeState,
    fileforge_search::{NativeFileForgeSearchState, SearchQuery},
    FileFilters, NativeScanState,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(1);
        let seq = ID.fetch_add(1, Ordering::Relaxed);
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let root = temp.join(format!("dfu-search-live-{}-{seq}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn scan(state: &NativeScanState, f: &Fixture) -> u64 {
    let report = state.begin_selection().unwrap().start(f.0.clone()).unwrap();
    let start = Instant::now();
    loop {
        let snapshot = state.snapshot(report.scan_id).unwrap();
        if snapshot.status != "running" {
            assert!(snapshot.complete, "{snapshot:?}");
            return report.scan_id;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn same_scan_index_parity_exclusions_and_revoke() {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("docs/nested")).unwrap();
    fs::create_dir_all(f.0.join("docs-extra")).unwrap();
    fs::write(f.0.join("docs/nested/épreuve.txt"), b"one").unwrap();
    fs::write(f.0.join("docs-extra/épreuve.txt"), b"two").unwrap();
    fs::write(f.0.join("root.txt"), b"").unwrap();
    fs::write(f.0.join("skip.bin"), b"fixture").unwrap();
    let scans = NativeScanState::default();
    let ff = NativeFileForgeState::default();
    let state = NativeFileForgeSearchState::default();
    let next_job = || {
        static JOB: AtomicU64 = AtomicU64::new(1);
        JOB.fetch_add(1, Ordering::Relaxed)
    };
    let id = scan(&scans, &f);
    assert!(state.enable("forged".into(), id, &ff, &scans).is_err());
    let root = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap()
        .root_id;
    let scope = state.enable(root.clone(), id, &ff, &scans).unwrap();
    let filters = FileFilters {
        extension: Some("txt".into()),
        ..FileFilters::default()
    };
    let query = |scope| SearchQuery {
        scope,
        sort: "path-asc".into(),
        page: 0,
        filters: filters.clone(),
    };
    let reference = scans.files(id, "path-asc", 0, false, &filters).unwrap();
    let initial = state
        .query(query(scope.clone()), next_job(), &ff, &scans)
        .unwrap();
    assert_eq!(initial.page.total, reference.total);
    assert_eq!(
        initial
            .page
            .files
            .iter()
            .map(|f| &f.path)
            .collect::<Vec<_>>(),
        reference.files.iter().map(|f| &f.path).collect::<Vec<_>>()
    );
    let dirs = state.directories(scope.clone(), 0, &ff, &scans).unwrap();
    let index = dirs
        .items
        .iter()
        .find(|d| d.display_path.ends_with("docs"))
        .unwrap()
        .index;
    let next = state
        .set_exclusion(scope.clone(), index, true, &ff, &scans)
        .unwrap();
    assert_ne!(scope, next);
    assert!(state
        .query(query(scope.clone()), next_job(), &ff, &scans)
        .is_err());
    let excluded = state
        .query(query(next.clone()), next_job(), &ff, &scans)
        .unwrap();
    assert_eq!(excluded.page.total, 2);
    assert!(excluded
        .page
        .files
        .iter()
        .any(|f| f.path.contains("docs-extra")));
    assert!(!excluded
        .page
        .files
        .iter()
        .any(|f| f.path.contains("nested")));
    let next = state
        .set_exclusion(next, index, false, &ff, &scans)
        .unwrap();
    assert_eq!(
        state
            .query(query(next.clone()), next_job(), &ff, &scans)
            .unwrap()
            .page
            .total,
        3
    );
    assert_eq!(
        scans
            .files(id, "path-asc", 0, false, &filters)
            .unwrap()
            .total,
        3
    );
    state.clear(next.clone()).unwrap();
    assert!(state.query(query(next), next_job(), &ff, &scans).is_err());
    assert_eq!(
        scans
            .files(id, "path-asc", 0, false, &filters)
            .unwrap()
            .total,
        3
    );
}
#[test]
fn same_root_live_only_no_reuse_after_cache_or_reselection() {
    let f = Fixture::new();
    let other = Fixture::new();
    let dbdir = Fixture::new();
    fs::write(f.0.join("f.txt"), b"fixture").unwrap();
    let scans = NativeScanState::default();
    let ff = NativeFileForgeState::default();
    let state = NativeFileForgeSearchState::default();
    let next_job = || {
        static JOB: AtomicU64 = AtomicU64::new(1);
        JOB.fetch_add(1, Ordering::Relaxed)
    };
    let id = scan(&scans, &f);
    let wrong = ff
        .begin_selection()
        .unwrap()
        .finish(&other.0, None, &scans)
        .unwrap();
    assert!(state.enable(wrong.root_id, id, &ff, &scans).is_err());
    let right = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    let scope = state
        .enable(right.root_id.clone(), id, &ff, &scans)
        .unwrap();
    let query = |scope| SearchQuery {
        scope,
        sort: "size-desc".into(),
        page: 0,
        filters: FileFilters::default(),
    };
    assert_eq!(
        state
            .query(query(scope.clone()), next_job(), &ff, &scans)
            .unwrap()
            .page
            .total,
        1
    );
    let db = dbdir.0.join("fixture.sqlite3");
    scans.save_cache(id, &db).unwrap();
    let cached = scans.load_cache(&db).unwrap().unwrap();
    assert!(state.query(query(scope), next_job(), &ff, &scans).is_err());
    assert!(state
        .enable(right.root_id.clone(), cached.scan_id, &ff, &scans)
        .is_err());
    let fresh = scan(&scans, &f);
    let live = state.enable(right.root_id, fresh, &ff, &scans).unwrap();
    let replacement = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    assert!(state.query(query(live), next_job(), &ff, &scans).is_err());
    let latest = state
        .enable(replacement.root_id, fresh, &ff, &scans)
        .unwrap();
    assert_eq!(
        state
            .query(query(latest.clone()), next_job(), &ff, &scans)
            .unwrap()
            .page
            .total,
        1
    );
    let _next = scan(&scans, &other);
    assert!(state.query(query(latest), next_job(), &ff, &scans).is_err());
}

#[test]
fn bounded_pages_exclusions_and_unknown_wire_fields() {
    let f = Fixture::new();
    for index in 0..70 {
        let path = f.0.join(format!("dir-{index:03}"));
        fs::create_dir(&path).unwrap();
    }
    for index in 0..150 {
        fs::write(f.0.join(format!("file-{index:03}.txt")), b"fixture").unwrap();
    }
    let scans = NativeScanState::default();
    let ff = NativeFileForgeState::default();
    let state = NativeFileForgeSearchState::default();
    let next_job = || {
        static JOB: AtomicU64 = AtomicU64::new(1);
        JOB.fetch_add(1, Ordering::Relaxed)
    };
    let id = scan(&scans, &f);
    let known = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    let mut scope = state.enable(known.root_id, id, &ff, &scans).unwrap();
    let query = |scope, page| SearchQuery {
        scope,
        page,
        sort: "path-asc".into(),
        filters: FileFilters::default(),
    };
    let first = state
        .query(query(scope.clone(), 0), next_job(), &ff, &scans)
        .unwrap()
        .page;
    let second = state
        .query(query(scope.clone(), 1), next_job(), &ff, &scans)
        .unwrap()
        .page;
    assert_eq!(
        (first.total, first.files.len(), second.files.len()),
        (150, 100, 50)
    );
    assert_ne!(first.files.last().unwrap().path, second.files[0].path);
    let mut ids = state
        .directories(scope.clone(), 0, &ff, &scans)
        .unwrap()
        .items
        .into_iter()
        .map(|d| d.index)
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 50);
    ids.extend(
        state
            .directories(scope.clone(), 1, &ff, &scans)
            .unwrap()
            .items
            .into_iter()
            .map(|d| d.index),
    );
    assert_eq!(ids.len(), 70);
    assert!(state
        .directories(scope.clone(), usize::MAX, &ff, &scans)
        .is_err());
    let initial = scope.clone();
    for &index in ids.iter().take(64) {
        scope = state
            .set_exclusion(scope, index, true, &ff, &scans)
            .unwrap();
    }
    assert!(state
        .set_exclusion(scope.clone(), ids[64], true, &ff, &scans)
        .is_err());
    assert!(state
        .set_exclusion(scope.clone(), usize::MAX, true, &ff, &scans)
        .is_err());
    assert!(state.clear(initial).is_err()); // old revocation cannot clear a newer scope
    assert_eq!(
        state
            .query(query(scope.clone(), 0), next_job(), &ff, &scans)
            .unwrap()
            .page
            .total,
        150
    );
    state.clear(scope).unwrap();
    for input in [
        r#"{"scope":{"root_id":"root-1","scan_id":1,"revision":1},"sort":"path-asc","page":0,"filters":{},"path":"anything"}"#,
        r#"{"scope":{"root_id":"root-1","scan_id":1,"revision":1,"path":"anything"},"sort":"path-asc","page":0,"filters":{}}"#,
        r#"{"scope":{"root_id":"root-1","scan_id":1,"revision":1},"sort":"path-asc","page":0,"filters":{"path":"anything"}}"#,
    ] {
        assert!(serde_json::from_str::<SearchQuery>(input).is_err());
    }
}
