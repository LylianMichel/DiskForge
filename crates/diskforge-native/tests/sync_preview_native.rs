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

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn version_history_uses_actual_manifests_persists_and_preserves_absence() {
    use diskforge_native::transfer::directory_compare::{
        prepare_local_sync_preview, NativeDirectoryComparisonState,
    };
    let src = Fixture::new();
    let dst = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    std::fs::write(src.0.join("a.txt"), b"abc").unwrap();
    let state = NativeDirectoryComparisonState::default();
    let observe = || {
        state
            .begin()
            .unwrap()
            .record_sync(
                prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap(),
                &db,
            )
            .unwrap()
            .history
            .unwrap()
    };
    let first = observe();
    assert_eq!(
        (
            first.revision,
            first.new_versions,
            first.unchanged,
            first.absent,
            first.history_count
        ),
        (1, 1, 0, 0, 1)
    );
    let second = observe();
    assert_eq!(
        (
            second.revision,
            second.new_versions,
            second.unchanged,
            second.history_count
        ),
        (2, 0, 1, 1)
    );
    std::fs::write(
        src.0.join("a.txt"),
        b"fixture-pseudonymization-sentinel-29da64a8",
    )
    .unwrap();
    assert_eq!(observe().history_count, 2);
    std::fs::rename(src.0.join("a.txt"), src.0.join("b.txt")).unwrap();
    let rename = observe();
    assert_eq!(
        (rename.new_versions, rename.absent, rename.history_count),
        (1, 1, 3)
    );
    let fresh = NativeDirectoryComparisonState::default();
    let after = fresh
        .begin()
        .unwrap()
        .record_sync(
            prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap(),
            &db,
        )
        .unwrap()
        .history
        .unwrap();
    assert_eq!(
        (after.revision, after.unchanged, after.history_count),
        (5, 1, 3)
    );
    assert_eq!(
        std::fs::read(src.0.join("b.txt")).unwrap(),
        b"fixture-pseudonymization-sentinel-29da64a8"
    );
    let bytes = std::fs::read(&db).unwrap();
    assert!(!bytes.windows(5).any(|w| w == b"b.txt"));
    assert!(!bytes
        .windows(b"fixture-pseudonymization-sentinel-29da64a8".len())
        .any(|w| w == b"fixture-pseudonymization-sentinel-29da64a8"));
    let permit = fresh.begin().unwrap();
    fresh.cancel().unwrap();
    assert!(permit
        .record_sync(
            prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap(),
            &db
        )
        .is_err());
    let last = observe();
    assert_eq!(last.revision, 6);
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn version_history_invalid_store_refused_and_explicit_purge_keeps_files() {
    let source = Fixture::new();
    let destination = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    fs::write(source.0.join("keep.txt"), b"keep").unwrap();
    let state = NativeDirectoryComparisonState::default();
    let observe = || {
        state.begin().unwrap().record_sync(
            prepare_local_sync_preview(source.0.clone(), destination.0.clone()).unwrap(),
            &db,
        )
    };
    observe().unwrap();
    diskforge_native::transfer::sync_versions::clear(&db).unwrap();
    assert_eq!(observe().unwrap().history.unwrap().revision, 1);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.pragma_update(None, "user_version", 999).unwrap();
    drop(conn);
    assert!(observe().is_err());
    assert!(diskforge_native::transfer::sync_versions::clear(&db).is_err());
    assert_eq!(fs::read(source.0.join("keep.txt")).unwrap(), b"keep");
}
