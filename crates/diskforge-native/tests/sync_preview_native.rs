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

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn conflicts_use_latest_common_observation_even_after_divergent_recording() {
    use diskforge_native::transfer::sync_conflicts::ConflictKind;
    let a = Fixture::new();
    let b = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    let state = NativeDirectoryComparisonState::default();
    let select = || prepare_local_sync_preview(a.0.clone(), b.0.clone()).unwrap();
    let record = || state.begin().unwrap().record_sync(select(), &db).unwrap();
    let inspect = || {
        state
            .begin()
            .unwrap()
            .inspect_sync_conflicts(select(), &db)
            .unwrap()
    };
    for name in [
        "both.txt",
        "one.txt",
        "absent.txt",
        "gone-changed.txt",
        "equal.txt",
    ] {
        fs::write(a.0.join(name), b"base").unwrap();
        fs::write(b.0.join(name), b"base").unwrap();
    }
    fs::write(a.0.join("without-base.txt"), b"a").unwrap();
    fs::write(b.0.join("without-base.txt"), b"b").unwrap();
    // An unrecorded scope cannot invent a baseline or create an index.
    let before = inspect();
    assert_eq!(before.history_revision, None);
    assert_eq!(before.indeterminate, 1);
    assert!(!db.exists());
    assert_eq!(record().history.unwrap().revision, 1);
    fs::write(a.0.join("both.txt"), b"first").unwrap();
    assert_eq!(record().history.unwrap().revision, 2); // divergent observation, not common base
    fs::write(b.0.join("both.txt"), b"second").unwrap();
    fs::write(a.0.join("one.txt"), b"changed").unwrap();
    fs::remove_file(b.0.join("absent.txt")).unwrap();
    fs::remove_file(a.0.join("gone-changed.txt")).unwrap();
    fs::write(b.0.join("gone-changed.txt"), b"modified").unwrap();
    fs::write(a.0.join("equal.txt"), b"converged").unwrap();
    fs::write(b.0.join("equal.txt"), b"converged").unwrap();
    fs::write(a.0.join("new.txt"), b"new").unwrap();
    fs::create_dir(a.0.join("type")).unwrap();
    fs::write(b.0.join("type"), b"ordinary").unwrap();
    let bytes = fs::read(&db).unwrap();
    let report = inspect();
    assert_eq!(report.history_revision, Some(2));
    assert_eq!(
        (
            report.concurrent_change,
            report.source_changed,
            report.destination_absent,
            report.structural_conflict,
            report.indeterminate,
            report.equal
        ),
        (2, 1, 1, 1, 2, 1)
    );
    let both = report
        .preview
        .iter()
        .find(|r| r.source.as_deref() == Some("both.txt"))
        .unwrap();
    assert_eq!(both.kind, ConflictKind::ConcurrentChange);
    assert_eq!(both.base_revision, Some(1));
    let absent = report
        .preview
        .iter()
        .find(|r| r.destination.as_deref() == Some("gone-changed.txt"))
        .unwrap();
    assert_eq!(absent.kind, ConflictKind::ConcurrentChange);
    assert_eq!(absent.source, None);
    assert_eq!(absent.base_revision, Some(2));
    assert_eq!(
        fs::read(&db).unwrap(),
        bytes,
        "conflict reader modified index"
    );
    assert_eq!(fs::read(a.0.join("both.txt")).unwrap(), b"first");
    assert_eq!(fs::read(b.0.join("both.txt")).unwrap(), b"second");
    assert_eq!(
        record().history.unwrap().revision,
        3,
        "read-only analysis incremented revision"
    );
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn conflicts_refuse_foreign_pair_invalid_history_and_cancel_without_writes() {
    let a = Fixture::new();
    let b = Fixture::new();
    let foreign = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    let state = NativeDirectoryComparisonState::default();
    fs::write(a.0.join("same.txt"), b"base").unwrap();
    fs::write(b.0.join("same.txt"), b"base").unwrap();
    let pair = || prepare_local_sync_preview(a.0.clone(), b.0.clone()).unwrap();
    state.begin().unwrap().record_sync(pair(), &db).unwrap();
    fs::write(a.0.join("same.txt"), b"edited").unwrap();
    fs::write(foreign.0.join("same.txt"), b"elsewhere").unwrap();
    let before = fs::read(&db).unwrap();
    let other = state
        .begin()
        .unwrap()
        .inspect_sync_conflicts(
            prepare_local_sync_preview(a.0.clone(), foreign.0.clone()).unwrap(),
            &db,
        )
        .unwrap();
    assert_eq!(other.indeterminate, 1);
    assert_eq!(other.history_revision, None);
    let permit = state.begin().unwrap();
    state.cancel().unwrap();
    assert!(permit.inspect_sync_conflicts(pair(), &db).is_err());
    assert_eq!(fs::read(&db).unwrap(), before);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.pragma_update(None, "user_version", 999).unwrap();
    drop(conn);
    let invalid = fs::read(&db).unwrap();
    assert!(state
        .begin()
        .unwrap()
        .inspect_sync_conflicts(pair(), &db)
        .is_err());
    assert_eq!(fs::read(&db).unwrap(), invalid);
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn conflicts_reject_overlapping_version_intervals_without_index_changes() {
    let a = Fixture::new();
    let b = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    let state = NativeDirectoryComparisonState::default();
    let pair = || prepare_local_sync_preview(a.0.clone(), b.0.clone()).unwrap();
    fs::write(a.0.join("proof.txt"), b"base").unwrap();
    fs::write(b.0.join("proof.txt"), b"base").unwrap();
    state.begin().unwrap().record_sync(pair(), &db).unwrap();
    state.begin().unwrap().record_sync(pair(), &db).unwrap();
    // Structurally valid row but impossible concurrent lifetimes for same item/side.
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute("INSERT INTO version(pair,side,item,revision,last_seen,kind,size,digest) SELECT pair,side,item,2,2,kind,size,digest FROM version WHERE side=0",[]).unwrap();
    drop(conn);
    fs::write(a.0.join("proof.txt"), b"edited").unwrap();
    let bytes = fs::read(&db).unwrap();
    assert!(state
        .begin()
        .unwrap()
        .inspect_sync_conflicts(pair(), &db)
        .is_err());
    assert_eq!(fs::read(&db).unwrap(), bytes);
}
#[test]
#[cfg(target_os = "linux")]
fn conflict_capture_refuses_partial_link_even_with_valid_historical_base() {
    let a = Fixture::new();
    let b = Fixture::new();
    let data = Fixture::new();
    let db = data.0.join("sync-versions.sqlite3");
    let state = NativeDirectoryComparisonState::default();
    let pair = || prepare_local_sync_preview(a.0.clone(), b.0.clone()).unwrap();
    fs::write(a.0.join("same.txt"), b"base").unwrap();
    fs::write(b.0.join("same.txt"), b"base").unwrap();
    state.begin().unwrap().record_sync(pair(), &db).unwrap();
    std::os::unix::fs::symlink(&data.0, a.0.join("outside")).unwrap();
    let bytes = fs::read(&db).unwrap();
    assert!(state
        .begin()
        .unwrap()
        .inspect_sync_conflicts(pair(), &db)
        .is_err());
    assert_eq!(fs::read(&db).unwrap(), bytes);
}
