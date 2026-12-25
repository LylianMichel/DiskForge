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
    assert_eq!(doc.tabs[1].len(), 2);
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
    assert!(state
        .begin_selection()
        .unwrap()
        .finish_resume(&root, &store, &app)
        .is_err());
    state.close(first.root_id.clone()).unwrap();
    let wrong = f.0.join("wrong");
    fs::create_dir(&wrong).unwrap();
    assert!(state
        .begin_selection()
        .unwrap()
        .finish_resume(&wrong, &store, &app)
        .is_err());
    assert!(state
        .list(PageRequest {
            root_id: first.root_id.clone(),
            parent: None,
            offset: 0,
            limit: 1
        })
        .is_err());
    let resumed = state
        .begin_selection()
        .unwrap()
        .finish_resume(&root, &store, &app)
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
