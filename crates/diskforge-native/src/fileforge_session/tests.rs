use super::*;

struct FixtureDir(std::path::PathBuf);
impl FixtureDir {
    fn new() -> Self {
        // Exclusive unique temp roots (no reuse on collision).
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for _ in 0..32 {
            let path = std::env::temp_dir().join(format!(
                "df-fileforge-layout-{}-{timestamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("Fixture: {e}"),
            }
        }
        panic!("No exclusive fixture directory");
    }
}
impl Drop for FixtureDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn example() -> SessionLayout {
    SessionLayout {
        version: 1,
        tabs: vec![LayoutMode::List, LayoutMode::Grid],
        active: 1,
        right_mode: Some(LayoutMode::Grid),
    }
}

#[test]
fn explicit_save_reopen_and_clear_roundtrip_only_layout() {
    let fixture = FixtureDir::new();
    let dir = fixture.0.join("app");
    let store = LayoutStore::default();
    assert_eq!(store.load(&dir).unwrap(), None);
    store.clear(&dir).unwrap();
    assert!(!dir.exists());
    store.save(&dir, example()).unwrap();
    let conn = Connection::open(dir.join(FILE)).unwrap();
    let json: String = conn
        .query_row("SELECT payload FROM layout", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        json,
        r#"{"version":1,"tabs":["list","grid"],"active":1,"right_mode":"grid"}"#
    );
    drop(conn);
    // New store and connection model a process restart, without invoking the
    // file catalogue, opening a root or persisting any authority.
    let restarted = LayoutStore::default();
    assert_eq!(restarted.load(&dir).unwrap(), Some(example()));
    let updated = SessionLayout {
        tabs: vec![LayoutMode::Grid],
        active: 0,
        right_mode: None,
        version: 1,
    };
    restarted.save(&dir, updated.clone()).unwrap();
    assert_eq!(LayoutStore::default().load(&dir).unwrap(), Some(updated));
    restarted.clear(&dir).unwrap();
    assert_eq!(LayoutStore::default().load(&dir).unwrap(), None);
}

#[test]
fn invalid_version_tab_bounds_and_unknown_fields_refused_without_write() {
    let fixture = FixtureDir::new();
    let dir = fixture.0.join("app");
    let store = LayoutStore::default();
    for invalid in [
        SessionLayout {
            version: 2,
            ..example()
        },
        SessionLayout {
            tabs: vec![],
            ..example()
        },
        SessionLayout {
            tabs: vec![LayoutMode::List; 9],
            ..example()
        },
        SessionLayout {
            active: 2,
            ..example()
        },
    ] {
        assert!(store.save(&dir, invalid).is_err());
    }
    assert!(!dir.exists());
    for candidate in [
        r#"{"version":1,"tabs":["list"],"active":0,"right_mode":null,"root_id":"root-1"}"#,
        r#"{"version":1,"tabs":["list"],"active":0,"right_mode":null,"history":["C:\\private"]}"#,
        r#"{"version":1,"tabs":["permission"],"active":0,"right_mode":null}"#,
        r#"{"version":1,"tabs":["list"],"active":0}"#,
        r#"{"version":1,"tabs":["list"],"active":0,"right_mode":null,"token":"bad"}"#,
    ] {
        assert!(serde_json::from_str::<SessionLayout>(candidate).is_err());
    }
    store.save(&dir, example()).unwrap();
    assert!(store
        .save(
            &dir,
            SessionLayout {
                active: 99,
                ..example()
            }
        )
        .is_err());
    assert_eq!(store.load(&dir).unwrap(), Some(example()));
}

#[test]
fn incompatible_schema_and_corrupt_payload_remain_unchanged() {
    let fixture = FixtureDir::new();
    let dir = &fixture.0;
    let store = LayoutStore::default();
    store.save(dir, example()).unwrap();
    let path = dir.join(FILE);
    let conn = Connection::open(&path).unwrap();
    conn.execute(
        "UPDATE layout SET payload=?1",
        params![r#"{"version":2,"tabs":["list"],"active":0,"right_mode":null}"#],
    )
    .unwrap();
    drop(conn);
    let before = fs::read(&path).unwrap();
    assert!(store.load(dir).is_err());
    assert!(store.save(dir, example()).is_err());
    assert!(store.clear(dir).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA user_version=9;").unwrap();
    drop(conn);
    let before = fs::read(&path).unwrap();
    assert!(store.load(dir).is_err());
    assert!(store.save(dir, example()).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn refuses_other_schema_and_bad_database_without_triggering_or_overwriting() {
    let fixture = FixtureDir::new();
    let store = LayoutStore::default();
    let path = fixture.0.join(FILE);
    store.save(&fixture.0, example()).unwrap();
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("CREATE TABLE unrelated(secret TEXT); CREATE TRIGGER surprise AFTER UPDATE ON layout BEGIN INSERT INTO unrelated VALUES('bad'); END;").unwrap();
    drop(conn);
    let before = fs::read(&path).unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    fs::write(&path, b"not-sqlite-contents").unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"not-sqlite-contents");
}

#[test]
fn refuses_sidecar_or_hardlink_without_touching_original() {
    let fixture = FixtureDir::new();
    let store = LayoutStore::default();
    store.save(&fixture.0, example()).unwrap();
    let path = fixture.0.join(FILE);
    let before = fs::read(&path).unwrap();
    let side = fixture.0.join(format!("{FILE}-journal"));
    fs::write(&side, b"foreign journal").unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::read(&side).unwrap(), b"foreign journal");
    fs::remove_file(side).unwrap();
    let link = fixture.0.join("linked-original.sqlite3");
    fs::hard_link(&path, &link).unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::read(&link).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn refuses_symlink_parent_and_symlink_database() {
    use std::os::unix::fs::symlink;
    let fixture = FixtureDir::new();
    let store = LayoutStore::default();
    let actual = fixture.0.join("actual");
    fs::create_dir(&actual).unwrap();
    let alias = fixture.0.join("alias");
    symlink(&actual, &alias).unwrap();
    assert!(store.load(&alias).is_err());
    assert!(store.save(&alias, example()).is_err());
    assert!(fs::read_dir(&actual).unwrap().next().is_none());
    let reference = fixture.0.join("original");
    fs::write(&reference, b"fixture original").unwrap();
    symlink(&reference, actual.join(FILE)).unwrap();
    assert!(store.load(&actual).is_err());
    assert!(store.save(&actual, example()).is_err());
    assert_eq!(fs::read(reference).unwrap(), b"fixture original");
}

#[test]
fn rejects_oversized_database_without_opening_it_as_sqlite() {
    let fixture = FixtureDir::new();
    let store = LayoutStore::default();
    let path = fixture.0.join(FILE);
    // A sparse, bounded synthetic file stands in for unsupported oversized
    // storage. No large user file is read and no disk scanning is performed.
    fs::write(&path, b"fixture oversized sentinel").unwrap();
    let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_DB + 1).unwrap();
    drop(file);
    let before = fs::read(&path).unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert!(store.clear(&fixture.0).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn payload_bound_and_preexisting_empty_file_fail_closed() {
    let fixture = FixtureDir::new();
    let store = LayoutStore::default();
    let path = fixture.0.join(FILE);
    fs::write(&path, []).unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::metadata(&path).unwrap().len(), 0);
    // Only the isolated fixture is removed before constructing a new database.
    fs::remove_file(&path).unwrap();
    store.save(&fixture.0, example()).unwrap();
    let conn = Connection::open(&path).unwrap();
    assert!(conn
        .execute(
            "UPDATE layout SET payload=?1",
            params!["x".repeat(MAX_PAYLOAD + 1)]
        )
        .is_err());
    // Simulate external corruption bypassing constraints. Normal store never
    // disables checks. A read or replacement must refuse the invalid database.
    conn.execute_batch("PRAGMA ignore_check_constraints=ON;")
        .unwrap();
    conn.execute(
        "UPDATE layout SET payload=?1",
        params!["x".repeat(MAX_PAYLOAD + 1)],
    )
    .unwrap();
    drop(conn);
    let before = fs::read(&path).unwrap();
    assert!(store.load(&fixture.0).is_err());
    assert!(store.save(&fixture.0, example()).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}
