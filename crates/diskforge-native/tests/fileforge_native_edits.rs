use diskforge_native::{
    fileforge_edits::NativeEditRequest,
    fileforge_live::{EntryReference, NativeFileForgeState, PageRequest},
    NativeScanState,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(1);
        let seq = ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dfu-edit-{}-{seq}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn select(state: &NativeFileForgeState, f: &Fixture) -> String {
    state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &NativeScanState::default())
        .unwrap()
        .root_id
}
fn create(root: &str, name: &str) -> NativeEditRequest {
    NativeEditRequest::CreateDirectory {
        root_id: root.into(),
        parent: None,
        name: name.into(),
    }
}
fn row(state: &NativeFileForgeState, root: &str, name: &str) -> EntryReference {
    state
        .list(PageRequest {
            root_id: root.into(),
            parent: None,
            offset: 0,
            limit: 100,
        })
        .unwrap()
        .items
        .into_iter()
        .find(|f| f.display_path.ends_with(name))
        .unwrap()
        .entry_ref
}
fn rename(root: &str, entry: EntryReference, name: &str) -> NativeEditRequest {
    NativeEditRequest::Rename {
        root_id: root.into(),
        entry,
        name: name.into(),
    }
}
#[test]
fn malformed_names_and_renderer_paths_are_refused() {
    let f = Fixture::new();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    let root = select(&state, &f);
    for name in [
        "..",
        "CON.txt",
        "../outside",
        "a/b",
        "a\\b",
        "C:evil",
        ".diskforge-1",
        "trailing.",
    ] {
        assert!(state
            .edit(&scans, create(&root, name), |_| panic!(
                "forbidden name confirmed"
            ))
            .is_err());
    }
    assert!(state
        .edit(&scans, create("unknown", "safe"), |_| panic!(
            "foreign scope confirmed"
        ))
        .is_err());
    assert!(serde_json::from_str::<NativeEditRequest>(r#"{"kind":"create_directory","root_id":"root-1","parent":null,"name":"safe","path":"anything"}"#).is_err());
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 0);
}
#[cfg(not(windows))]
#[test]
fn non_windows_refuses_mutation_without_dialog_or_effect() {
    let f = Fixture::new();
    fs::write(f.0.join("original.txt"), b"fixture").unwrap();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "original.txt");
    assert!(state
        .edit(&scans, create(&root, "new"), |_| panic!(
            "unavailable platform confirmed"
        ))
        .is_err());
    assert!(state
        .edit(&scans, rename(&root, source, "new.txt"), |_| panic!(
            "unavailable platform confirmed"
        ))
        .is_err());
    assert_eq!(fs::read(f.0.join("original.txt")).unwrap(), b"fixture");
    assert!(!f.0.join("new").exists());
    assert!(!f.0.join("new.txt").exists());
}
#[cfg(windows)]
#[test]
fn ntfs_create_rename_cancel_collision_and_revoke() {
    let f = Fixture::new();
    fs::write(f.0.join("original.txt"), b"fixture").unwrap();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    let root = select(&state, &f);
    let cancel = state
        .edit(&scans, create(&root, "cancelled"), |preview| {
            assert!(preview.text().contains("cancelled"));
            false
        })
        .unwrap();
    assert_eq!(cancel.status, "cancelled");
    assert!(!f.0.join("cancelled").exists());
    assert!(!cancel.selection_revoked);
    let created = state
        .edit(&scans, create(&root, "créé"), |preview| {
            assert!(preview.text().contains("créé"));
            true
        })
        .unwrap();
    assert_eq!(created.status, "applied");
    assert!(created.selection_revoked);
    assert!(f.0.join("créé").is_dir());
    assert!(state
        .list(PageRequest {
            root_id: root,
            parent: None,
            offset: 0,
            limit: 10
        })
        .is_err());
    let root = select(&state, &f);
    let source = row(&state, &root, "original.txt");
    assert!(state
        .edit(
            &scans,
            rename(&root, source.clone(), "ORIGINAL.txt"),
            |_| panic!("case-only confirmed")
        )
        .is_err());
    fs::write(f.0.join("exists.txt"), b"keep").unwrap();
    assert!(state
        .edit(
            &scans,
            rename(&root, source.clone(), "exists.txt"),
            |_| panic!("collision confirmed")
        )
        .is_err());
    let renamed = state
        .edit(&scans, rename(&root, source, "renommé.txt"), |preview| {
            let text = preview.text();
            assert!(text.contains("original.txt") && text.contains("renommé.txt"));
            true
        })
        .unwrap();
    assert_eq!(renamed.status, "applied");
    assert!(renamed.selection_revoked);
    assert!(!f.0.join("original.txt").exists());
    assert_eq!(fs::read(f.0.join("renommé.txt")).unwrap(), b"fixture");
    assert_eq!(fs::read(f.0.join("exists.txt")).unwrap(), b"keep");
}
#[cfg(windows)]
#[test]
fn ntfs_stale_source_and_foreign_reference_refused() {
    let f = Fixture::new();
    let other = Fixture::new();
    fs::write(f.0.join("source.txt"), b"old").unwrap();
    fs::write(other.0.join("source.txt"), b"outside").unwrap();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    let foreign_root = select(&state, &other);
    let foreign = row(&state, &foreign_root, "source.txt");
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    assert!(state
        .edit(&scans, rename(&root, foreign, "new.txt"), |_| panic!(
            "foreign reference confirmed"
        ))
        .is_err());
    fs::rename(f.0.join("source.txt"), f.0.join("original-kept.txt")).unwrap();
    fs::write(f.0.join("source.txt"), b"new").unwrap();
    assert!(state
        .edit(&scans, rename(&root, source, "new.txt"), |_| panic!(
            "replaced object confirmed"
        ))
        .is_err());
    assert_eq!(fs::read(f.0.join("original-kept.txt")).unwrap(), b"old");
    assert_eq!(fs::read(f.0.join("source.txt")).unwrap(), b"new");
    assert_eq!(fs::read(other.0.join("source.txt")).unwrap(), b"outside");
}

#[cfg(windows)]
#[test]
fn nested_creation_directory_rename_and_locked_source() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("parent")).unwrap();
    fs::write(f.0.join("parent").join("kept.txt"), b"keep").unwrap();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    let root = select(&state, &f);
    let parent = row(&state, &root, "parent");
    let created = state
        .edit(
            &scans,
            NativeEditRequest::CreateDirectory {
                root_id: root.clone(),
                parent: Some(parent),
                name: "child".into(),
            },
            |_| true,
        )
        .unwrap();
    assert_eq!(created.status, "applied");
    assert!(f.0.join("parent").join("child").is_dir());
    let root = select(&state, &f);
    let parent = row(&state, &root, "parent");
    let cancelled = state
        .edit(&scans, rename(&root, parent.clone(), "new"), |_| {
            assert!(fs::rename(f.0.join("parent"), f.0.join("competing")).is_err());
            false
        })
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert!(f.0.join("parent").is_dir());
    let renamed = state
        .edit(&scans, rename(&root, parent, "new"), |_| true)
        .unwrap();
    assert_eq!(renamed.status, "applied");
    assert!(f.0.join("new").join("child").is_dir());
    assert_eq!(fs::read(f.0.join("new").join("kept.txt")).unwrap(), b"keep");
    assert!(!f.0.join("parent").exists());
}

#[cfg(windows)]
#[test]
fn ntfs_renaming_invalidates_old_analysis_and_requires_explicit_new_scan() {
    use diskforge_native::{
        fileforge_live::AnalysisOrigin,
        fileforge_search::{NativeFileForgeSearchState, SearchQuery},
        FileFilters,
    };
    use std::{
        thread,
        time::{Duration, Instant},
    };
    fn scan(scans: &NativeScanState, fixture: &Fixture) -> u64 {
        let id = scans
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap()
            .scan_id;
        let start = Instant::now();
        loop {
            let report = scans.snapshot(id).unwrap();
            if report.status != "running" {
                assert!(report.complete);
                return id;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
        }
    }
    let f = Fixture::new();
    let dbdir = Fixture::new();
    let db = dbdir.0.join("test-cache.sqlite3");
    fs::write(f.0.join("original.txt"), b"fixture").unwrap();
    fs::write(f.0.join("copy.txt"), b"fixture").unwrap();
    let scans = NativeScanState::default();
    let old = scan(&scans, &f);
    scans.save_cache(old, &db).unwrap();
    let before = fs::read(&db).unwrap();
    let state = NativeFileForgeState::default();
    let root = state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap()
        .root_id;
    let source = row(&state, &root, "original.txt");
    let search = NativeFileForgeSearchState::default();
    let scope = search.enable(root.clone(), old, &state, &scans).unwrap();
    let query = || SearchQuery {
        scope: scope.clone(),
        sort: "path-asc".into(),
        page: 0,
        filters: FileFilters::default(),
    };
    assert_eq!(
        search.query(query(), 1, &state, &scans).unwrap().page.total,
        2
    );
    let job = scans.start_duplicates(old).unwrap().job_id;
    let started = Instant::now();
    loop {
        let summary = scans.duplicate_summary(job).unwrap();
        if summary.status != "running" {
            assert!(summary.complete && summary.group_count == 1);
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    scans.review_duplicate_group(job, 0, Some(0), true).unwrap();
    let cancelled = state
        .edit(
            &scans,
            rename(&root, source.clone(), "cancelled.txt"),
            |_| false,
        )
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert_eq!(cancelled.invalidated_analysis.scan_id, None);
    assert_eq!(cancelled.invalidated_analysis.duplicate_job_id, None);
    assert!(scans.snapshot(old).is_ok());
    assert!(scans.duplicate_summary(job).is_ok());
    let picker = scans.begin_selection().unwrap();
    assert!(state
        .edit(&scans, rename(&root, source.clone(), "busy.txt"), |_| true)
        .is_err());
    drop(picker);
    assert!(f.0.join("original.txt").exists());
    assert!(!f.0.join("busy.txt").exists());
    assert!(scans.snapshot(old).is_ok());
    let out = state
        .edit(&scans, rename(&root, source, "renamed.txt"), |_| true)
        .unwrap();
    assert_eq!(out.status, "applied");
    assert_eq!(out.invalidated_analysis.scan_id, Some(old));
    assert_eq!(out.invalidated_analysis.duplicate_job_id, Some(job));
    assert!(!f.0.join("original.txt").exists());
    assert_eq!(fs::read(f.0.join("renamed.txt")).unwrap(), b"fixture");
    assert_eq!(fs::read(f.0.join("copy.txt")).unwrap(), b"fixture");
    assert!(scans.snapshot(old).is_err());
    assert!(scans.snapshot(old + 1).is_err(), "no hidden rescan");
    assert!(scans
        .files(old, "path-asc", 0, false, &FileFilters::default())
        .is_err());
    assert!(scans.start_duplicates(old).is_err());
    assert!(scans.duplicate_summary(job).is_err());
    assert!(scans.review_duplicate_group(job, 0, None, true).is_err());
    assert!(search.query(query(), 2, &state, &scans).is_err());
    assert!(state
        .begin_selection()
        .unwrap()
        .finish(
            &f.0,
            Some(AnalysisOrigin::FileResult {
                scan_id: old,
                sort: "path-asc".into(),
                page: 0,
                large_only: false,
                filters: FileFilters::default(),
                row_index: 0
            }),
            &scans
        )
        .is_err());
    assert_eq!(fs::read(&db).unwrap(), before);
    let cached = scans.load_cache(&db).unwrap().unwrap();
    assert!(cached.cached);
    let new_root = state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap()
        .root_id;
    assert!(search
        .enable(new_root.clone(), old, &state, &scans)
        .is_err());
    assert!(search
        .enable(new_root.clone(), cached.scan_id, &state, &scans)
        .is_err());
    let fresh = scan(&scans, &f);
    assert!(fresh > cached.scan_id);
    let fresh_scope = search.enable(new_root, fresh, &state, &scans).unwrap();
    let result = search
        .query(
            SearchQuery {
                scope: fresh_scope,
                sort: "path-asc".into(),
                page: 0,
                filters: FileFilters::default(),
            },
            1,
            &state,
            &scans,
        )
        .unwrap();
    assert_eq!(result.page.total, 2);
    assert!(result
        .page
        .files
        .iter()
        .any(|f| f.path.ends_with("renamed.txt")));
    assert!(!result
        .page
        .files
        .iter()
        .any(|f| f.path.ends_with("original.txt")));
}
