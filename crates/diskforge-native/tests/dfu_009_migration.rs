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

// DFU-011 Q08: use only the exclusively created synthetic legacy pair.
// These cases exercise the existing test-only migration runner, not a
// production migration, and never touch files referenced in the test DB.
fn raw_legacy_pair(f: &Fixture) -> (Vec<u8>, Vec<u8>) {
    (
        fs::read(f.0.join(SCAN)).unwrap(),
        fs::read(f.0.join(JOURNAL)).unwrap(),
    )
}

fn assert_no_staging(f: &Fixture) {
    for name in [COMMON, "restored"] {
        assert_eq!(
            fs::symlink_metadata(f.0.join(name)).unwrap_err().kind(),
            ErrorKind::NotFound
        );
    }
}

fn assert_backup_bytes(f: &Fixture, original: &(Vec<u8>, Vec<u8>)) {
    assert_eq!(fs::read(f.0.join("backup").join(SCAN)).unwrap(), original.0);
    assert_eq!(
        fs::read(f.0.join("backup").join(JOURNAL)).unwrap(),
        original.1
    );
}

#[test]
fn dfu_011_q08_actual_invalid_sqlite_header_aborts_backup_without_source_mutation() {
    // The existing tampered-backup test alters valid SQL data. Here an actual
    // SQLite file is made structurally unreadable before attempting backup.
    for name in [SCAN, JOURNAL] {
        let f = Fixture::new(true);
        let path = f.0.join(name);
        let mut bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..16], b"SQLite format 3\0");
        bytes[0] = b'X';
        fs::write(&path, &bytes).unwrap();
        // Confirm that SQLite itself rejects a structural read, separately
        // from the migration helper's generic refusal.
        let corrupt =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .and_then(|c| c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)));
        assert!(
            !matches!(corrupt, Ok(ref status) if status == "ok"),
            "corrupt header unexpectedly passed integrity"
        );
        let before = raw_legacy_pair(&f);
        assert!(backup_fixture(&f.0).is_err());
        assert_eq!(raw_legacy_pair(&f), before);
        // Existing helper deliberately keeps its exclusively created backup
        // copies even when validation fails. They are NOT an accepted proof.
        assert_backup_bytes(&f, &before);
        assert_no_staging(&f);
    }
}

#[test]
fn dfu_011_q08_legacy_journal_version_zero_refused_without_downgrade() {
    let f = Fixture::new(true);
    let c = Connection::open(f.0.join(JOURNAL)).unwrap();
    c.pragma_update(None, "user_version", 0).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    drop(c);
    // Structurally valid but unrecognized prior version: never normalize or
    // silently upgrade/downgrade its version marker to fit the current schema.
    let before = raw_legacy_pair(&f);
    assert!(backup_fixture(&f.0).is_err());
    assert_eq!(raw_legacy_pair(&f), before);
    assert_backup_bytes(&f, &before);
    assert_no_staging(&f);
}

#[derive(Clone, Copy)]
enum MigrationPhase {
    InitialBackup,
    StagedMigration,
}

fn modify_fixture_row(c: &Connection, name: &str) {
    let changed = if name == SCAN {
        c.execute("UPDATE scan_cache SET scanned_at=1700000999 WHERE id=1", [])
            .unwrap()
    } else {
        c.execute("UPDATE transfers SET updated_at=1700000999 WHERE id=9", [])
            .unwrap()
    };
    assert_eq!(changed, 1);
}
fn assert_fixture_row_modified(c: &Connection, name: &str) {
    let sql = if name == SCAN {
        "SELECT scanned_at FROM scan_cache WHERE id=1"
    } else {
        "SELECT updated_at FROM transfers WHERE id=9"
    };
    assert_eq!(
        c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap(),
        1700000999
    );
}

fn refuse_migration_phase(f: &Fixture, proof: Option<&BackupProof>) {
    match proof {
        None => assert!(backup_fixture(&f.0).is_err()),
        Some(proof) => assert!(migrate_fixture(&f.0, proof, false).is_err()),
    }
    assert_no_staging(f);
}

#[test]
fn dfu_011_q08_real_wal_sidecars_refuse_backup_and_staging_preserving_active_database() {
    for name in [SCAN, JOURNAL] {
        for phase in [
            MigrationPhase::InitialBackup,
            MigrationPhase::StagedMigration,
        ] {
            let f = Fixture::new(true);
            let original = raw_legacy_pair(&f);
            let proof = match phase {
                MigrationPhase::InitialBackup => None,
                MigrationPhase::StagedMigration => Some(backup_fixture(&f.0).unwrap()),
            };
            let path = f.0.join(name);
            let c = Connection::open(&path).unwrap();
            let mode: String = c
                .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode.to_ascii_lowercase(), "wal");
            c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
            // The UPDATE is committed into a genuine WAL. Keep the
            // connection open so SQLite has not checkpointed on close.
            modify_fixture_row(&c, name);
            assert_fixture_row_modified(&c, name);
            let wal = f.0.join(format!("{name}-wal"));
            let shm = f.0.join(format!("{name}-shm"));
            let before = raw_legacy_pair(&f);
            let wal_before = fs::read(&wal).unwrap();
            let shm_before = fs::read(&shm).unwrap();
            assert!(wal_before.len() > 32);
            assert!(!shm_before.is_empty());
            assert!(file_hash(&path, 256 * 1024 * 1024).is_err());
            refuse_migration_phase(&f, proof.as_ref());
            assert_eq!(raw_legacy_pair(&f), before);
            assert_eq!(fs::read(&wal).unwrap(), wal_before);
            assert_eq!(fs::read(&shm).unwrap(), shm_before);
            assert_fixture_row_modified(&c, name);
            if proof.is_some() {
                assert_backup_bytes(&f, &original);
            }
            // Normal SQLite connection close, not manual sidecar removal
            // and not a test of crash/recovery or source state after checkpoint.
            drop(c);
        }
    }
}

#[test]
fn dfu_011_q08_actual_rollback_journal_refuses_migration_and_preserves_pending_transaction() {
    for name in [SCAN, JOURNAL] {
        for phase in [
            MigrationPhase::InitialBackup,
            MigrationPhase::StagedMigration,
        ] {
            let f = Fixture::new(true);
            let original = raw_legacy_pair(&f);
            let proof = match phase {
                MigrationPhase::InitialBackup => None,
                MigrationPhase::StagedMigration => Some(backup_fixture(&f.0).unwrap()),
            };
            let path = f.0.join(name);
            let c = Connection::open(&path).unwrap();
            let mode: String = c
                .query_row("PRAGMA journal_mode", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode.to_ascii_lowercase(), "delete");
            c.execute_batch("BEGIN IMMEDIATE").unwrap();
            modify_fixture_row(&c, name);
            assert_fixture_row_modified(&c, name);
            let journal = f.0.join(format!("{name}-journal"));
            let before = raw_legacy_pair(&f);
            let journal_before = fs::read(&journal).unwrap();
            assert!(!journal_before.is_empty());
            assert!(file_hash(&path, 256 * 1024 * 1024).is_err());
            refuse_migration_phase(&f, proof.as_ref());
            assert_eq!(raw_legacy_pair(&f), before);
            assert_eq!(fs::read(&journal).unwrap(), journal_before);
            assert_fixture_row_modified(&c, name);
            if proof.is_some() {
                assert_backup_bytes(&f, &original);
            }
            // The migration attempt did not settle or modify the transaction.
            // Roll back explicitly on the fixture's original connection.
            c.execute_batch("ROLLBACK").unwrap();
            drop(c);
            assert_eq!(raw_legacy_pair(&f), original);
            assert_eq!(
                fs::symlink_metadata(&journal).unwrap_err().kind(),
                ErrorKind::NotFound
            );
        }
    }
}

#[cfg(windows)]
fn assert_dfu_011_no_sqlite_sidecars(f: &Fixture) {
    for name in [SCAN, JOURNAL] {
        for suffix in ["-wal", "-shm", "-journal"] {
            assert_eq!(
                fs::symlink_metadata(f.0.join(format!("{name}{suffix}")))
                    .unwrap_err()
                    .kind(),
                ErrorKind::NotFound
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn dfu_011_q08_windows_sharing_lock_without_sidecars_refuses_backup_and_staging() {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    // This is a true Windows OS sharing refusal on a test-owned regular
    // file, not SQLite's byte-range locking or a proof of all concurrency.
    for name in [SCAN, JOURNAL] {
        for phase in [
            MigrationPhase::InitialBackup,
            MigrationPhase::StagedMigration,
        ] {
            let f = Fixture::new(true);
            let original = raw_legacy_pair(&f);
            let proof = match phase {
                MigrationPhase::InitialBackup => None,
                MigrationPhase::StagedMigration => Some(backup_fixture(&f.0).unwrap()),
            };
            let path = f.0.join(name);
            assert_dfu_011_no_sqlite_sidecars(&f);
            let lock = OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            let assert_sharing_violation = || {
                assert_eq!(
                    fs::File::open(&path).unwrap_err().raw_os_error(),
                    Some(32),
                    "independent open must report ERROR_SHARING_VIOLATION"
                );
            };
            assert_sharing_violation();
            assert!(file_hash(&path, 256 * 1024 * 1024).is_err());
            refuse_migration_phase(&f, proof.as_ref());
            assert_dfu_011_no_sqlite_sidecars(&f);
            assert_sharing_violation();
            drop(lock);

            assert_eq!(raw_legacy_pair(&f), original);
            assert_dfu_011_no_sqlite_sidecars(&f);
            assert_no_staging(&f);
            if proof.is_some() {
                assert_backup_bytes(&f, &original);
            } else {
                // Initial backup may leave only already verified copies.
                // No BackupProof was returned, so they cannot be accepted
                // as a complete backup pair.
                let backup = f.0.join("backup");
                assert_eq!(
                    fs::symlink_metadata(backup.join(JOURNAL))
                        .unwrap_err()
                        .kind(),
                    ErrorKind::NotFound
                );
                if name == JOURNAL {
                    assert_eq!(fs::read(backup.join(SCAN)).unwrap(), original.0);
                    assert_eq!(fs::read_dir(&backup).unwrap().count(), 1);
                } else {
                    assert_eq!(fs::read_dir(&backup).unwrap().count(), 0);
                }
            }
        }
    }
    println!("DFU011_Q08_WINDOWS_NO_SIDECAR_SHARING_REFUSAL_PASS");
}

#[cfg(windows)]
#[test]
fn dfu_011_q08_windows_fresh_unlocked_fixture_control_preserves_sources() {
    let f = Fixture::new(true);
    let original = raw_legacy_pair(&f);
    assert_dfu_011_no_sqlite_sidecars(&f);
    let proof = backup_fixture(&f.0).unwrap();
    let migrated = migrate_fixture(&f.0, &proof, false).unwrap();
    assert_eq!(
        (
            migrated.scan_rows,
            migrated.entry_rows,
            migrated.transfer_rows
        ),
        (1, 2, 2)
    );
    assert_eq!(migrated, restore_fixture(&f.0, &proof).unwrap());
    assert_eq!(raw_legacy_pair(&f), original);
    assert_backup_bytes(&f, &original);
    assert_eq!(
        fs::read(f.0.join("restored").join(SCAN)).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(f.0.join("restored").join(JOURNAL)).unwrap(),
        original.1
    );
    assert_dfu_011_no_sqlite_sidecars(&f);
    println!("DFU011_Q08_WINDOWS_FRESH_UNLOCKED_CONTROL_PASS");
}
