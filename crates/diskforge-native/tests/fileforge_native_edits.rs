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

fn move_file(
    root: &str,
    entry: EntryReference,
    destination_parent: Option<EntryReference>,
    name: &str,
) -> NativeEditRequest {
    NativeEditRequest::MoveFile {
        root_id: root.into(),
        entry,
        destination_parent,
        name: name.into(),
    }
}

#[test]
fn move_rejects_paths_foreign_destination_and_unknown_approval() {
    let f = Fixture::new();
    fs::write(f.0.join("original.txt"), b"fixture").unwrap();
    let state = NativeFileForgeState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "original.txt");
    let other = Fixture::new();
    fs::create_dir(other.0.join("foreign")).unwrap();
    let other_state = NativeFileForgeState::default();
    let other_root = select(&other_state, &other);
    let foreign = row(&other_state, &other_root, "foreign");
    assert!(state
        .edit(
            move_file(&root, source.clone(), Some(foreign), "new.txt"),
            |_| panic!("foreign destination confirmed")
        )
        .is_err());
    assert!(state
        .edit(move_file(&root, source, None, "../outside"), |_| panic!(
            "path confirmed"
        ))
        .is_err());
    assert!(serde_json::from_str::<NativeEditRequest>(r#"{"kind":"move_file","root_id":"root-1","entry":{"root_id":"root-1","id":"entry-1"},"destination_parent":null,"name":"new.txt","confirmed":true}"#).is_err());
    assert_eq!(fs::read(f.0.join("original.txt")).unwrap(), b"fixture");
}

#[cfg(not(windows))]
#[test]
fn move_non_windows_refuses_before_confirmation() {
    let f = Fixture::new();
    fs::write(f.0.join("source.txt"), b"fixture").unwrap();
    fs::create_dir(f.0.join("target")).unwrap();
    let state = NativeFileForgeState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    let target = row(&state, &root, "target");
    assert!(state
        .edit(
            move_file(&root, source, Some(target), "source.txt"),
            |_| panic!("unsupported move confirmed")
        )
        .is_err());
    assert_eq!(fs::read(f.0.join("source.txt")).unwrap(), b"fixture");
    assert_eq!(fs::read_dir(f.0.join("target")).unwrap().count(), 0);
}

#[cfg(windows)]
#[test]
fn ntfs_move_regular_file_cancel_collision_then_apply() {
    let f = Fixture::new();
    let from = f.0.join("source.txt");
    let target = f.0.join("target");
    fs::write(&from, b"fixture").unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("exists.txt"), b"keep").unwrap();
    let state = NativeFileForgeState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    let dest = row(&state, &root, "target");
    assert!(state
        .edit(
            move_file(&root, source.clone(), None, "new.txt"),
            |_| panic!("same parent confirmed")
        )
        .is_err());
    assert!(state
        .edit(
            move_file(&root, source.clone(), Some(dest.clone()), "exists.txt"),
            |_| panic!("collision confirmed")
        )
        .is_err());
    assert!(state
        .edit(move_file(&root, dest.clone(), None, "newdir"), |_| panic!(
            "directory confirmed"
        ))
        .is_err());
    let cancelled = state
        .edit(
            move_file(&root, source.clone(), Some(dest.clone()), "source.txt"),
            |preview| {
                let text = preview.text();
                assert!(
                    text.contains("Déplacer exactement")
                        && text.contains("source.txt")
                        && text.contains("target")
                );
                false
            },
        )
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert_eq!(fs::read(&from).unwrap(), b"fixture");
    assert!(!target.join("source.txt").exists());
    let applied = state
        .edit(move_file(&root, source, Some(dest), "source.txt"), |_| true)
        .unwrap();
    // An OS sharing refusal must leave the fixture unchanged. Keep the
    // real-success assertion below: a safe refusal does not complete P11-020.
    if applied.status == "uncertain" {
        assert_eq!(fs::read(&from).unwrap(), b"fixture");
        assert!(!target.join("source.txt").exists());
        assert_eq!(fs::read(target.join("exists.txt")).unwrap(), b"keep");
        assert!(applied.selection_revoked);
        eprintln!("FileForge move refused safely: source intact, destination absent.");
    }
    assert_eq!(applied.status, "applied");
    assert!(applied.selection_revoked);
    assert!(!from.exists());
    assert_eq!(fs::read(target.join("source.txt")).unwrap(), b"fixture");
    assert_eq!(fs::read(target.join("exists.txt")).unwrap(), b"keep");
}

#[cfg(windows)]
#[test]
fn ntfs_move_stale_or_linked_source_and_stale_destination_refused() {
    let f = Fixture::new();
    fs::write(f.0.join("source.txt"), b"fixture").unwrap();
    fs::write(f.0.join("linked.txt"), b"linked").unwrap();
    fs::hard_link(f.0.join("linked.txt"), f.0.join("alias.txt")).unwrap();
    fs::create_dir(f.0.join("target")).unwrap();
    let state = NativeFileForgeState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    let linked = row(&state, &root, "linked.txt");
    let target = row(&state, &root, "target");
    assert!(state
        .edit(
            move_file(&root, linked, Some(target.clone()), "new.txt"),
            |_| panic!("hardlink confirmed")
        )
        .is_err());
    fs::rename(f.0.join("target"), f.0.join("original-target")).unwrap();
    fs::create_dir(f.0.join("target")).unwrap();
    assert!(state
        .edit(
            move_file(&root, source.clone(), Some(target), "new.txt"),
            |_| panic!("stale destination confirmed")
        )
        .is_err());
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    let target = row(&state, &root, "target");
    fs::rename(f.0.join("source.txt"), f.0.join("original-source.txt")).unwrap();
    fs::write(f.0.join("source.txt"), b"new").unwrap();
    assert!(state
        .edit(
            move_file(&root, source, Some(target), "new.txt"),
            |_| panic!("stale source confirmed")
        )
        .is_err());
    assert_eq!(
        fs::read(f.0.join("original-source.txt")).unwrap(),
        b"fixture"
    );
    assert_eq!(fs::read(f.0.join("source.txt")).unwrap(), b"new");
    assert_eq!(fs::read(f.0.join("alias.txt")).unwrap(), b"linked");
    assert!(!f.0.join("target/new.txt").exists());
}

#[cfg(windows)]
#[test]
fn ntfs_move_busy_readonly_or_late_collision_refused() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new();
    let src = f.0.join("source.txt");
    let dst = f.0.join("target");
    fs::write(&src, b"fixture").unwrap();
    fs::create_dir(&dst).unwrap();
    let state = NativeFileForgeState::default();
    let root = select(&state, &f);
    let source = row(&state, &root, "source.txt");
    let target = row(&state, &root, "target");
    let writer = fs::OpenOptions::new()
        .write(true)
        .share_mode(0)
        .open(&src)
        .unwrap();
    assert!(state
        .edit(
            move_file(&root, source.clone(), Some(target.clone()), "new.txt"),
            |_| panic!("busy source confirmed")
        )
        .is_err());
    drop(writer);
    let mut permissions = fs::metadata(&src).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&src, permissions.clone()).unwrap();
    let refused = state.edit(
        move_file(&root, source.clone(), Some(target.clone()), "new.txt"),
        |_| panic!("readonly source confirmed"),
    );
    permissions.set_readonly(false);
    fs::set_permissions(&src, permissions).unwrap();
    assert!(refused.is_err());
    // If the destination allows another creator during confirmation, refuse
    // the new collision. Otherwise the directory lock already blocked it.
    let mut created = false;
    let result = state.edit(move_file(&root, source, Some(target), "new.txt"), |_| {
        created = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dst.join("new.txt"))
            .is_ok();
        created
    });
    if created {
        assert!(result.is_err() || result.unwrap().status == "uncertain");
        assert_eq!(fs::read(dst.join("new.txt")).unwrap(), b"");
    } else {
        assert_eq!(result.unwrap().status, "cancelled");
    }
    assert_eq!(fs::read(&src).unwrap(), b"fixture");
}
