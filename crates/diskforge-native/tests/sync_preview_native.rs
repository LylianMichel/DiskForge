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

// The gate fixture never recursively cleans a tree that may still contain
// a rejected link. Only the known regular files are removed, then the empty
// root itself. A cleanup failure leaves an isolated fixture rather than
// risking traversal of a substituted junction or symlink.
#[cfg(any(windows, target_os = "linux"))]
struct GateFixture {
    root: PathBuf,
    files: &'static [&'static str],
}
#[cfg(any(windows, target_os = "linux"))]
fn ordinary_fixture_entry(metadata: &fs::Metadata, directory: bool) -> bool {
    if metadata.file_type().is_symlink()
        || if directory {
            !metadata.is_dir()
        } else {
            !metadata.is_file()
        }
    {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    true
}
#[cfg(any(windows, target_os = "linux"))]
fn fixture_cleanup_refused() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "fixture cleanup refused unexpected type",
    )
}
#[cfg(any(windows, target_os = "linux"))]
impl GateFixture {
    fn new(files: &'static [&'static str]) -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let id = ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("df-sync-gate150-{}-{id}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self { root, files }
    }
    fn clean(&self) -> std::io::Result<()> {
        match fs::symlink_metadata(&self.root) {
            Ok(meta) if ordinary_fixture_entry(&meta, true) => (),
            Ok(_) => return Err(fixture_cleanup_refused()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        }
        for name in self.files {
            let path = self.root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) if ordinary_fixture_entry(&meta, false) => fs::remove_file(path)?,
                Ok(_) => return Err(fixture_cleanup_refused()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => return Err(error),
            }
        }
        // Never recursive, not even if a link unexpectedly remains.
        fs::remove_dir(&self.root)
    }
}
#[cfg(any(windows, target_os = "linux"))]
impl Drop for GateFixture {
    fn drop(&mut self) {
        let _ = self.clean();
    }
}

// A link guard is declared after the fixtures; even on assertion failure it
// removes only the expected link itself, never recursively removes its target.
#[cfg(any(windows, target_os = "linux"))]
struct FixtureLink {
    path: PathBuf,
    directory: bool,
}
#[cfg(any(windows, target_os = "linux"))]
impl FixtureLink {
    fn remove(&self) -> std::io::Result<()> {
        let metadata = fs::symlink_metadata(&self.path)?;
        #[cfg(windows)]
        if self.directory {
            use std::os::windows::fs::MetadataExt;
            let attributes = metadata.file_attributes();
            if attributes & 0x410 != 0x410 {
                return Err(fixture_cleanup_refused());
            }
            return fs::remove_dir(&self.path);
        }
        #[cfg(target_os = "linux")]
        if self.directory {
            if !metadata.file_type().is_symlink() {
                return Err(fixture_cleanup_refused());
            }
            return fs::remove_file(&self.path);
        }
        if !ordinary_fixture_entry(&metadata, false) {
            return Err(fixture_cleanup_refused());
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            if metadata.nlink() < 2 {
                return Err(fixture_cleanup_refused());
            }
        }
        fs::remove_file(&self.path)
    }
}
#[cfg(any(windows, target_os = "linux"))]
impl Drop for FixtureLink {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok() {
            let _ = self.remove();
        }
    }
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn p14_014_real_index_rename_modify_and_forbidden_link_refusal() {
    use diskforge_native::transfer::sync_versions::VersionSummary;
    use rusqlite::{Connection, OpenFlags};
    let src = GateFixture::new(&["rename-from.txt", "rename-to.txt", "modify.txt"]);
    let dst = GateFixture::new(&["untouched.txt"]);
    let data = GateFixture::new(&[
        "sync-versions.sqlite3",
        "sync-versions.sqlite3-journal",
        "sync-versions.sqlite3-wal",
        "sync-versions.sqlite3-shm",
    ]);
    let outside = GateFixture::new(&["outside-sentinel.txt"]); // not selected
    let db = data.root.join("sync-versions.sqlite3");
    let from = src.root.join("rename-from.txt");
    let renamed = src.root.join("rename-to.txt");
    let modified = src.root.join("modify.txt");
    let untouched = dst.root.join("untouched.txt");
    let sentinel = outside.root.join("outside-sentinel.txt");
    const BEFORE: &[u8] = b"before-value";
    const AFTER: &[u8] = b"latest-value";
    assert_eq!(BEFORE.len(), AFTER.len());
    fs::write(&from, b"rename-content").unwrap();
    fs::write(&modified, BEFORE).unwrap();
    fs::write(&untouched, b"destination-content").unwrap();
    fs::write(&sentinel, b"out-of-scope-synthetic-sentinel").unwrap();

    // Each observation uses a new owner and the actual native selection plan;
    // no fabricated event, manifest, version, or transfer is involved.
    let record = || {
        NativeDirectoryComparisonState::default()
            .begin()
            .unwrap()
            .record_sync(
                prepare_local_sync_preview(src.root.clone(), dst.root.clone()).unwrap(),
                &db,
            )
    };
    let first = record().unwrap().history.unwrap();
    assert_eq!(
        first,
        VersionSummary {
            revision: 1,
            new_versions: 3,
            unchanged: 0,
            absent: 0,
            history_count: 3
        }
    );
    fs::write(&modified, AFTER).unwrap();
    fs::rename(&from, &renamed).unwrap();
    let second = record().unwrap();
    assert_eq!(
        second.history,
        Some(VersionSummary {
            revision: 2,
            new_versions: 2,
            unchanged: 1,
            absent: 1,
            history_count: 5
        })
    );
    assert_eq!(
        (second.source_only, second.destination_only, second.equal),
        (2, 1, 0)
    );
    assert!(second
        .preview
        .iter()
        .any(|entry| entry.source.as_deref() == Some("rename-to.txt")));
    assert!(!second
        .preview
        .iter()
        .any(|entry| entry.source.as_deref() == Some("rename-from.txt")));

    // Independently verify the persisted pseudonymized rows and intervals,
    // without printing any salt, digest, path, or identifier.
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let count = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM scope WHERE revision=2"), 1);
    assert_eq!(count("SELECT count(*) FROM version"), 5);
    assert_eq!(count("SELECT count(*) FROM version WHERE last_seen=2"), 3);
    assert_eq!(
        count("SELECT count(*) FROM version WHERE side=0 AND last_seen=1"),
        2
    );
    // Same exact path, same size, changed digest: two content versions.
    assert_eq!(count("SELECT count(*) FROM (SELECT item FROM version WHERE side=0 GROUP BY item HAVING count(*)=2 AND count(DISTINCT size)=1 AND count(DISTINCT digest)=2)"), 1);
    // Rename is a new path observation with the same digest, never inferred
    // deletion or rewriting of the old history.
    assert_eq!(count("SELECT count(*) FROM (SELECT digest FROM version WHERE side=0 GROUP BY digest HAVING count(DISTINCT item)=2)"), 1);
    drop(conn);
    let unchanged_db = fs::read(&db).unwrap();

    let link = FixtureLink {
        path: src.root.join("outside-link"),
        directory: true,
    };
    #[cfg(target_os = "linux")]
    {
        std::os::unix::fs::symlink(&outside.root, &link.path).unwrap();
        assert!(fs::symlink_metadata(&link.path)
            .unwrap()
            .file_type()
            .is_symlink());
    }
    #[cfg(windows)]
    {
        use std::{os::windows::fs::MetadataExt, process::Command};
        // Same native junction fixture technique as the existing scanner QA;
        // no administrator, developer mode, interpolation or external paths.
        use std::path::Component;
        for path in [&link.path, &outside.root] {
            assert!(
                path.components().all(|component| match component {
                    Component::Normal(name) => name
                        .to_str()
                        .is_some_and(|name| !name.contains(['[', ']', '*', '?'])),
                    _ => true,
                }),
                "wildcard-like fixture path refused before junction creation"
            );
        }
        let name = link.path.to_str().unwrap();
        let target = outside.root.to_str().unwrap();
        let result = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:DF150_LINK -Target $env:DF150_TARGET | Out-Null"])
            .env("DF150_LINK", name.strip_prefix(r"\\?\").unwrap_or(name))
            .env("DF150_TARGET", target.strip_prefix(r"\\?\").unwrap_or(target))
            .output().unwrap();
        assert!(
            result.status.success(),
            "synthetic junction creation unavailable"
        );
        assert_ne!(
            fs::symlink_metadata(&link.path).unwrap().file_attributes() & 0x400,
            0
        );
    }
    assert!(prepare_local_sync_preview(link.path.clone(), dst.root.clone()).is_err());
    let refused = record().unwrap_err();
    assert!(
        refused.starts_with("Source refusée :")
            && (refused.contains("Lien ou entrée non ordinaire")
                || refused.contains("Attribut Windows non pris en charge")),
        "expected explicit link/reparse refusal, not unrelated failure"
    );
    assert_eq!(fs::read(&db).unwrap(), unchanged_db);
    assert_eq!(
        fs::read(&sentinel).unwrap(),
        b"out-of-scope-synthetic-sentinel"
    );
    link.remove().unwrap();
    assert!(fs::symlink_metadata(&link.path).is_err());

    // A real physical hard link is also refused, not treated as an ordinary
    // file merely because its name is located under the selected folder.
    let hard = FixtureLink {
        path: src.root.join("outside-hard-link.txt"),
        directory: false,
    };
    fs::hard_link(&sentinel, &hard.path).unwrap();
    let refused = record().unwrap_err();
    assert!(
        refused.starts_with("Source refusée :")
            && refused.contains("lien physique non pris en charge")
    );
    assert_eq!(fs::read(&db).unwrap(), unchanged_db);
    hard.remove().unwrap();
    assert!(fs::symlink_metadata(&hard.path).is_err());
    assert_eq!(
        fs::read(&sentinel).unwrap(),
        b"out-of-scope-synthetic-sentinel"
    );

    let recovered = record().unwrap().history.unwrap();
    assert_eq!(
        recovered,
        VersionSummary {
            revision: 3,
            new_versions: 0,
            unchanged: 3,
            absent: 0,
            history_count: 5
        }
    );
    assert!(!from.exists());
    assert_eq!(fs::read(&renamed).unwrap(), b"rename-content");
    assert_eq!(fs::read(&modified).unwrap(), AFTER);
    assert_eq!(fs::read(&untouched).unwrap(), b"destination-content");
    assert_eq!(fs::read_dir(&dst.root).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&src.root).unwrap().count(), 2);
    assert_eq!(fs::read_dir(&outside.root).unwrap().count(), 1);
    let bytes = fs::read(&db).unwrap();
    for cleartext in [
        b"rename-from.txt".as_slice(),
        b"rename-to.txt",
        b"modify.txt",
        b"outside-sentinel.txt",
        BEFORE,
        AFTER,
        b"out-of-scope-synthetic-sentinel",
    ] {
        assert!(!bytes
            .windows(cleartext.len())
            .any(|window| window == cleartext));
    }
    // Successful validation includes explicit nonrecursive cleanup.
    for fixture in [&src, &dst, &data, &outside] {
        fixture.clean().unwrap();
        assert!(fs::symlink_metadata(&fixture.root).is_err());
    }
    println!("P14_014_REAL_RENAME_MODIFICATION_LINKS_INDEX_ATOMIC_PASS");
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
