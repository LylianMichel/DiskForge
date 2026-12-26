use diskforge_native::{
    fileforge_live::{AnalysisOrigin, EntryReference, NativeFileForgeState, PageRequest},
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
        let base = std::env::temp_dir().canonicalize().unwrap();
        let path = base.join(format!("dfu-live-{}-{seq}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn page(root: &str, parent: Option<EntryReference>) -> PageRequest {
    PageRequest {
        root_id: root.into(),
        parent,
        offset: 0,
        limit: 50,
    }
}
fn scan(s: &NativeScanState, f: &Fixture) -> u64 {
    let id = s
        .begin_selection()
        .unwrap()
        .start(f.0.clone())
        .unwrap()
        .scan_id;
    let start = Instant::now();
    loop {
        let snap = s.snapshot(id).unwrap();
        if snap.status != "running" {
            assert!(snap.complete, "{snap:?}");
            return id;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn explicit_selection_real_unicode_listing_breadcrumb_and_reselection() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("épreuve")).unwrap();
    fs::write(f.0.join("épreuve").join("vide.txt"), b"").unwrap();
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    assert!(state.list(page("fake", None)).is_err());
    let select = state.begin_selection().unwrap();
    assert!(state.begin_selection().is_err());
    let live = select.finish(&f.0, None, &scans).unwrap();
    assert!(live.initial_parent.is_none());
    let root = live.root_id;
    let list = state.list(page(&root, None)).unwrap();
    assert_eq!(list.total, 1);
    let folder = list.items[0].entry_ref.clone();
    let children = state.list(page(&root, Some(folder.clone()))).unwrap();
    assert_eq!(children.items[0].size_bytes, Some(0));
    let detail = state.inspect(children.items[0].entry_ref.clone()).unwrap();
    assert_eq!(detail.label, "vide.txt");
    let trail = state
        .breadcrumb(root.clone(), Some(folder.clone()))
        .unwrap();
    assert_eq!(trail.len(), 2);
    assert_eq!(trail[1].label, "épreuve");
    let select = state.begin_selection().unwrap();
    assert!(state.list(page(&root, None)).is_err());
    drop(select); // cancelled picker preserves explicitly selected root
    assert_eq!(state.list(page(&root, None)).unwrap().total, 1);
    let next = state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    assert_ne!(root, next.root_id);
    assert!(state.list(page(&root, None)).is_err());
    assert!(state.inspect(folder).is_err());
    state.close(next.root_id.clone()).unwrap();
    assert!(state.list(page(&next.root_id, None)).is_err());
}
// Two fresh executables each create precisely their first catalogue and
// first observed entry in their own synthetic fixture. No user path is
// passed to a child; only the opaque synthetic reference crosses processes.
#[test]
fn fresh_processes_never_replay_an_old_root_reference() {
    const CHILD: &str = "DISKFORGE_DFU106_ROOT_GENERATION_CHILD";
    const OLD: &str = "DISKFORGE_DFU106_OLD_REFERENCE";
    const MARKER: &str = "DFU106_SYNTHETIC_REFERENCE=";
    if let Ok(mode) = std::env::var(CHILD) {
        let f = Fixture::new();
        fs::create_dir(f.0.join("folder-fixture")).unwrap();
        let state = NativeFileForgeState::default();
        let selected = state
            .begin_selection()
            .unwrap()
            .finish(&f.0, None, &NativeScanState::default())
            .unwrap();
        let root = selected.root_id;
        let entries = state.list(page(&root, None)).unwrap();
        assert_eq!(entries.total, 1);
        let reference = entries.items[0].entry_ref.clone();
        assert!(state.inspect(reference.clone()).is_ok());
        if mode == "issue" {
            println!("{MARKER}{}", serde_json::to_string(&reference).unwrap());
        } else {
            assert_eq!(mode, "reject");
            let previous: EntryReference =
                serde_json::from_str(&std::env::var(OLD).unwrap()).unwrap();
            // The local entry counter is deliberately identical. The scope
            // ID must prevent interpretation of that ID in the fresh catalog.
            assert_eq!(reference.id, previous.id);
            assert_ne!(root, previous.root_id, "scope ID reused across processes");
            assert!(state.inspect(previous.clone()).is_err());
            assert!(state.list(page(&previous.root_id, None)).is_err());
            assert!(state.list(page(&root, Some(previous))).is_err());
            assert_eq!(state.list(page(&root, Some(reference))).unwrap().total, 0);
            println!("DFU106_CROSS_PROCESS_STALE_REFERENCE_REFUSED");
        }
        state.close(root).unwrap();
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let run = |mode: &str, previous: Option<&str>| {
        let mut command = std::process::Command::new(&exe);
        command
            .args([
                "--exact",
                "fresh_processes_never_replay_an_old_root_reference",
                "--nocapture",
            ])
            .env(CHILD, mode)
            .env_remove(OLD);
        if let Some(previous) = previous {
            command.env(OLD, previous);
        }
        command.output().unwrap()
    };
    let first = run("issue", None);
    assert!(first.status.success(), "initial synthetic child failed");
    let stdout = String::from_utf8(first.stdout).unwrap();
    let payload = stdout
        .lines()
        .find_map(|line| line.strip_prefix(MARKER))
        .expect("child emitted synthetic reference");
    let old: EntryReference = serde_json::from_str(payload).unwrap();
    assert!(old.root_id.starts_with("root-"));
    let second = run("reject", Some(payload));
    if !second.status.success() {
        let diagnostic = String::from_utf8_lossy(&second.stderr);
        assert!(
            !diagnostic.contains("scope ID reused across processes"),
            "DFU106 regression: scope ID reused across independent processes"
        );
        panic!(
            "fresh child rejected generation proof (child status {:?})",
            second.status.code()
        );
    }
    let stdout = String::from_utf8(second.stdout).unwrap();
    assert!(stdout.contains("DFU106_CROSS_PROCESS_STALE_REFERENCE_REFUSED"));
    println!("DFU106_CROSS_PROCESS_STALE_REFERENCE_REFUSED");
}

#[test]
fn live_treemap_and_file_result_require_fresh_exact_root_and_open_only_parent() {
    let f = Fixture::new();
    let other = Fixture::new();
    fs::create_dir(f.0.join("docs")).unwrap();
    fs::write(f.0.join("docs").join("test.txt"), b"fixture").unwrap();
    let scans = NativeScanState::default();
    let id = scan(&scans, &f);
    let ff = NativeFileForgeState::default();
    let origin = AnalysisOrigin::Treemap {
        scan_id: id,
        block_index: 0,
    };
    assert!(ff
        .begin_selection()
        .unwrap()
        .finish(&other.0, Some(origin.clone()), &scans)
        .is_err());
    let opened = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(origin), &scans)
        .unwrap();
    let parent = opened.initial_parent.unwrap();
    assert_eq!(
        ff.breadcrumb(opened.root_id.clone(), Some(parent.clone()))
            .unwrap()[1]
            .label,
        "docs"
    );
    assert_eq!(
        ff.list(page(&opened.root_id, Some(parent))).unwrap().total,
        1
    );

    let file_origin = AnalysisOrigin::FileResult {
        scan_id: id,
        sort: "size-desc".into(),
        page: 0,
        large_only: false,
        filters: FileFilters::default(),
        row_index: 0,
    };
    let opened = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(file_origin.clone()), &scans)
        .unwrap();
    assert_eq!(
        ff.breadcrumb(opened.root_id, opened.initial_parent)
            .unwrap()[1]
            .label,
        "docs"
    );
    fs::remove_file(f.0.join("docs").join("test.txt")).unwrap();
    assert!(ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(file_origin.clone()), &scans)
        .is_err());
    let _next = scan(&scans, &other);
    assert!(ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(file_origin), &scans)
        .is_err());
}

#[test]
fn duplicate_jump_refuses_wrong_job_member_cache_and_unselected_root() {
    let f = Fixture::new();
    let db_dir = Fixture::new();
    fs::create_dir(f.0.join("docs")).unwrap();
    fs::write(f.0.join("docs/a.txt"), b"same").unwrap();
    fs::write(f.0.join("docs/b.txt"), b"same").unwrap();
    let scans = NativeScanState::default();
    let id = scan(&scans, &f);
    let job = scans.start_duplicates(id).unwrap().job_id;
    let start = Instant::now();
    loop {
        let summary = scans.duplicate_summary(job).unwrap();
        if summary.status != "running" {
            assert!(summary.complete);
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    let ff = NativeFileForgeState::default();
    let origin = |job_id, member_index| AnalysisOrigin::Duplicate {
        scan_id: id,
        job_id,
        group_index: 0,
        member_index,
    };
    for bad in [origin(job + 1, 0), origin(job, 99)] {
        assert!(ff
            .begin_selection()
            .unwrap()
            .finish(&f.0, Some(bad), &scans)
            .is_err());
    }
    let opened = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(origin(job, 0)), &scans)
        .unwrap();
    assert_eq!(
        ff.breadcrumb(opened.root_id, opened.initial_parent)
            .unwrap()[1]
            .label,
        "docs"
    );
    let db = db_dir.0.join("fixture.sqlite3");
    scans.save_cache(id, &db).unwrap();
    let loaded = scans.load_cache(&db).unwrap().unwrap();
    assert!(loaded.cached);
    let cache_origin = AnalysisOrigin::Treemap {
        scan_id: loaded.scan_id,
        block_index: 0,
    };
    assert!(ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, Some(cache_origin), &scans)
        .is_err());
    assert_eq!(fs::read(f.0.join("docs/a.txt")).unwrap(), b"same");
}
#[cfg(unix)]
#[test]
fn replacement_of_selected_root_or_observed_child_never_follows_new_binding() {
    let f = Fixture::new();
    let moved = Fixture::new();
    let ff = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    fs::create_dir(f.0.join("child")).unwrap();
    let live = ff
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    let child = ff.list(page(&live.root_id, None)).unwrap().items[0]
        .entry_ref
        .clone();
    fs::rename(f.0.join("child"), moved.0.join("child")).unwrap();
    fs::create_dir(f.0.join("child")).unwrap();
    fs::write(f.0.join("child/unobserved.txt"), b"fixture").unwrap();
    assert!(ff.list(page(&live.root_id, Some(child.clone()))).is_err());
    assert!(ff.breadcrumb(live.root_id.clone(), Some(child)).is_err());
    fs::rename(&f.0, moved.0.join("original")).unwrap();
    fs::create_dir(&f.0).unwrap();
    fs::write(f.0.join("other.txt"), b"not selected").unwrap();
    assert!(ff.list(page(&live.root_id, None)).is_err());
}
#[test]
fn wire_disallows_paths_and_unknown_fields() {
    for input in [
        r#"{"kind":"treemap","scan_id":1,"block_index":0,"path":"anything"}"#,
        r#"{"kind":"treemap","scan_id":1,"block_index":0,"extra":false}"#,
        r#"{"kind":"unrecognized","scan_id":1,"block_index":0}"#,
    ] {
        assert!(serde_json::from_str::<AnalysisOrigin>(input).is_err());
    }
    assert!(serde_json::from_str::<PageRequest>(
        r#"{"root_id":"root-1","parent":null,"offset":0,"limit":10,"path":"anything"}"#
    )
    .is_err());
}
