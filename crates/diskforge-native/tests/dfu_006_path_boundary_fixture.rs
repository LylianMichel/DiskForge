//! Opt-in selected-folder boundary recipe. Never point at user data.
#![cfg(any(windows, unix))]

use diskforge_domain::{
    fileforge::{EntryRef, FileCatalog, FileError, ListRequest},
    EntryKind,
};
use diskforge_native::fileforge::NativeCatalog;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

fn fixture_root() -> PathBuf {
    let root =
        PathBuf::from(std::env::var_os("DISKFORGE_BOUNDARY_FIXTURE").expect("explicit fixture"));
    assert!(root.is_absolute());
    let name = root.file_name().unwrap().to_str().unwrap();
    let suffix = name
        .strip_prefix("diskforge-boundary-")
        .expect("fixture name");
    assert_eq!(suffix.len(), 32);
    assert!(suffix.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        root,
        std::env::temp_dir(),
        "dedicated process temp required"
    );
    #[cfg(windows)]
    {
        // New-Item -Path takes wildcard syntax on some PowerShell providers.
        // Refuse ambiguous components before any fixture generation.
        for component in root.components() {
            if let std::path::Component::Normal(name) = component {
                assert!(!name.to_str().unwrap().contains(['[', ']', '*', '?']));
            }
        }
        for key in ["TMP", "TEMP"] {
            assert_eq!(Some(root.clone()), std::env::var_os(key).map(PathBuf::from));
        }
    }
    let meta = fs::symlink_metadata(&root).unwrap();
    assert!(meta.is_dir() && !meta.file_type().is_symlink());
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        assert_eq!(meta.file_attributes() & 0x400, 0, "reparse root");
    }
    // Real native preflight, including local NTFS on Windows, before writes.
    let preflight = NativeCatalog::from_selected_root(&root).unwrap();
    assert_eq!(
        list(&preflight, None).unwrap().total,
        0,
        "fixture not empty"
    );
    drop(preflight);
    root
}

fn write_new(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
}

fn list(
    catalog: &NativeCatalog,
    parent: Option<EntryRef>,
) -> Result<diskforge_domain::fileforge::ListPage, FileError> {
    catalog.list(&ListRequest::new(catalog.root_id().clone(), parent, 0, 20).unwrap())
}

#[cfg(windows)]
fn make_link(link: &Path, target: &Path) {
    use std::{os::windows::fs::MetadataExt, process::Command};
    // Same construction as scanner's real junction test; no user path or code
    // interpolation, no symlink privilege/developer-mode requirement, no elevation.
    let link_arg = link.to_str().unwrap();
    let target_arg = target.to_str().unwrap();
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:DF_LINK -Target $env:DF_TARGET | Out-Null"])
        .env("DF_LINK", link_arg.strip_prefix(r"\\?\").unwrap_or(link_arg))
        .env("DF_TARGET", target_arg.strip_prefix(r"\\?\").unwrap_or(target_arg))
        .output().unwrap();
    assert!(
        result.status.success(),
        "junction creation failed (exit {:?})",
        result.status.code()
    );
    assert_eq!(
        fs::symlink_metadata(link).unwrap().file_attributes() & 0x410,
        0x410
    );
}

#[cfg(unix)]
fn make_link(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
    assert!(fs::symlink_metadata(link).unwrap().file_type().is_symlink());
}

#[cfg(windows)]
fn remove_link(link: &Path) {
    use std::os::windows::fs::MetadataExt;
    assert_eq!(
        fs::symlink_metadata(link).unwrap().file_attributes() & 0x410,
        0x410
    );
    fs::remove_dir(link).unwrap(); // junction itself, NEVER recursive
}

#[cfg(unix)]
fn remove_link(link: &Path) {
    assert!(fs::symlink_metadata(link).unwrap().file_type().is_symlink());
    fs::remove_file(link).unwrap();
}

#[test]
#[ignore = "requires explicitly created empty dedicated local fixture as process temp; no personal/system data"]
fn selected_folder_reparse_and_stale_binding() {
    let root = fixture_root();
    let selected = root.join("selected");
    let witness = root.join("outside-selected");
    let child = selected.join("child");
    let retained = selected.join("retained");
    let link = selected.join("junction");
    let sentinel = witness.join("synthetic.txt");
    for dir in [&selected, &witness, &child] {
        fs::create_dir(dir).unwrap();
    }
    write_new(&sentinel, b"outside-selected synthetic sentinel");
    make_link(&link, &witness);

    let catalog = NativeCatalog::from_selected_root(&selected).unwrap();
    let page = list(&catalog, None).unwrap();
    assert_eq!(page.total, 2);
    let child_item = page
        .items
        .iter()
        .find(|i| Path::new(i.display_path()).file_name().unwrap() == "child")
        .unwrap();
    let link_item = page
        .items
        .iter()
        .find(|i| Path::new(i.display_path()).file_name().unwrap() == "junction")
        .unwrap();
    let child_ref = child_item.entry_ref().clone();
    assert_eq!(child_item.kind(), EntryKind::Directory);
    assert_eq!(list(&catalog, Some(child_ref.clone())).unwrap().total, 0);
    assert!(matches!(
        link_item.kind(),
        EntryKind::Symlink | EntryKind::Unknown
    ));
    assert_eq!(link_item.size_bytes(), None);
    assert!(matches!(
        list(&catalog, Some(link_item.entry_ref().clone())),
        Err(FileError::NotDirectory)
    ));
    assert!(NativeCatalog::from_selected_root(&link).is_err());
    assert!(NativeCatalog::from_selected_root(&link.join("synthetic.txt")).is_err());
    // Raw traversal would stay within the fixture even if a policy regressed.
    assert!(
        NativeCatalog::from_selected_root(&selected.join("..").join("outside-selected")).is_err()
    );
    assert!(NativeCatalog::from_selected_root(&selected.join("absent")).is_err());
    let outside = NativeCatalog::from_selected_root(&witness).unwrap();
    assert!(matches!(
        outside.metadata(&child_ref),
        Err(FileError::OutsideRoot)
    ));
    drop(outside);
    eprintln!("FIXTURE_BOUNDARY_LINK_AND_ESCAPE_PASS");

    // Deterministic replacement BETWEEN observation and re-use, not a claim of
    // adversarial thread scheduling or complete TOCTOU proof.
    fs::rename(&child, &retained).unwrap();
    make_link(&child, &witness);
    assert!(list(&catalog, Some(child_ref.clone())).is_err());
    assert!(catalog.metadata(&child_ref).is_err());
    eprintln!("FIXTURE_BOUNDARY_REPARSE_REPLACEMENT_PASS");
    remove_link(&child);
    assert!(list(&catalog, Some(child_ref.clone())).is_err());
    fs::create_dir(&child).unwrap();
    assert!(matches!(
        list(&catalog, Some(child_ref)),
        Err(FileError::Unavailable)
    ));
    eprintln!("FIXTURE_BOUNDARY_CHILD_MISSING_AND_REPLACED_PASS");
    drop(catalog);

    // Separate selected-root binding test. Windows may legitimately deny
    // renaming the selected root while its native catalogue handle is held.
    // Only the exact sharing violation is acceptable, and only after proving
    // that the selected binding remained intact and usable.
    let root_catalog = NativeCatalog::from_selected_root(&selected).unwrap();
    let before = list(&root_catalog, None).unwrap();
    assert_eq!(before.total, 3);
    let old_ref = before
        .items
        .iter()
        .find(|item| Path::new(item.display_path()).file_name().unwrap() == "retained")
        .unwrap()
        .entry_ref()
        .clone();
    assert_eq!(list(&root_catalog, Some(old_ref.clone())).unwrap().total, 0);
    let old_root_id = root_catalog.root_id().clone();
    let original = root.join("original-selected");
    match fs::rename(&selected, &original) {
        Ok(()) => {
            assert_eq!(
                fs::symlink_metadata(&selected).unwrap_err().kind(),
                std::io::ErrorKind::NotFound
            );
            assert!(list(&root_catalog, None).is_err());
            fs::create_dir(&selected).unwrap();
            assert!(list(&root_catalog, None).is_err());
            drop(root_catalog);
            eprintln!("FIXTURE_BOUNDARY_ROOT_MISSING_AND_REPLACED_PASS");
        }
        Err(error) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                assert_eq!(
                    error.raw_os_error(),
                    Some(32),
                    "unexpected Windows root rename failure"
                );
                let metadata = fs::symlink_metadata(&selected).unwrap();
                assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
                assert_eq!(metadata.file_attributes() & 0x400, 0);
                assert_eq!(
                    fs::symlink_metadata(&original).unwrap_err().kind(),
                    std::io::ErrorKind::NotFound
                );
                // The native list revalidates the root identity. The old
                // observed child remains valid under precisely this binding.
                assert_eq!(list(&root_catalog, None).unwrap(), before);
                assert_eq!(
                    root_catalog.metadata(&old_ref).unwrap().kind(),
                    EntryKind::Directory
                );
                assert_eq!(list(&root_catalog, Some(old_ref.clone())).unwrap().total, 0);
                drop(root_catalog);
                // Only after releasing the handle can the fixture be renamed.
                fs::rename(&selected, &original).unwrap();
                assert_eq!(
                    fs::symlink_metadata(&selected).unwrap_err().kind(),
                    std::io::ErrorKind::NotFound
                );
                fs::create_dir(&selected).unwrap();
                eprintln!("WINDOWS_ROOT_RENAME_BLOCKED_SHARE32");
            }
            #[cfg(not(windows))]
            panic!("unexpected root rename failure: {:?}", error.kind());
        }
    }
    // Both branches now have a genuinely new, explicitly selected empty
    // directory at the original name. No old catalogue reference is accepted.
    let fresh = NativeCatalog::from_selected_root(&selected).unwrap();
    assert_ne!(fresh.root_id(), &old_root_id);
    assert_eq!(list(&fresh, None).unwrap().total, 0);
    assert!(matches!(
        fresh.metadata(&old_ref),
        Err(FileError::OutsideRoot)
    ));
    assert!(matches!(
        fresh.list(&ListRequest::new(old_root_id, None, 0, 20).unwrap()),
        Err(FileError::OutsideRoot)
    ));
    assert!(matches!(
        ListRequest::new(fresh.root_id().clone(), Some(old_ref), 0, 20),
        Err(FileError::OutsideRoot)
    ));
    drop(fresh);
    eprintln!("FIXTURE_BOUNDARY_FRESH_ROOT_REJECTS_OLD_REFERENCE_PASS");

    // Explicit, nonrecursive cleanup only after all assertions. A failure
    // leaves evidence for inspection. Target never leaves this dedicated root.
    assert_eq!(
        fs::read(&sentinel).unwrap(),
        b"outside-selected synthetic sentinel"
    );
    remove_link(&original.join("junction"));
    fs::remove_dir(original.join("retained")).unwrap();
    fs::remove_dir(original.join("child")).unwrap();
    fs::remove_dir(&original).unwrap();
    fs::remove_dir(&selected).unwrap();
    fs::remove_file(&sentinel).unwrap();
    fs::remove_dir(&witness).unwrap();
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    eprintln!("FIXTURE_BOUNDARY_EMPTY_AFTER_TEST");
}
