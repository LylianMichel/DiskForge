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
            .edit(create(&root, name), |_| panic!("forbidden name confirmed"))
            .is_err());
    }
    assert!(state
        .edit(create("unknown", "safe"), |_| panic!(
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
    let root = select(&state, &f);
    let source = row(&state, &root, "original.txt");
    assert!(state
        .edit(create(&root, "new"), |_| panic!(
            "unavailable platform confirmed"
        ))
        .is_err());
    assert!(state
        .edit(rename(&root, source, "new.txt"), |_| panic!(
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
    let root = select(&state, &f);
    let cancel = state
        .edit(create(&root, "cancelled"), |preview| {
            assert!(preview.text().contains("cancelled"));
            false
        })
        .unwrap();
    assert_eq!(cancel.status, "cancelled");
    assert!(!f.0.join("cancelled").exists());
    assert!(!cancel.selection_revoked);
    let created = state
        .edit(create(&root, "créé"), |preview| {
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
        .edit(rename(&root, source.clone(), "ORIGINAL.txt"), |_| panic!(
            "case-only confirmed"
        ))
        .is_err());
    fs::write(f.0.join("exists.txt"), b"keep").unwrap();
    assert!(state
        .edit(rename(&root, source.clone(), "exists.txt"), |_| panic!(
            "collision confirmed"
        ))
        .is_err());
    let renamed = state
        .edit(rename(&root, source, "renommé.txt"), |preview| {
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
    let foreign_root = select(&state, &other);
    let foreign = row(&state, &foreign_root, "source.txt");
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    assert!(state
        .edit(rename(&root, foreign, "new.txt"), |_| panic!(
            "foreign reference confirmed"
        ))
        .is_err());
    fs::rename(f.0.join("source.txt"), f.0.join("original-kept.txt")).unwrap();
    fs::write(f.0.join("source.txt"), b"new").unwrap();
    assert!(state
        .edit(rename(&root, source, "new.txt"), |_| panic!(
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
    let root = select(&state, &f);
    let parent = row(&state, &root, "parent");
    let created = state
        .edit(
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
        .edit(rename(&root, parent.clone(), "new"), |_| {
            assert!(fs::rename(f.0.join("parent"), f.0.join("competing")).is_err());
            false
        })
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert!(f.0.join("parent").is_dir());
    let renamed = state.edit(rename(&root, parent, "new"), |_| true).unwrap();
    assert_eq!(renamed.status, "applied");
    assert!(f.0.join("new").join("child").is_dir());
    assert_eq!(fs::read(f.0.join("new").join("kept.txt")).unwrap(), b"keep");
    assert!(!f.0.join("parent").exists());
}
