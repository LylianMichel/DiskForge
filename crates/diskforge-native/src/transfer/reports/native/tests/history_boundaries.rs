//! Test-only NTFS recipe; synthetic journal paths and content exclusively.
use super::*;

#[test]
fn historical_path_is_not_authority_and_native_reports_are_redacted() {
    let f = Fixture::new();
    let id = f.published();
    let journal_path = f.0.join("journal.sqlite3");
    let missing = f.0.join("synthetic-history-path-marker");
    let historical_backup = missing.join("demo.txt");
    let historical_source = missing.join("synthetic-history-source-marker.txt");
    let journal = Journal::open(&journal_path).unwrap();
    let failed = journal
        .plan(
            "synthetic-history-source-marker",
            "synthetic-history-path-marker",
            1,
        )
        .unwrap()
        .id;
    let original = journal.get(id).unwrap();
    let digest = original.sha256.as_deref().unwrap().to_owned();
    drop(journal);

    // Modify only this test-owned SQLite fixture; never open a historical
    // path as authority. Preserve the actual digest of the published bytes.
    let conn = rusqlite::Connection::open(&journal_path).unwrap();
    assert_eq!(
        conn.execute(
            "UPDATE transfers SET source=?1,destination=?2 WHERE id=?3",
            rusqlite::params![
                historical_source.to_str().unwrap(),
                historical_backup.to_str().unwrap(),
                id as i64
            ],
        )
        .unwrap(),
        1
    );
    assert_eq!(
        conn.execute(
            "UPDATE transfers SET status='failed',error=?1 WHERE id=?2",
            rusqlite::params!["synthetic-raw-error-marker", failed as i64],
        )
        .unwrap(),
        1
    );
    drop(conn);

    let journal = Journal::open(&journal_path).unwrap();
    let before = serde_json::to_value(journal.get(id).unwrap()).unwrap();
    let failed_before = serde_json::to_value(journal.get(failed).unwrap()).unwrap();
    drop(journal);
    assert!(!missing.exists());

    const KEYS: [&str; 8] = [
        "schema",
        "id",
        "operation",
        "total_bytes",
        "copied_bytes",
        "status",
        "updated_at_unix",
        "restore_candidate",
    ];
    let export = f.0.join("export");
    for (row_id, status, candidate) in [(id, "published", true), (failed, "failed", false)] {
        for format in [ReportFormat::Json, ReportFormat::Csv] {
            let plan = prepare_export(&journal_path, row_id, format, export.clone()).unwrap();
            let name = plan.publish().unwrap();
            let path = export.join(name);
            let text = fs::read_to_string(&path).unwrap();
            for forbidden in [
                "synthetic-history-path-marker",
                "synthetic-history-source-marker",
                "synthetic-raw-error-marker",
                "demo.txt",
                digest.as_str(),
            ] {
                assert!(!text.contains(forbidden));
            }
            match format {
                ReportFormat::Json => {
                    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
                    let object = value.as_object().unwrap();
                    assert_eq!(object.len(), KEYS.len());
                    assert!(KEYS.iter().all(|key| object.contains_key(*key)));
                    assert_eq!(object["id"], row_id);
                    assert_eq!(object["status"], status);
                    assert_eq!(object["restore_candidate"], candidate);
                }
                ReportFormat::Csv => {
                    let mut lines = text.lines();
                    assert_eq!(lines.next().unwrap(), KEYS.join(","));
                    let cells: Vec<_> = lines.next().unwrap().split(',').collect();
                    assert_eq!(cells.len(), KEYS.len());
                    assert_eq!(cells[1], row_id.to_string());
                    assert_eq!(cells[5], status);
                    assert_eq!(cells[7], candidate.to_string());
                    assert!(lines.next().is_none());
                }
            }
            assert!(prepare_export(&journal_path, row_id, format, export.clone()).is_err());
            assert_eq!(fs::read_to_string(path).unwrap(), text);
        }
    }

    // Same name and exact byte count do not establish integrity.
    let wrong = f.0.join("wrong/demo.txt");
    let good = f.0.join("backup/demo.txt");
    let restore = f.0.join("restore");
    let wrong_bytes = fs::read(&wrong).unwrap();
    assert_eq!(wrong_bytes.len(), DATA.len());
    assert_ne!(wrong_bytes, DATA);
    assert!(prepare_restore(&journal_path, id, wrong.clone(), restore.clone()).is_err());
    assert!(prepare_restore(&journal_path, failed, good.clone(), restore.clone()).is_err());
    assert!(prepare_restore(&journal_path, 0, good.clone(), restore.clone()).is_err());
    assert!(fs::read_dir(&restore).unwrap().next().is_none());
    assert_eq!(
        Journal::open(&journal_path)
            .unwrap()
            .recent()
            .unwrap()
            .len(),
        2
    );

    // A native-selected backup with the correct digest in a DIFFERENT
    // directory works; the old journal path remains absent throughout.
    let result = prepare_restore(&journal_path, id, good.clone(), restore.clone())
        .unwrap()
        .publish(&journal_path)
        .unwrap();
    assert_ne!(result.id, id);
    assert_eq!(result.status, ReportStatus::Published);
    let restored = fs::read(restore.join("demo.txt")).unwrap();
    assert_eq!(restored, DATA);
    assert_eq!(fs::read(&good).unwrap(), DATA);
    assert_eq!(fs::read(f.0.join("source/demo.txt")).unwrap(), DATA);
    assert_eq!(fs::read(&wrong).unwrap(), wrong_bytes);
    assert_eq!(fs::read(f.0.join("nonempty/keep.txt")).unwrap(), b"keep");
    assert_eq!(Sha256::digest(&restored), Sha256::digest(DATA));
    assert!(!missing.exists());

    let journal = Journal::open(&journal_path).unwrap();
    assert_eq!(journal.recent().unwrap().len(), 3);
    assert_eq!(
        serde_json::to_value(journal.get(id).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        serde_json::to_value(journal.get(failed).unwrap()).unwrap(),
        failed_before
    );
    drop(journal);
    assert!(prepare_restore(&journal_path, id, good, restore.clone()).is_err());
    assert_eq!(fs::read(restore.join("demo.txt")).unwrap(), restored);
    assert_eq!(
        Journal::open(&journal_path)
            .unwrap()
            .recent()
            .unwrap()
            .len(),
        3
    );
    println!("P07_041_NATIVE_HISTORICAL_PATH_REDACTION_RESTORE_PASS");
}
