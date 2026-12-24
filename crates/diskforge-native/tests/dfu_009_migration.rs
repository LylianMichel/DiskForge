//! Synthetic-only DFU-009 migration rehearsal. No production module or IPC registration.
#[path = "support/dfu_009_migration.rs"]
mod migration;
use migration::*;
use rusqlite::{params, Connection};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn create_fixture_dir(prefix: &str) -> PathBuf {
    // The clock is not guaranteed to distinguish concurrent test threads.
    // Allocate atomically and never reuse an existing directory.
    for _ in 0..128 {
        let seq = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{seq}"));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("cannot create test fixture directory: {error}"),
        }
    }
    panic!("cannot allocate a unique test fixture directory");
}

#[test]
fn fixture_directories_are_unique_with_identical_clock_prefix() {
    let prefix = format!(
        "diskforge-dfu009-fixture-{}-concurrency",
        std::process::id()
    );
    let handles: Vec<_> = (0..16)
        .map(|_| {
            let prefix = prefix.clone();
            std::thread::spawn(move || create_fixture_dir(&prefix))
        })
        .collect();
    let paths: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(
        paths
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        paths.len()
    );
    for path in paths {
        fs::remove_dir(path).unwrap();
    }
}

struct Fixture(PathBuf);
impl Fixture {
    fn new(populate: bool) -> Self {
        let prefix = format!(
            "diskforge-dfu009-fixture-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = create_fixture_dir(&prefix);
        let s = Connection::open(path.join(SCAN)).unwrap();
        s.execute_batch(SCAN_SQL).unwrap();
        s.pragma_update(None, "user_version", 1).unwrap();
        let j = Connection::open(path.join(JOURNAL)).unwrap();
        j.execute_batch(LEGACY_JOURNAL_SQL).unwrap();
        j.pragma_update(None, "user_version", 1).unwrap();
        if populate {
            // Absolute synthetic metadata; no referenced file exists or is accessed.
            let root = path.canonicalize().unwrap().join("racine-é");
            let file = root.join("fichier.txt");
            let sub = root.join("sous-dossier");
            s.execute(
                "INSERT INTO scan_cache VALUES(1,?1,1700000000,2)",
                [root.to_str().unwrap()],
            )
            .unwrap();
            s.execute("INSERT INTO scan_cache_entry(path,cache_id,kind,size,mtime) VALUES(?1,1,0,42,NULL)",[file.to_str().unwrap()]).unwrap();
            s.execute("INSERT INTO scan_cache_entry(path,cache_id,kind,size,mtime) VALUES(?1,1,1,NULL,1700000001)",[sub.to_str().unwrap()]).unwrap();
            j.execute("INSERT INTO transfers VALUES(7,'fixture-source','fixture-dest',42,42,'published',NULL,?1,NULL,1700000002)",["a".repeat(64)]).unwrap();
            j.execute("INSERT INTO transfers VALUES(9,'fixture-source-2','fixture-dest-2',40,3,'interrupted','.diskforge-fixture.part',NULL,?1,1700000003)",["Échec synthétique"]).unwrap();
            // The high-water mark must not be reset to the current maximum ID.
            j.execute(
                "UPDATE sqlite_sequence SET seq=35 WHERE name='transfers'",
                [],
            )
            .unwrap();
        }
        Self(path)
    }
    fn hashes(&self) -> ([u8; 32], [u8; 32]) {
        (
            file_hash(&self.0.join(SCAN), 256 * 1024 * 1024).unwrap(),
            file_hash(&self.0.join(JOURNAL), 64 * 1024 * 1024).unwrap(),
        )
    }
}

#[test]
fn copies_all_rows_nulls_hashes_and_sequence_and_restores_verified_backup() {
    let f = Fixture::new(true);
    let original = f.hashes();
    let proof = backup_fixture(&f.0).unwrap();
    assert_eq!(original, (proof.scan_hash, proof.journal_hash));
    let evidence = migrate_fixture(&f.0, &proof, false).unwrap();
    assert_eq!(
        (
            evidence.scan_rows,
            evidence.entry_rows,
            evidence.transfer_rows
        ),
        (1, 2, 2)
    );
    assert_eq!(evidence, restore_fixture(&f.0, &proof).unwrap());
    assert_eq!(original, f.hashes());
    let c =
        Connection::open_with_flags(f.0.join(COMMON), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let row: (String, Option<String>, Option<String>, i64) = c
        .query_row(
            "SELECT status,partial_name,error,copied_bytes FROM transfers WHERE id=9",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        (
            "interrupted".into(),
            Some(".diskforge-fixture.part".into()),
            Some("Échec synthétique".into()),
            3
        )
    );
    assert_eq!(
        c.query_row(
            "SELECT seq FROM sqlite_sequence WHERE name='transfers'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        35
    );
    let candidate = file_hash(&f.0.join(COMMON), 320 * 1024 * 1024).unwrap();
    assert!(migrate_fixture(&f.0, &proof, false).is_err());
    assert!(restore_fixture(&f.0, &proof).is_err());
    assert_eq!(
        candidate,
        file_hash(&f.0.join(COMMON), 320 * 1024 * 1024).unwrap()
    );
}

#[test]
fn rollback_leaves_no_schema_or_rows_and_restore_is_byte_identical() {
    let f = Fixture::new(true);
    let original = f.hashes();
    let proof = backup_fixture(&f.0).unwrap();
    let failure = migrate_fixture(&f.0, &proof, true).unwrap_err();
    assert!(failure.contains("transaction annulée"));
    let c =
        Connection::open_with_flags(f.0.join(COMMON), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    let restored = restore_fixture(&f.0, &proof).unwrap();
    assert_eq!(
        (
            restored.scan_rows,
            restored.entry_rows,
            restored.transfer_rows
        ),
        (1, 2, 2)
    );
    assert_eq!(original, f.hashes());
    assert_eq!(
        original.0,
        file_hash(&f.0.join("restored").join(SCAN), 256 * 1024 * 1024).unwrap()
    );
    assert_eq!(
        original.1,
        file_hash(&f.0.join("restored").join(JOURNAL), 64 * 1024 * 1024).unwrap()
    );
}

#[test]
fn refuses_tampered_backup_and_preserves_originals() {
    let f = Fixture::new(true);
    let original = f.hashes();
    let proof = backup_fixture(&f.0).unwrap();
    let c = Connection::open(f.0.join("backup").join(JOURNAL)).unwrap();
    c.execute(
        "UPDATE transfers SET error=?1 WHERE id=9",
        params!["CORRUPTED SYNTHETIC BACKUP"],
    )
    .unwrap();
    drop(c);
    assert!(migrate_fixture(&f.0, &proof, false).is_err());
    assert!(restore_fixture(&f.0, &proof).is_err());
    assert!(!f.0.join(COMMON).exists());
    assert_eq!(original, f.hashes());
}

#[test]
fn refuses_unknown_schema_version_or_extra_column_and_inconsistent_count() {
    for statement in [
        "PRAGMA user_version=9",
        "ALTER TABLE scan_cache ADD COLUMN unrecognized TEXT",
        "UPDATE scan_cache SET entry_count=99",
        "CREATE TABLE future_module(value TEXT)",
    ] {
        let f = Fixture::new(true);
        let c = Connection::open(f.0.join(SCAN)).unwrap();
        c.execute_batch(statement).unwrap();
        drop(c);
        let original = f.hashes();
        assert!(backup_fixture(&f.0).is_err(), "{statement}");
        assert!(!f.0.join(COMMON).exists());
        assert_eq!(original, f.hashes());
    }
}

#[test]
fn supports_empty_legacy_pair() {
    let f = Fixture::new(false);
    let original = f.hashes();
    let proof = backup_fixture(&f.0).unwrap();
    let ev = migrate_fixture(&f.0, &proof, false).unwrap();
    assert_eq!((ev.scan_rows, ev.entry_rows, ev.transfer_rows), (0, 0, 0));
    assert_eq!(ev, restore_fixture(&f.0, &proof).unwrap());
    assert_eq!(original, f.hashes());
}

#[test]
fn refuses_existing_sidecars_without_mutating_sources() {
    let f = Fixture::new(true);
    fs::write(f.0.join(format!("{SCAN}-wal")), b"synthetic stale sidecar").unwrap();
    let before = fs::read(f.0.join(SCAN)).unwrap();
    assert!(backup_fixture(&f.0).is_err());
    assert_eq!(before, fs::read(f.0.join(SCAN)).unwrap());
    assert_eq!(
        fs::read(f.0.join(format!("{SCAN}-wal"))).unwrap(),
        b"synthetic stale sidecar"
    );
}

#[test]
fn rejects_stale_backup_after_fixture_source_changes() {
    let f = Fixture::new(true);
    let proof = backup_fixture(&f.0).unwrap();
    let c = Connection::open(f.0.join(JOURNAL)).unwrap();
    c.execute(
        "UPDATE transfers SET error='synthetic source changed' WHERE id=9",
        [],
    )
    .unwrap();
    drop(c);
    let changed = f.hashes();
    assert!(migrate_fixture(&f.0, &proof, false).is_err());
    assert!(!f.0.join(COMMON).exists());
    // Restoration is to a new directory, so recovery cannot overwrite newer original data.
    assert!(restore_fixture(&f.0, &proof).is_ok());
    assert_eq!(changed, f.hashes());
}

#[test]
fn fixture_uses_current_legacy_schema() {
    // Git may check out the Rust source with CRLF on Windows. The Rust
    // string literal uses LF; normalize only line endings, not SQL syntax.
    let source = include_str!("../src/transfer/journal.rs");
    let schema = LEGACY_JOURNAL_SQL.replace("\r\n", "\n");
    let matches_schema = |text: &str| text.replace("\r\n", "\n").contains(&schema);
    let lf_source = source.replace("\r\n", "\n");
    assert!(matches_schema(source));
    assert!(matches_schema(&lf_source));
    assert!(matches_schema(&lf_source.replace('\n', "\r\n")));
    // A changed SQL constraint must still fail the exact schema comparison.
    assert!(!matches_schema(&lf_source.replace(
        "copied_bytes<=total_bytes",
        "copied_bytes<total_bytes"
    )));
}
