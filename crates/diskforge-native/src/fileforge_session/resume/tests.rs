use super::*;
use crate::{
    fileforge_live::{EntryReference, NativeFileForgeState, PageRequest},
    NativeScanState,
};
use diskforge_domain::fileforge::{FileCatalog, ListRequest};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for _ in 0..32 {
            let p = std::env::temp_dir().join(format!(
                "df-resume-{}-{t}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("fixture: {e}"),
            }
        }
        panic!("fixture root collision");
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn layout() -> SessionLayout {
    use super::super::LayoutMode::*;
    SessionLayout {
        version: 1,
        tabs: vec![List, Grid, List],
        active: 1,
        right_mode: Some(Grid),
    }
}
fn root(f: &Fixture) -> PathBuf {
    let root = f.0.join("private-root-witness");
    fs::create_dir_all(root.join("album-privé").join("inner-private")).unwrap();
    fs::write(
        root.join("album-privé")
            .join("inner-private")
            .join("sentinel-private.txt"),
        b"fixture untouched",
    )
    .unwrap();
    fs::write(root.join("ordinary-private.txt"), b"fixture only").unwrap();
    root
}
fn get(cat: &NativeCatalog, parent: Option<EntryRef>, name: &str) -> EntryRef {
    cat.list(&ListRequest::new(cat.root_id().clone(), parent, 0, 50).unwrap())
        .unwrap()
        .items
        .into_iter()
        .find(|item| {
            Path::new(item.display_path())
                .file_name()
                .and_then(|n| n.to_str())
                == Some(name)
        })
        .unwrap()
        .entry_ref()
        .clone()
}
fn nested(cat: &NativeCatalog) -> (EntryRef, EntryRef) {
    let a = get(cat, None, "album-privé");
    let b = get(cat, Some(a.clone()), "inner-private");
    (a, b)
}
fn save(store: &ResumeStore, dir: &Path, cat: &NativeCatalog) -> (EntryRef, EntryRef) {
    let (a, b) = nested(cat);
    store
        .save_selected(
            dir,
            cat,
            layout(),
            &[None, Some(b.clone()), Some(b.clone())],
            Some(a.clone()),
        )
        .unwrap();
    (a, b)
}

#[test]
fn actual_disk_roundtrip_preserves_layout_and_deduplicates_fresh_current_directories() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    assert!(store.preview(&app).unwrap().is_none());
    store.clear(&app).unwrap();
    assert!(!app.exists());
    let old = NativeCatalog::from_selected_root(&root).unwrap();
    let (_, old_b) = save(&store, &app, &old);
    let old_root = old.root_id().clone();
    drop(old);
    drop(store);
    let layout_store = super::super::LayoutStore::default();
    layout_store.save(&app, layout()).unwrap();
    let layout_bytes = fs::read(app.join(super::super::FILE)).unwrap();
    let conn = Connection::open(app.join(RESUME_FILE)).unwrap();
    let payload: String = conn
        .query_row("SELECT payload FROM layout", [], |r| r.get(0))
        .unwrap();
    let doc: Document = serde_json::from_str(&payload).unwrap();
    assert_eq!(doc.tabs[1], doc.tabs[2]);
    assert_eq!(doc.tabs[1].history.len(), 1);
    assert_eq!(doc.locations[doc.tabs[1].history[0]].len(), 2);
    for private in [
        "private-root-witness",
        "album-privé",
        "inner-private",
        "sentinel-private.txt",
        "ordinary-private.txt",
        "root_id",
        "entry_ref",
        old_b.id.as_str(),
        old_root.as_str(),
    ] {
        assert!(
            !payload.contains(private),
            "persistent private field: {private}"
        );
    }
    drop(conn);
    let restarted = ResumeStore::default();
    assert_eq!(restarted.preview(&app).unwrap(), Some(layout()));
    let fresh = NativeCatalog::from_selected_root(&root).unwrap();
    let fresh_id = fresh.root_id().clone();
    assert_ne!(fresh_id, old_root);
    let restored = restarted.restore_selected(&app, fresh).unwrap().unwrap();
    assert_eq!(restored.layout, layout());
    assert_eq!(restored.tabs[0], None);
    assert_eq!(restored.tabs[1], restored.tabs[2]);
    let current = restored.tabs[1].clone().unwrap();
    assert_eq!(current.root_id, fresh_id);
    assert_ne!(current.root_id, old_b.root_id);
    let row = get(&restored.catalog, Some(current), "sentinel-private.txt");
    assert_eq!(row.root_id, fresh_id);
    assert_eq!(
        get(&restored.catalog, restored.right.clone(), "inner-private"),
        restored.tabs[1].clone().unwrap()
    );
    assert_eq!(
        fs::read(root.join("album-privé/inner-private/sentinel-private.txt")).unwrap(),
        b"fixture untouched"
    );
    restarted.clear(&app).unwrap();
    assert!(ResumeStore::default().preview(&app).unwrap().is_none());
    assert_eq!(
        fs::read(app.join(super::super::FILE)).unwrap(),
        layout_bytes
    );
    assert_eq!(layout_store.load(&app).unwrap(), Some(layout()));
}

#[test]
fn wrong_moved_replaced_and_absent_root_refused_without_changing_saved_data() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let old = NativeCatalog::from_selected_root(&root).unwrap();
    save(&store, &app, &old);
    let path = app.join(RESUME_FILE);
    let before = fs::read(&path).unwrap();
    let other = f.0.join("other");
    fs::create_dir_all(other.join("album-privé/inner-private")).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&other).unwrap())
        .is_err());
    // Do not assume Windows directory delete-sharing. Unix also tests a
    // stale held handle, below; the same path substitution is tested on both.
    #[cfg(windows)]
    drop(old);
    let moved = f.0.join("moved");
    fs::rename(&root, &moved).unwrap();
    assert!(NativeCatalog::from_selected_root(&root).is_err());
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&moved).unwrap())
        .is_err());
    fs::create_dir_all(root.join("album-privé/inner-private")).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    #[cfg(unix)]
    assert!(store
        .save_selected(&app, &old, layout(), &[None, None, None], None)
        .is_err());
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn renamed_and_substituted_descendants_rejected_all_or_nothing() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let old = NativeCatalog::from_selected_root(&root).unwrap();
    save(&store, &app, &old);
    drop(old);
    let before = fs::read(app.join(RESUME_FILE)).unwrap();
    let inner = root.join("album-privé/inner-private");
    let moved = root.join("album-privé/moved");
    fs::rename(&inner, &moved).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    fs::create_dir(&inner).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    assert_eq!(
        fs::read(moved.join("sentinel-private.txt")).unwrap(),
        b"fixture untouched"
    );
    fs::remove_dir(&inner).unwrap();
    fs::rename(moved, inner).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .unwrap()
        .is_some());
}

#[cfg(unix)]
#[test]
fn symlink_substitution_and_parent_alias_never_follow_or_overwrite() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let old = NativeCatalog::from_selected_root(&root).unwrap();
    save(&store, &app, &old);
    drop(old);
    let before = fs::read(app.join(RESUME_FILE)).unwrap();
    let inner = root.join("album-privé/inner-private");
    fs::rename(&inner, f.0.join("outside")).unwrap();
    symlink(f.0.join("outside"), &inner).unwrap();
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    let alias = f.0.join("app-alias");
    symlink(&app, &alias).unwrap();
    assert!(store.preview(&alias).is_err());
    assert!(store.clear(&alias).is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    assert_eq!(
        fs::read(f.0.join("outside/sentinel-private.txt")).unwrap(),
        b"fixture untouched"
    );
}

#[test]
fn rejects_unobserved_file_cross_root_and_depth_without_writing() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let other = NativeCatalog::from_selected_root(&root).unwrap();
    let (other_a, _) = nested(&other);
    let file = get(&cat, None, "ordinary-private.txt");
    let unknown = EntryRef::new(cat.root_id().as_str(), "entry-999999").unwrap();
    for bad in [other_a, file, unknown] {
        assert!(store
            .save_selected(&app, &cat, layout(), &[None, Some(bad), None], None)
            .is_err());
        assert!(!app.exists());
    }
    assert!(store
        .save_selected(&app, &cat, layout(), &[None], None)
        .is_err());
    assert!(!app.exists());
    let mut p = root.clone();
    for n in 0..=MAX_RESUME_DEPTH {
        p = p.join(format!("depth-{n}"));
    }
    fs::create_dir_all(p).unwrap();
    let deep = NativeCatalog::from_selected_root(&root).unwrap();
    let mut parent = None;
    for n in 0..=MAX_RESUME_DEPTH {
        parent = Some(get(&deep, parent, &format!("depth-{n}")));
    }
    assert!(store
        .save_selected(&app, &deep, layout(), &[None, parent, None], None)
        .is_err());
    assert!(!app.exists());
    let used = NativeCatalog::from_selected_root(&root).unwrap();
    let _ = get(&used, None, "ordinary-private.txt");
    save(&store, &app, &cat);
    assert!(store.restore_selected(&app, used).is_err());
}

#[test]
fn corrupt_or_linked_database_refused_without_touching_original_or_layout() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    save(&store, &app, &cat);
    let path = app.join(RESUME_FILE);
    let initial = fs::read(&path).unwrap();
    let journal = app.join(format!("{RESUME_FILE}-journal"));
    fs::write(&journal, b"foreign journal").unwrap();
    assert!(store.preview(&app).is_err());
    assert!(store.clear(&app).is_err());
    assert_eq!(fs::read(&path).unwrap(), initial);
    fs::remove_file(journal).unwrap();
    let link = app.join("other.sqlite");
    fs::hard_link(&path, &link).unwrap();
    assert!(store.preview(&app).is_err());
    assert!(store.clear(&app).is_err());
    assert_eq!(fs::read(&link).unwrap(), initial);
    fs::remove_file(link).unwrap();
    let conn = Connection::open(&path).unwrap();
    let payload: String = conn
        .query_row("SELECT payload FROM layout", [], |r| r.get(0))
        .unwrap();
    let mut bad: serde_json::Value = serde_json::from_str(&payload).unwrap();
    bad["path"] = serde_json::json!("bad fixture");
    conn.execute(
        "UPDATE layout SET payload=?1",
        [serde_json::to_string(&bad).unwrap()],
    )
    .unwrap();
    drop(conn);
    let before = fs::read(&path).unwrap();
    assert!(store.preview(&app).is_err());
    assert!(store.clear(&app).is_err());
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    assert!(store
        .save_selected(&app, &cat, layout(), &[None, None, None], None)
        .is_err());
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn actual_native_owner_drops_refused_resume_and_commits_only_fresh_observed_root() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let state = NativeFileForgeState::default();
    let first = state
        .begin_selection()
        .unwrap()
        .finish(&root, None, &NativeScanState::default())
        .unwrap();
    let page = state
        .list(PageRequest {
            root_id: first.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 64,
        })
        .unwrap();
    let a = page
        .items
        .iter()
        .find(|x| x.display_path.ends_with("album-privé"))
        .unwrap()
        .entry_ref
        .clone();
    state
        .save_resume_session(
            &store,
            &app,
            &first.root_id,
            layout(),
            &[None, Some(a.clone()), Some(a.clone())],
            Some(a.clone()),
        )
        .unwrap();
    assert!(state.preview_workspace_session(&store, &app).is_err());
    state.close(first.root_id.clone()).unwrap();
    let preview = state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let wrong = f.0.join("wrong");
    fs::create_dir(&wrong).unwrap();
    assert!(state
        .begin_resume_selection(&preview)
        .unwrap()
        .finish_resume(&wrong)
        .is_err());
    assert!(state
        .list(PageRequest {
            root_id: first.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 1
        })
        .is_err());
    assert!(state.begin_resume_selection(&preview).is_err());
    let preview = state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let resumed = state
        .begin_resume_selection(&preview)
        .unwrap()
        .finish_resume(&root)
        .unwrap();
    assert_ne!(resumed.root_id, first.root_id);
    assert_eq!(resumed.layout, layout());
    assert_eq!(resumed.tabs[1], resumed.tabs[2]);
    assert_eq!(resumed.tabs[1].as_ref().unwrap().root_id, resumed.root_id);
    let old = state.list(PageRequest {
        root_id: resumed.root_id.clone(),
        parent: Some(EntryReference {
            root_id: first.root_id,
            id: a.id,
        }),
        offset: 0,
        limit: 1,
    });
    assert!(old.is_err());
    let child = state
        .list(PageRequest {
            root_id: resumed.root_id.clone(),
            parent: resumed.tabs[1].clone(),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert!(child
        .items
        .iter()
        .any(|x| x.display_path.ends_with("inner-private")));
}

#[test]
fn excess_immediate_entries_refuse_whole_restore_without_recursive_search() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let old = NativeCatalog::from_selected_root(&root).unwrap();
    save(&store, &app, &old);
    drop(old);
    let before = fs::read(app.join(RESUME_FILE)).unwrap();
    // A real synthetic crowded directory, not a fabricated page reply.
    for i in 0..4097 {
        fs::File::create(root.join(format!("crowded-{i:04}.txt"))).unwrap();
    }
    assert!(store
        .restore_selected(&app, NativeCatalog::from_selected_root(&root).unwrap())
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    assert_eq!(
        fs::read(root.join("album-privé/inner-private/sentinel-private.txt")).unwrap(),
        b"fixture untouched"
    );
}

#[test]
fn actual_new_process_reopens_saved_session_fixture() {
    const CHILD: &str = "DF_P11_RESUME_CHILD_FIXTURE";
    if let Some(value) = std::env::var_os(CHILD) {
        let fixture = PathBuf::from(value);
        assert_eq!(fixture.parent(), Some(std::env::temp_dir().as_path()));
        assert!(fixture
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("df-resume-"));
        assert!(fs::symlink_metadata(&fixture).unwrap().is_dir());
        let root = fixture.join("private-root-witness");
        let app = fixture.join("app");
        let store = ResumeStore::default();
        assert_eq!(store.preview(&app).unwrap(), Some(layout()));
        let fresh = NativeCatalog::from_selected_root(&root).unwrap();
        let restored = store.restore_selected(&app, fresh).unwrap().unwrap();
        assert_eq!(restored.tabs[1], restored.tabs[2]);
        assert_eq!(
            get(
                &restored.catalog,
                restored.tabs[1].clone(),
                "sentinel-private.txt"
            )
            .root_id,
            restored.catalog.root_id().clone()
        );
        println!("DF_RESUME_CHILD_VERIFIED");
        return;
    }
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    save(&ResumeStore::default(), &app, &cat);
    drop(cat);
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "fileforge_session::resume::tests::actual_new_process_reopens_saved_session_fixture",
            "--nocapture",
        ])
        .env(CHILD, &f.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "child restart failed: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("DF_RESUME_CHILD_VERIFIED"),
        "child verify marker missing"
    );
}

#[test]
fn old_current_only_capture_writes_the_full_session_shape_without_paths() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    save(&ResumeStore::default(), &app, &cat);
    let conn = Connection::open(app.join(RESUME_FILE)).unwrap();
    let payload: String = conn
        .query_row("SELECT payload FROM layout", [], |r| r.get(0))
        .unwrap();
    let doc: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(
        doc["version"], 2,
        "current-only capture must also use the full session document schema"
    );
    assert_eq!(doc["tabs"][0]["history"].as_array().unwrap().len(), 1);
    assert_eq!(doc["tabs"][0]["cursor"], 0);
    assert_eq!(doc["tabs"][0]["favorites"], serde_json::json!([]));
    assert!(doc["locations"].is_array());
}

fn pane(
    history: Vec<Option<EntryRef>>,
    cursor: usize,
    favorites: Vec<EntryRef>,
) -> PaneSession<EntryRef> {
    PaneSession {
        history,
        cursor,
        favorites,
    }
}

#[test]
fn full_workspace_roundtrip_preserves_forward_history_order_cursor_and_favorites() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let tabs = vec![
        pane(
            vec![None, Some(a.clone()), Some(b.clone()), Some(a.clone())],
            1,
            vec![b.clone(), a.clone()],
        ),
        pane(vec![Some(b.clone()), None], 1, vec![a.clone()]),
        pane(vec![None], 0, vec![]),
    ];
    let right = pane(vec![Some(b.clone()), Some(a.clone())], 0, vec![b.clone()]);
    store
        .save_workspace(&app, &cat, layout(), &tabs, Some(right))
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    assert_eq!(preview.layout, layout());
    assert_eq!(preview.history_entries, vec![4, 2, 1, 2]);
    assert_eq!(preview.favorite_entries, vec![2, 1, 0, 1]);
    let old_id = cat.root_id().clone();
    let old_a = a.id.as_str().to_owned();
    drop(cat);
    drop(store);
    let reopened = ResumeStore::default();
    let fresh = NativeCatalog::from_selected_root(&root).unwrap();
    let fresh_id = fresh.root_id().clone();
    assert_ne!(old_id, fresh_id);
    let restored = reopened
        .restore_workspace(&app, fresh, &preview.revision)
        .unwrap()
        .unwrap();
    let pa = &restored.tab_sessions[0];
    let fresh_a = pa.history[1].clone().unwrap();
    let fresh_b = pa.history[2].clone().unwrap();
    assert_eq!(fresh_a.root_id, fresh_id);
    assert_eq!(fresh_b.root_id, fresh_id);
    assert_eq!(
        pa,
        &pane(
            vec![
                None,
                Some(fresh_a.clone()),
                Some(fresh_b.clone()),
                Some(fresh_a.clone())
            ],
            1,
            vec![fresh_b.clone(), fresh_a.clone()]
        )
    );
    assert_eq!(
        restored.tab_sessions[1],
        pane(vec![Some(fresh_b.clone()), None], 1, vec![fresh_a.clone()])
    );
    assert_eq!(restored.tab_sessions[2], pane(vec![None], 0, vec![]));
    assert_eq!(
        restored.right_session,
        Some(pane(
            vec![Some(fresh_b.clone()), Some(fresh_a.clone())],
            0,
            vec![fresh_b.clone()]
        ))
    );
    assert_eq!(restored.tabs[0], Some(fresh_a.clone()));
    assert_eq!(restored.right, Some(fresh_b.clone()));
    assert_eq!(
        get(&restored.catalog, Some(fresh_a), "inner-private"),
        fresh_b
    );
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    for private in [
        "private-root-witness",
        "album-privé",
        "inner-private",
        old_id.as_str(),
        &old_a,
        "root_id",
        "entry_ref",
    ] {
        assert!(
            !bytes
                .windows(private.len())
                .any(|w| w == private.as_bytes()),
            "persistent private data {private}"
        );
    }
}

#[test]
fn full_workspace_rejects_bad_history_favorites_and_stale_preview_without_writing() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let good = pane(
        vec![None, Some(a.clone()), Some(b.clone())],
        1,
        vec![b.clone()],
    );
    let good_tabs = vec![good.clone(), good.clone(), good.clone()];
    store
        .save_workspace(&app, &cat, layout(), &good_tabs, Some(good.clone()))
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    let other = NativeCatalog::from_selected_root(&root).unwrap();
    let (foreign, _) = nested(&other);
    let file = get(&cat, None, "ordinary-private.txt");
    for bad in [
        pane(vec![], 0, vec![]),
        pane(vec![None], 1, vec![]),
        pane(vec![None; 65], 0, vec![]),
        pane(vec![None], 0, vec![a.clone(); 65]),
        pane(vec![None], 0, vec![a.clone(), a.clone()]),
        pane(vec![Some(foreign.clone())], 0, vec![]),
        pane(vec![None], 0, vec![foreign]),
        pane(vec![Some(file.clone())], 0, vec![]),
        pane(vec![None], 0, vec![file]),
    ] {
        let mut tabs = good_tabs.clone();
        tabs[1] = bad;
        assert!(store
            .save_workspace(&app, &cat, layout(), &tabs, Some(good.clone()))
            .is_err());
        assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
    }
    let mut changed = good.clone();
    changed.cursor = 2;
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[good.clone(), changed.clone(), good.clone()],
            Some(changed),
        )
        .unwrap();
    let changed_bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    assert_ne!(bytes, changed_bytes);
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision
        )
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), changed_bytes);
    let now = store.preview_workspace(&app).unwrap().unwrap();
    assert_ne!(preview.revision, now.revision);
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &now.revision
        )
        .unwrap()
        .is_some());
}

#[test]
fn unavailable_non_current_history_or_favorite_refuses_whole_workspace() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let p = pane(vec![None, Some(a.clone())], 0, vec![b]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    drop(cat);
    let nested = root.join("album-privé/inner-private");
    let moved = f.0.join("moved");
    fs::rename(&nested, &moved).unwrap();
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision
        )
        .is_err());
    fs::rename(moved, nested).unwrap();
    let album = root.join("album-privé");
    fs::rename(&album, f.0.join("moved-album")).unwrap();
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision
        )
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
}

#[test]
fn full_native_owner_requires_closed_root_fresh_preview_and_new_history_references() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let state = NativeFileForgeState::default();
    let initial = state
        .begin_selection()
        .unwrap()
        .finish(&root, None, &NativeScanState::default())
        .unwrap();
    let page = state
        .list(PageRequest {
            root_id: initial.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 64,
        })
        .unwrap();
    let a = page
        .items
        .iter()
        .find(|item| item.display_path.ends_with("album-privé"))
        .unwrap()
        .entry_ref
        .clone();
    let b = state
        .list(PageRequest {
            root_id: initial.root_id.clone(),
            parent: Some(a.clone()),
            offset: 0,
            limit: 64,
        })
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.display_path.ends_with("inner-private"))
        .unwrap()
        .entry_ref;
    let p = PaneSession {
        history: vec![None, Some(a.clone()), Some(b.clone())],
        cursor: 1,
        favorites: vec![b.clone(), a.clone()],
    };
    state
        .save_workspace_session(
            &store,
            &app,
            &initial.root_id,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p.clone()),
        )
        .unwrap();
    let old_preview = store.preview_workspace(&app).unwrap().unwrap();
    let mut changed = p.clone();
    changed.cursor = 2;
    state
        .save_workspace_session(
            &store,
            &app,
            &initial.root_id,
            layout(),
            &[p.clone(), changed.clone(), p.clone()],
            Some(changed),
        )
        .unwrap();
    assert!(state.preview_workspace_session(&store, &app).is_err());
    state.close(initial.root_id.clone()).unwrap();
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &old_preview.revision
        )
        .is_err());
    let preview = state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    assert!(state
        .list(PageRequest {
            root_id: initial.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 1
        })
        .is_err());
    let resumed = state
        .begin_resume_selection(&preview)
        .unwrap()
        .finish_resume(&root)
        .unwrap();
    assert_ne!(resumed.root_id, initial.root_id);
    let left = &resumed.tab_sessions[0];
    assert_eq!(left.cursor, 1);
    assert_eq!(left.history.len(), 3);
    assert_eq!(left.favorites.len(), 2);
    assert_eq!(resumed.tab_sessions[1].cursor, 2);
    assert_eq!(resumed.right_session.as_ref().unwrap().cursor, 2);
    for reference in left.history.iter().flatten().chain(&left.favorites) {
        assert_eq!(reference.root_id, resumed.root_id);
    }
    assert!(state
        .list(PageRequest {
            root_id: resumed.root_id.clone(),
            parent: Some(a),
            offset: 0,
            limit: 1
        })
        .is_err());
    assert!(state
        .list(PageRequest {
            root_id: resumed.root_id.clone(),
            parent: left.history[1].clone(),
            offset: 0,
            limit: 64
        })
        .unwrap()
        .items
        .iter()
        .any(|item| item.entry_ref == left.favorites[0]));
    state.close(resumed.root_id).unwrap();
}

#[test]
fn malformed_full_document_refuses_any_write_or_replay() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let p = pane(vec![None, Some(a.clone()), Some(b)], 1, vec![a]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p.clone()),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let path = app.join(RESUME_FILE);
    let conn = Connection::open(&path).unwrap();
    let payload: String = conn
        .query_row("SELECT payload FROM layout", [], |row| row.get(0))
        .unwrap();
    drop(conn);
    let original: serde_json::Value = serde_json::from_str(&payload).unwrap();
    let poison: Vec<fn(&mut serde_json::Value)> = vec![
        |v| v["version"] = serde_json::json!(1),
        |v| v["tabs"][0]["cursor"] = serde_json::json!(99),
        |v| v["tabs"][0]["history"][0] = serde_json::json!(999),
        |v| v["tabs"][0]["favorites"] = serde_json::json!([0]), // root as favorite
        |v| v["tabs"][0]["favorites"] = serde_json::json!([1, 1]),
        |v| {
            v["locations"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!([]))
        }, // duplicate and unused
        |v| {
            v["locations"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!([vec![9; 32]]))
        }, // unused valid-shaped digest
        |v| v["tabs"][0]["plaintext_path"] = serde_json::json!("bad fixture"),
        |v| {
            v.as_object_mut().unwrap().remove("right");
        },
    ];
    for corrupt in poison {
        let mut bad = original.clone();
        corrupt(&mut bad);
        let conn = Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE layout SET payload=?1",
            [serde_json::to_string(&bad).unwrap()],
        )
        .unwrap();
        drop(conn);
        let bytes = fs::read(&path).unwrap();
        assert!(store.preview_workspace(&app).is_err());
        assert!(store
            .restore_workspace(
                &app,
                NativeCatalog::from_selected_root(&root).unwrap(),
                &preview.revision
            )
            .is_err());
        assert!(store
            .save_workspace(
                &app,
                &cat,
                layout(),
                &[p.clone(), p.clone(), p.clone()],
                Some(p.clone())
            )
            .is_err());
        assert!(store.clear(&app).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn global_distinct_location_limit_is_atomic_and_full_per_pane_history_is_recovered() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    for i in 0..MAX_LOCATIONS {
        fs::create_dir(root.join(format!("folder-{i:03}"))).unwrap();
    }
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let dirs = cat
        .list(&ListRequest::new(cat.root_id().clone(), None, 0, 50).unwrap())
        .unwrap();
    assert!(dirs.total > MAX_LOCATIONS);
    let all = (0..MAX_LOCATIONS)
        .map(|i| get_from_pages(&cat, &format!("folder-{i:03}")))
        .collect::<Vec<_>>();
    // Two independent 64-item histories and 64 favorites each fit within the
    // deduplicated location cap. Repeated references do not cost extra space.
    let first = pane(
        all[..64].iter().cloned().map(Some).collect(),
        31,
        all[..64].to_vec(),
    );
    let second = pane(
        all[64..].iter().cloned().map(Some).collect(),
        63,
        all[64..].to_vec(),
    );
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[first.clone(), second.clone(), first.clone()],
            Some(second.clone()),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    assert_eq!(preview.history_entries, vec![64; 4]);
    assert_eq!(preview.favorite_entries, vec![64; 4]);
    let before = fs::read(app.join(RESUME_FILE)).unwrap();
    let overflow = pane(vec![None], 0, vec![]);
    assert!(store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[first.clone(), second.clone(), overflow],
            Some(second)
        )
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    let fresh = store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision,
        )
        .unwrap()
        .unwrap();
    assert_eq!(fresh.tab_sessions[0].history.len(), 64);
    assert_eq!(fresh.tab_sessions[0].cursor, 31);
    assert_eq!(fresh.tab_sessions[1].favorites.len(), 64);
    assert_eq!(fresh.tab_sessions[0], fresh.tab_sessions[2]);
}
fn get_from_pages(cat: &NativeCatalog, name: &str) -> EntryRef {
    for offset in (0..256).step_by(50) {
        let page = cat
            .list(&ListRequest::new(cat.root_id().clone(), None, offset, 50).unwrap())
            .unwrap();
        if let Some(item) = page.items.iter().find(|item| {
            Path::new(item.display_path())
                .file_name()
                .and_then(|n| n.to_str())
                == Some(name)
        }) {
            return item.entry_ref().clone();
        }
        if offset + page.items.len() >= page.total {
            break;
        }
    }
    panic!("synthetic directory absent: {name}")
}

#[cfg(unix)]
#[test]
fn actual_revoked_read_permission_on_noncurrent_favorite_refuses_resume_and_save() {
    use std::os::unix::fs::PermissionsExt;
    struct RestoreMode(PathBuf, fs::Permissions);
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            fs::set_permissions(&self.0, self.1.clone()).unwrap();
        }
    }
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (_, b) = nested(&cat);
    // The inaccessible favorite is not the selected/current folder; a valid
    // root and current page alone cannot justify replaying its old rights.
    let p = pane(vec![None], 0, vec![b]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p.clone()),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    let target = root.join("album-privé/inner-private");
    let mode = fs::metadata(&target).unwrap().permissions();
    let restore = RestoreMode(target.clone(), mode);
    fs::set_permissions(&target, fs::Permissions::from_mode(0)).unwrap();
    if fs::read_dir(&target).is_ok() {
        eprintln!("PERMISSION_DENIAL_NOT_REPRODUCIBLE (privileged runner)");
        return;
    }
    eprintln!("PERMISSION_DENIAL_REPRODUCED");
    let save_refused = store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p),
        )
        .is_err();
    let restore_refused = store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision,
        )
        .is_err();
    drop(restore);
    assert!(
        save_refused,
        "directory metadata handle is not proof of listing permission"
    );
    assert!(restore_refused, "permission was revoked after save");
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
}

#[test]
fn full_history_and_favorites_roundtrip_in_independent_process() {
    const CHILD: &str = "DF_P11_RESUME_FULL_CHILD_FIXTURE";
    if let Some(value) = std::env::var_os(CHILD) {
        let fixture = PathBuf::from(value);
        assert_eq!(fixture.parent(), Some(std::env::temp_dir().as_path()));
        assert!(fixture
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("df-resume-"));
        assert!(fs::symlink_metadata(&fixture).unwrap().is_dir());
        let root = fixture.join("private-root-witness");
        let app = fixture.join("app");
        let store = ResumeStore::default();
        let owner = NativeFileForgeState::default();
        let resume_file = app.join(RESUME_FILE);
        let saved_bytes = fs::read(&resume_file).unwrap();
        let confirm = |summary: &SessionPreview| {
            assert_eq!(summary.history_entries, vec![4, 1, 1, 2]);
            assert_eq!(summary.favorite_entries, vec![2, 0, 0, 1]);
            true
        };

        // Only the synthetic directory moves. The restart still has the
        // saved workspace, but its previously selected root is unavailable.
        let parked = fixture.join("temporarily-unavailable-fixture");
        fs::rename(&root, &parked).unwrap();
        let failed = owner.resume_with_confirmation(&store, &app, confirm, || {
            assert!(!root.exists());
            Ok(Some(root.clone()))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read(&resume_file).unwrap(), saved_bytes);
        assert!(
            owner
                .preview_workspace_session(&store, &app)
                .unwrap()
                .is_some(),
            "failed resume must release the selection and leave no open catalogue"
        );
        println!("DF_FULL_SESSION_CHILD_ABSENT_REFUSED");

        fs::rename(&parked, &root).unwrap();
        let restored = owner
            .resume_with_confirmation(&store, &app, confirm, || Ok(Some(root.clone())))
            .unwrap()
            .unwrap();
        let first = &restored.tab_sessions[0];
        assert_eq!(first.cursor, 1);
        let a = first.history[1].clone().unwrap();
        let b = first.history[2].clone().unwrap();
        assert_eq!(
            first.history,
            vec![None, Some(a.clone()), Some(b.clone()), Some(a.clone())]
        );
        assert_eq!(first.favorites, vec![b.clone(), a.clone()]);
        assert_eq!(restored.tabs[0], Some(a.clone()));
        let right = restored.right_session.as_ref().unwrap();
        assert_eq!(right.history, vec![Some(b.clone()), None]);
        assert_eq!(right.cursor, 0);
        assert_eq!(right.favorites, vec![a]);
        assert_eq!(owner.inspect(b.clone()).unwrap().label, "inner-private");
        let page = owner
            .list(PageRequest {
                root_id: restored.root_id.clone(),
                parent: Some(b),
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(page.total, 1);
        assert!(page.items[0].display_path.ends_with("sentinel-private.txt"));
        assert_eq!(page.items[0].entry_ref.root_id, restored.root_id);
        assert_eq!(fs::read(&resume_file).unwrap(), saved_bytes);
        owner.close(restored.root_id).unwrap();
        println!("DF_FULL_SESSION_CHILD_VERIFIED");
        return;
    }
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let first = pane(
        vec![None, Some(a.clone()), Some(b.clone()), Some(a.clone())],
        1,
        vec![b.clone(), a.clone()],
    );
    let right = pane(vec![Some(b), None], 0, vec![a]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[
                first,
                pane(vec![None], 0, vec![]),
                pane(vec![None], 0, vec![]),
            ],
            Some(right),
        )
        .unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    drop(cat);
    drop(store);
    let result=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","fileforge_session::resume::tests::full_history_and_favorites_roundtrip_in_independent_process","--nocapture"]).env(CHILD,&f.0).output().unwrap();
    assert!(
        result.status.success(),
        "child restart failed: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains("DF_FULL_SESSION_CHILD_ABSENT_REFUSED"));
    assert!(stdout.contains("DF_FULL_SESSION_CHILD_VERIFIED"));
    print!("{stdout}");
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
}

#[test]
fn global_digest_limit_preserves_previous_document_and_clear_invalidates_preview() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let chains = MAX_DIGESTS / MAX_RESUME_DEPTH + 1;
    for i in 0..chains {
        let mut path = root.join(format!("lane-{i:02}"));
        for depth in 1..MAX_RESUME_DEPTH {
            path = path.join(format!("depth-{depth}"));
        }
        fs::create_dir_all(path).unwrap();
    }
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let mut pointers = Vec::new();
    for i in 0..chains {
        let mut parent = Some(get(&cat, None, &format!("lane-{i:02}")));
        for depth in 1..MAX_RESUME_DEPTH {
            parent = Some(get(&cat, parent, &format!("depth-{depth}")));
        }
        pointers.push(parent.unwrap());
    }
    let valid = pane(
        pointers[..chains - 1].iter().cloned().map(Some).collect(),
        0,
        vec![],
    );
    let empty = pane(vec![None], 0, vec![]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[valid, empty.clone(), empty.clone()],
            Some(empty.clone()),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    let excessive = pane(pointers.into_iter().map(Some).collect(), 0, vec![]);
    assert!(store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[excessive, empty.clone(), empty.clone()],
            Some(empty)
        )
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision
        )
        .unwrap()
        .is_some());
    store.clear(&app).unwrap();
    assert!(store.preview_workspace(&app).unwrap().is_none());
    assert!(store
        .restore_workspace(
            &app,
            NativeCatalog::from_selected_root(&root).unwrap(),
            &preview.revision
        )
        .is_err());
}

#[test]
fn native_owner_preview_and_clear_are_closed_root_only_and_cancel_safe() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let state = NativeFileForgeState::default();
    assert!(state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .is_none());
    assert!(!app.exists());
    let selected = state
        .begin_selection()
        .unwrap()
        .finish(&root, None, &NativeScanState::default())
        .unwrap();
    let p = PaneSession {
        history: vec![None],
        cursor: 0,
        favorites: vec![],
    };
    state
        .save_workspace_session(
            &store,
            &app,
            &selected.root_id,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p),
        )
        .unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    assert!(state.preview_workspace_session(&store, &app).is_err());
    assert!(state.clear_workspace_session(&store, &app).is_err());
    state.close(selected.root_id).unwrap();
    let preview = state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let pending = state.begin_resume_selection(&preview).unwrap();
    assert!(state.preview_workspace_session(&store, &app).is_err());
    assert!(state.clear_workspace_session(&store, &app).is_err());
    drop(pending); // the trusted picker cancelled before any root or DB action
    assert!(state.begin_resume_selection(&preview).is_err());
    assert_eq!(
        state
            .preview_workspace_session(&store, &app)
            .unwrap()
            .unwrap()
            .summary(),
        preview.summary()
    );
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
    state.clear_workspace_session(&store, &app).unwrap();
    assert!(state
        .preview_workspace_session(&store, &app)
        .unwrap()
        .is_none());
    assert!(state.begin_resume_selection(&preview).is_err());
}

#[test]
fn native_resume_preview_is_owner_bound_one_shot_and_invalidated_by_new_selection_or_external_write(
) {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let owner = NativeFileForgeState::default();
    let foreign = NativeFileForgeState::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (a, b) = nested(&cat);
    let p = pane(vec![None, Some(a.clone()), Some(b.clone())], 1, vec![b, a]);
    let save = |pane: PaneSession<EntryRef>| {
        store
            .save_workspace(
                &app,
                &cat,
                layout(),
                &[pane.clone(), pane.clone(), pane.clone()],
                Some(pane),
            )
            .unwrap();
    };
    save(p.clone());
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    let old = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    assert_eq!(old.summary(), fresh.summary()); // identical document, different preview generation
    assert!(owner.begin_resume_selection(&old).is_err());
    assert!(owner.begin_resume_selection(&fresh).is_err()); // stale attempt consumed pending state
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let other = foreign
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    assert!(foreign.begin_resume_selection(&fresh).is_err());
    assert!(foreign.begin_resume_selection(&other).is_err());
    // An ordinary selection (even a cancellation) invalidates the preview.
    drop(owner.begin_selection().unwrap());
    assert!(owner.begin_resume_selection(&fresh).is_err());
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let selected = owner
        .begin_selection()
        .unwrap()
        .finish(&root, None, &NativeScanState::default())
        .unwrap();
    owner.close(selected.root_id).unwrap();
    assert!(owner.begin_resume_selection(&fresh).is_err());
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let picker = owner.begin_resume_selection(&fresh.clone()).unwrap();
    assert!(owner.begin_selection().is_err());
    assert!(owner.begin_resume_selection(&fresh).is_err());
    drop(picker); // cancellation consumes only the witness, no DB writes
    assert!(owner.begin_resume_selection(&fresh).is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let picker = owner.begin_resume_selection(&fresh).unwrap();
    let mut changed = p.clone();
    changed.cursor = 2;
    save(changed); // DB changed outside owner while the trusted picker is pending
    let changed_bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    assert!(picker.finish_resume(&root).is_err());
    assert!(owner.begin_resume_selection(&fresh).is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), changed_bytes);
    let fresh = owner
        .preview_workspace_session(&store, &app)
        .unwrap()
        .unwrap();
    let resumed = owner
        .begin_resume_selection(&fresh)
        .unwrap()
        .finish_resume(&root)
        .unwrap();
    assert_eq!(resumed.tab_sessions[0].cursor, 2);
    assert_eq!(resumed.tab_sessions[0].favorites.len(), 2);
    for favorite in &resumed.tab_sessions[0].favorites {
        assert_eq!(favorite.root_id, resumed.root_id);
        assert!(owner.inspect(favorite.clone()).is_ok());
    }
    owner.close(resumed.root_id).unwrap();
    assert!(owner.begin_resume_selection(&fresh).is_err());
}

#[cfg(unix)]
#[test]
fn actual_ancestor_list_permission_is_required_even_if_leaf_remains_readable() {
    use std::os::unix::fs::PermissionsExt;
    struct RestoreMode(PathBuf, fs::Permissions);
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            fs::set_permissions(&self.0, self.1.clone()).unwrap();
        }
    }
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let cat = NativeCatalog::from_selected_root(&root).unwrap();
    let (_, b) = nested(&cat);
    let p = pane(vec![Some(b.clone())], 0, vec![b]);
    store
        .save_workspace(
            &app,
            &cat,
            layout(),
            &[p.clone(), p.clone(), p.clone()],
            Some(p.clone()),
        )
        .unwrap();
    let preview = store.preview_workspace(&app).unwrap().unwrap();
    let bytes = fs::read(app.join(RESUME_FILE)).unwrap();
    let leaf = root.join("album-privé/inner-private");
    for (target, label) in [
        (root.join("album-privé"), "ancestor"),
        (root.clone(), "root"),
    ] {
        let mode = fs::metadata(&target).unwrap().permissions();
        let restore = RestoreMode(target.clone(), mode);
        fs::set_permissions(&target, fs::Permissions::from_mode(0o100)).unwrap();
        if fs::read_dir(&target).is_ok() || fs::read_dir(&leaf).is_err() {
            eprintln!("ANCESTOR_PERMISSION_CONDITION_NOT_REPRODUCIBLE ({label})");
            return;
        }
        eprintln!("ANCESTOR_PERMISSION_DENIAL_REPRODUCED ({label})");
        // Unlike the leaf, this ancestor cannot be enumerated to reconstruct
        // the saved comparison chain after a new selection/restart.
        let save_refused = store
            .save_workspace(
                &app,
                &cat,
                layout(),
                &[p.clone(), p.clone(), p.clone()],
                Some(p.clone()),
            )
            .is_err();
        let restore_refused = match NativeCatalog::from_selected_root(&root) {
            Ok(fresh) => store
                .restore_workspace(&app, fresh, &preview.revision)
                .is_err(),
            Err(_) => true,
        };
        drop(restore);
        assert!(
            save_refused,
            "{label}: readable leaf does not prove ancestors can be reconciled"
        );
        assert!(
            restore_refused,
            "{label}: restored state must reject revoked listing permission"
        );
        assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), bytes);
    }
}

#[test]
fn actual_resume_confirmation_entrypoint_cancellation_and_fresh_root() {
    let f = Fixture::new();
    let root = root(&f);
    let app = f.0.join("app");
    let store = ResumeStore::default();
    let owner = NativeFileForgeState::default();
    assert!(owner
        .resume_with_confirmation(
            &store,
            &app,
            |_| panic!("no session: consent must not be requested"),
            || panic!("no session: picker must not run"),
        )
        .unwrap()
        .is_none());

    let initial = owner
        .begin_selection()
        .unwrap()
        .finish(&root, None, &NativeScanState::default())
        .unwrap();
    let a = owner
        .list(PageRequest {
            root_id: initial.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 64,
        })
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.display_path.ends_with("album-privé"))
        .unwrap()
        .entry_ref;
    let pane = PaneSession {
        history: vec![None, Some(a.clone())],
        cursor: 1,
        favorites: vec![a.clone()],
    };
    owner
        .save_workspace_session(
            &store,
            &app,
            &initial.root_id,
            layout(),
            &[pane.clone(), pane.clone(), pane.clone()],
            Some(pane),
        )
        .unwrap();
    owner.close(initial.root_id.clone()).unwrap();
    let before = fs::read(app.join(RESUME_FILE)).unwrap();
    // A withdrawn consent never opens the chooser, grants a root, or writes.
    assert!(owner
        .resume_with_confirmation(
            &store,
            &app,
            |summary| {
                assert_eq!(summary.history_entries, vec![2; 4]);
                assert_eq!(summary.favorite_entries, vec![1; 4]);
                false
            },
            || panic!("declined consent: picker must not run"),
        )
        .unwrap()
        .is_none());
    assert!(owner
        .resume_with_confirmation(&store, &app, |_| true, || Ok(None))
        .unwrap()
        .is_none());
    let absent = f.0.join("absent");
    assert!(owner
        .resume_with_confirmation(&store, &app, |_| true, || Ok(Some(absent)))
        .is_err());
    assert!(owner
        .list(PageRequest {
            root_id: initial.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 1,
        })
        .is_err());
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    let resumed = owner
        .resume_with_confirmation(&store, &app, |_| true, || Ok(Some(root.clone())))
        .unwrap()
        .unwrap();
    assert_ne!(resumed.root_id, initial.root_id);
    assert_eq!(resumed.tab_sessions[0].cursor, 1);
    assert_eq!(
        resumed.tab_sessions[0].favorites[0].root_id,
        resumed.root_id
    );
    let wire = serde_json::to_string(&resumed).unwrap();
    assert!(!wire.contains("album-privé"));
    assert!(!wire.contains(&format!("\"{}\"", initial.root_id)));
    assert_eq!(fs::read(app.join(RESUME_FILE)).unwrap(), before);
    assert!(owner
        .list(PageRequest {
            root_id: resumed.root_id.clone(),
            parent: Some(a),
            offset: 0,
            limit: 1,
        })
        .is_err());
    owner.close(resumed.root_id).unwrap();
}
