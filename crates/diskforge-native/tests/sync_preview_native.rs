use diskforge_native::transfer::{
    directory_compare::{prepare_local_sync_preview, NativeDirectoryComparisonState},
    sync_preview::DifferenceKind,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let id = ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("df-sync-preview-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn real_manifests_report_changes_without_effect() {
    let source = Fixture::new();
    let destination = Fixture::new();
    fs::write(source.0.join("equal.txt"), b"abc").unwrap();
    fs::write(destination.0.join("equal.txt"), b"abc").unwrap();
    fs::write(source.0.join("changed.txt"), b"abc").unwrap();
    fs::write(destination.0.join("changed.txt"), b"xyz").unwrap();
    fs::create_dir(source.0.join("empty")).unwrap();
    fs::write(destination.0.join("old.txt"), b"keep").unwrap();
    fs::create_dir(source.0.join("type")).unwrap();
    fs::write(destination.0.join("type"), b"keep").unwrap();
    fs::write(source.0.join("Case.txt"), b"s").unwrap();
    fs::write(destination.0.join("case.txt"), b"d").unwrap();
    let plan = prepare_local_sync_preview(source.0.clone(), destination.0.clone()).unwrap();
    assert!(plan.sync_preview_text().contains("aucun transfert"));
    let state = NativeDirectoryComparisonState::default();
    let report = state.begin().unwrap().preview_sync(plan).unwrap();
    assert_eq!(
        (
            report.equal,
            report.source_only,
            report.destination_only,
            report.different,
            report.conflicts
        ),
        (1, 1, 1, 1, 2)
    );
    assert_eq!((report.source_entries, report.destination_entries), (5, 5));
    assert_eq!(report.preview.len(), 5);
    assert!(report
        .preview
        .iter()
        .any(|r| r.kind == DifferenceKind::CaseConflict));
    assert!(report
        .preview
        .iter()
        .any(|r| r.kind == DifferenceKind::TypeConflict));
    assert_eq!(fs::read(destination.0.join("changed.txt")).unwrap(), b"xyz");
    assert_eq!(fs::read(source.0.join("changed.txt")).unwrap(), b"abc");
    assert_eq!(fs::read(destination.0.join("old.txt")).unwrap(), b"keep");
    assert!(!destination.0.join("empty").exists());
    assert!(state.begin().is_ok());
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn same_nested_and_cancelled_are_refused() {
    let source = Fixture::new();
    let destination = Fixture::new();
    let nested = source.0.join("nested");
    fs::create_dir(&nested).unwrap();
    assert!(prepare_local_sync_preview(source.0.clone(), source.0.clone()).is_err());
    assert!(prepare_local_sync_preview(source.0.clone(), nested.clone()).is_err());
    assert!(prepare_local_sync_preview(nested, source.0.clone()).is_err());
    let state = NativeDirectoryComparisonState::default();
    let permit = state.begin().unwrap();
    assert!(state.begin().is_err());
    state.cancel().unwrap();
    let plan = prepare_local_sync_preview(source.0.clone(), destination.0.clone()).unwrap();
    assert!(permit.preview_sync(plan).is_err());
    assert_eq!(fs::read_dir(&destination.0).unwrap().count(), 0);
    assert!(state.begin().is_ok());
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn result_is_bounded_and_one_sided_files_are_not_copied() {
    let source = Fixture::new();
    let destination = Fixture::new();
    for i in 0..105 {
        fs::write(source.0.join(format!("file-{i:03}.txt")), b"one").unwrap();
    }
    let report = NativeDirectoryComparisonState::default()
        .begin()
        .unwrap()
        .preview_sync(prepare_local_sync_preview(source.0.clone(), destination.0.clone()).unwrap())
        .unwrap();
    assert_eq!(report.source_only, 105);
    assert_eq!(report.preview.len(), 100);
    assert!(report.preview_truncated);
    assert_eq!(fs::read_dir(&destination.0).unwrap().count(), 0);
}

#[test]
#[cfg(target_os = "linux")]
fn symlinks_are_refused_without_partial_preview() {
    let source = Fixture::new();
    let destination = Fixture::new();
    std::os::unix::fs::symlink(&destination.0, source.0.join("link")).unwrap();
    assert!(prepare_local_sync_preview(source.0.join("link"), destination.0.clone()).is_err());
    let plan = prepare_local_sync_preview(source.0.clone(), destination.0.clone()).unwrap();
    assert!(NativeDirectoryComparisonState::default()
        .begin()
        .unwrap()
        .preview_sync(plan)
        .is_err());
}
