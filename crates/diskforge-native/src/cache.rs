//! Local SQLite cache. A caller supplies only the app-owned DB path, never a renderer path.
use crate::{js_number, visualization::IndexedFile};
use diskforge_domain::{aggregate_entries, total_file_size, Entry, EntryKind, ScanStatus};
use diskforge_scanner::ScanReport;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path};

const MAX_ENTRIES: usize = 250_000;
const MAX_PATH_BYTES: usize = 64 * 1024 * 1024;
const MAX_DB_BYTES: u64 = 256 * 1024 * 1024;
const MAX_DATE: i64 = 253_402_300_800;
const MIGRATION: &str = include_str!("../../../migrations/001_scan_cache.sql");
const INVALID: &str = "Cache du scan invalide ou incompatible.";
const IO_ERROR: &str = "Impossible d’accéder au cache local.";
const SIZE_LIMIT: &str = "Scan trop volumineux pour le cache local.";

#[derive(Clone, Debug)]
pub(super) struct CacheData {
    pub root: String,
    pub scanned_at: i64,
    pub files: Vec<IndexedFile>,
    pub directories: Vec<String>,
}

impl CacheData {
    fn validate(&self) -> Result<(), String> {
        let root = Path::new(&self.root);
        if !root.is_absolute()
            || !root.components().any(|c| matches!(c, Component::Normal(_)))
            || root
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
            || self.root.len() > 32768
            || self.root.contains('\0')
            || !(0..=MAX_DATE).contains(&self.scanned_at)
        {
            return Err(INVALID.into());
        }
        let count = self.files.len() + self.directories.len();
        if count > MAX_ENTRIES {
            return Err(SIZE_LIMIT.into());
        }
        let mut path_bytes = self.root.len();
        let mut paths = HashSet::with_capacity(count);
        for path in self
            .files
            .iter()
            .map(|f| f.path.as_str())
            .chain(self.directories.iter().map(String::as_str))
        {
            let relative = Path::new(path).strip_prefix(root).map_err(|_| INVALID)?;
            if relative.as_os_str().is_empty()
                || relative
                    .components()
                    .any(|c| !matches!(c, Component::Normal(_)))
                || path.contains('\0')
                || path.len() > 32768
                || !paths.insert(Path::new(path))
            {
                return Err(INVALID.into());
            }
            path_bytes = path_bytes.checked_add(path.len()).ok_or(SIZE_LIMIT)?;
            if path_bytes > MAX_PATH_BYTES {
                return Err(SIZE_LIMIT.into());
            }
        }
        if self.files.iter().any(|f| {
            f.size.and_then(js_number).is_none()
                || f.mtime.is_some_and(|time| !(0..=MAX_DATE).contains(&time))
        }) {
            return Err(INVALID.into());
        }
        Ok(())
    }

    pub fn report(&self) -> Result<ScanReport, String> {
        self.validate()?;
        let entries = self
            .files
            .iter()
            .map(|f| Entry {
                path: f.path.clone(),
                size: f.size,
                mtime: f.mtime,
                kind: EntryKind::File,
            })
            .chain(self.directories.iter().map(|path| Entry {
                path: path.clone(),
                size: None,
                mtime: None,
                kind: EntryKind::Directory,
            }))
            .collect::<Vec<_>>();
        let root = Path::new(&self.root);
        aggregate_entries(root, &entries).map_err(|_| INVALID)?;
        total_file_size(&entries)
            .ok()
            .and_then(js_number)
            .ok_or(INVALID)?;
        Ok(ScanReport {
            root: root.to_owned(),
            status: ScanStatus::Completed,
            complete: true,
            entries,
            // Allocation is not persisted; the cached report does not claim
            // allocated disk size measured in another session.
            allocations: Vec::new(),
            issues: Vec::new(),
        })
    }
}

/// Check the fixed app database path, not paths contained in the cached report.
fn check_path(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_DB_BYTES {
                return Err(INVALID.into());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(INVALID.into());
                }
            }
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(IO_ERROR.into()),
    }
}

// The cache owns exactly the schema created by MIGRATION. Compare the
// canonical sqlite_schema records (including the expected autoindex), not
// an attacker-controlled user_version or a wildcard on object names.
type SchemaObject = (String, String, String, Option<String>);

fn schema_objects(conn: &Connection) -> Result<Vec<SchemaObject>, String> {
    let count: i64 = conn
        .query_row("SELECT count(*) FROM main.sqlite_schema", [], |row| {
            row.get(0)
        })
        .map_err(|_| INVALID)?;
    // Two tables plus the TEXT PRIMARY KEY autoindex; no other object is
    // permitted. Bound schema metadata before allocating names or DDL.
    if !(0..=3).contains(&count) {
        return Err(INVALID.into());
    }
    let oversized: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM main.sqlite_schema \
             WHERE length(CAST(type AS BLOB)) > 32 \
             OR length(CAST(name AS BLOB)) > 256 \
             OR length(CAST(tbl_name AS BLOB)) > 256 \
             OR length(CAST(sql AS BLOB)) > 8192)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| INVALID)?;
    if oversized {
        return Err(INVALID.into());
    }
    let mut statement = conn
        .prepare(
            "SELECT type,name,tbl_name,sql FROM main.sqlite_schema ORDER BY type,name,tbl_name,sql",
        )
        .map_err(|_| INVALID)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(|_| INVALID)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|_| INVALID.into())
}

fn require_schema(conn: &Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA main.user_version", [], |row| row.get(0))
        .map_err(|_| INVALID)?;
    if version != 1 {
        return Err(INVALID.into());
    }
    let expected = Connection::open_in_memory().map_err(|_| IO_ERROR)?;
    expected.execute_batch(MIGRATION).map_err(|_| IO_ERROR)?;
    if schema_objects(conn)? != schema_objects(&expected)? {
        return Err(INVALID.into());
    }
    Ok(())
}

fn open(path: &Path, write: bool, create: bool) -> Result<Connection, String> {
    let exists = check_path(path)?;
    if !exists && !create {
        return Err(IO_ERROR.into());
    }
    if create {
        let parent = path.parent().ok_or(IO_ERROR)?;
        fs::create_dir_all(parent).map_err(|_| IO_ERROR)?;
        let metadata = fs::symlink_metadata(parent).map_err(|_| IO_ERROR)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(IO_ERROR.into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(IO_ERROR.into());
            }
        }
    }
    let mut flags = OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | if write {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let mut conn = Connection::open_with_flags(path, flags).map_err(|_| IO_ERROR)?;
    conn.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA foreign_keys = ON;")
        .map_err(|_| IO_ERROR)?;
    if write {
        conn.execute_batch("PRAGMA secure_delete = ON;")
            .map_err(|_| IO_ERROR)?;
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| INVALID)?;
    match version {
        0 if create => {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| IO_ERROR)?;
            let version: i64 = tx
                .query_row("PRAGMA main.user_version", [], |row| row.get(0))
                .map_err(|_| INVALID)?;
            if version != 0 || !schema_objects(&tx)?.is_empty() {
                return Err(INVALID.into());
            }
            tx.execute_batch(MIGRATION).map_err(|_| IO_ERROR)?;
            tx.pragma_update(None, "user_version", 1)
                .map_err(|_| IO_ERROR)?;
            require_schema(&tx)?;
            tx.commit().map_err(|_| IO_ERROR)?;
        }
        1 => {}
        _ => return Err(INVALID.into()),
    }
    Ok(conn)
}

pub(super) fn save(path: &Path, data: &CacheData) -> Result<(), String> {
    // Check structure, totals and bounds before touching previously saved rows.
    let _ = data.report()?;
    let count = data.files.len() + data.directories.len();
    let mut conn = open(path, true, true)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| IO_ERROR)?;
    require_schema(&tx)?;
    tx.execute("DELETE FROM scan_cache_entry", [])
        .map_err(|_| IO_ERROR)?;
    tx.execute("DELETE FROM scan_cache", [])
        .map_err(|_| IO_ERROR)?;
    tx.execute(
        "INSERT INTO scan_cache(id,root,scanned_at,entry_count) VALUES (1,?1,?2,?3)",
        params![data.root, data.scanned_at, count as i64],
    )
    .map_err(|_| IO_ERROR)?;
    {
        let mut insert = tx
            .prepare("INSERT INTO scan_cache_entry(path,kind,size,mtime) VALUES (?1,?2,?3,?4)")
            .map_err(|_| IO_ERROR)?;
        for f in &data.files {
            insert
                .execute(params![f.path, 0, f.size.map(|s| s as i64), f.mtime])
                .map_err(|_| IO_ERROR)?;
        }
        for directory in &data.directories {
            insert
                .execute(params![
                    directory,
                    1,
                    Option::<i64>::None,
                    Option::<i64>::None
                ])
                .map_err(|_| IO_ERROR)?;
        }
    }
    tx.commit().map_err(|_| IO_ERROR.to_owned())
}

pub(super) fn load(path: &Path) -> Result<Option<CacheData>, String> {
    if !check_path(path)? {
        return Ok(None);
    }
    let mut conn = open(path, false, false)?;
    // One read snapshot for the schema, header and entries.
    let tx = conn.transaction().map_err(|_| IO_ERROR)?;
    require_schema(&tx)?;
    let meta: Option<(String, i64, i64)> = tx
        .query_row(
            "SELECT root,scanned_at,entry_count FROM scan_cache WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|_| INVALID)?;
    let Some((root, scanned_at, count)) = meta else {
        let unexpected_rows: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM scan_cache) OR EXISTS(SELECT 1 FROM scan_cache_entry)",
                [],
                |row| row.get(0),
            )
            .map_err(|_| INVALID)?;
        return if unexpected_rows {
            Err(INVALID.into())
        } else {
            Ok(None)
        };
    };
    let (observed, path_bytes): (i64, i64) = tx
        .query_row(
            "SELECT count(*),coalesce(sum(length(CAST(path AS BLOB))),0) FROM scan_cache_entry",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| INVALID)?;
    if count != observed
        || !(0..=MAX_ENTRIES as i64).contains(&count)
        || !(0..=MAX_PATH_BYTES as i64).contains(&path_bytes)
    {
        return Err(INVALID.into());
    }
    let mut data = CacheData {
        root,
        scanned_at,
        files: Vec::new(),
        directories: Vec::new(),
    };
    let mut statement = tx
        .prepare("SELECT path,kind,size,mtime FROM scan_cache_entry ORDER BY path")
        .map_err(|_| INVALID)?;
    let mut rows = statement.query([]).map_err(|_| INVALID)?;
    while let Some(row) = rows.next().map_err(|_| INVALID)? {
        let path: String = row.get(0).map_err(|_| INVALID)?;
        let kind: i64 = row.get(1).map_err(|_| INVALID)?;
        let size: Option<i64> = row.get(2).map_err(|_| INVALID)?;
        let mtime: Option<i64> = row.get(3).map_err(|_| INVALID)?;
        match kind {
            0 => data.files.push(IndexedFile {
                path,
                size: size.and_then(|n| u64::try_from(n).ok()),
                mtime,
            }),
            1 if size.is_none() => data.directories.push(path),
            _ => return Err(INVALID.into()),
        }
    }
    let _ = data.report()?;
    Ok(Some(data))
}

pub(super) fn clear(path: &Path) -> Result<(), String> {
    if !check_path(path)? {
        return Ok(());
    }
    let mut conn = open(path, true, false)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| IO_ERROR)?;
    require_schema(&tx)?;
    tx.execute("DELETE FROM scan_cache_entry", [])
        .map_err(|_| IO_ERROR)?;
    tx.execute("DELETE FROM scan_cache", [])
        .map_err(|_| IO_ERROR)?;
    tx.commit().map_err(|_| IO_ERROR.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);
    const MAX_FIXTURE_ATTEMPTS: usize = 128;

    fn allocate_fixture_dir(base: &Path, prefix: &str, seq: &AtomicU64) -> io::Result<PathBuf> {
        // Concurrent tests may observe the same clock tick. Claim the path
        // with an exclusive directory creation, never by opening an existing path.
        for _ in 0..MAX_FIXTURE_ATTEMPTS {
            let suffix = seq.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("{prefix}-{suffix}"));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "cannot allocate a unique cache fixture directory",
        ))
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let prefix = format!(
                "diskforge-cache-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            Self(
                allocate_fixture_dir(&std::env::temp_dir(), &prefix, &NEXT_FIXTURE)
                    .expect("unique cache fixture directory"),
            )
        }
        fn data(&self) -> CacheData {
            let root = self.0.join("inventaire");
            CacheData {
                root: root.to_string_lossy().into_owned(),
                scanned_at: 1700000000,
                files: vec![
                    IndexedFile {
                        path: root.join("a.txt").to_string_lossy().into_owned(),
                        size: Some(3),
                        mtime: None,
                    },
                    IndexedFile {
                        path: root.join("docs/b.txt").to_string_lossy().into_owned(),
                        size: Some(5),
                        mtime: Some(1700000000),
                    },
                ],
                directories: vec![
                    root.join("docs").to_string_lossy().into_owned(),
                    root.join("empty").to_string_lossy().into_owned(),
                ],
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn fixture_directories_are_unique_and_existing_entries_are_preserved() {
        // All deliberately colliding names live inside a newly allocated fixture.
        let owned = Fixture::new();
        let seq = AtomicU64::new(0);
        let barrier = std::sync::Barrier::new(16);
        let existing_dir = owned.0.join("same-0");
        let existing_file = owned.0.join("same-1");
        fs::create_dir(&existing_dir).unwrap();
        fs::write(existing_dir.join("sentinel"), b"untouched").unwrap();
        fs::write(&existing_file, b"regular-file").unwrap();

        let paths = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..16)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        allocate_fixture_dir(&owned.0, "same", &seq).unwrap()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(
            paths
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            paths.len()
        );
        assert_eq!(paths.len(), 16);
        assert_eq!(seq.load(Ordering::Relaxed), 18);
        assert!(paths
            .iter()
            .all(|path| path.is_dir() && path != &existing_dir && path != &existing_file));
        assert_eq!(
            fs::read(existing_dir.join("sentinel")).unwrap(),
            b"untouched"
        );
        assert_eq!(fs::read(&existing_file).unwrap(), b"regular-file");
    }

    #[test]
    fn fixture_directory_allocation_has_bounded_collision_retries() {
        let owned = Fixture::new();
        let seq = AtomicU64::new(0);
        for suffix in 0..MAX_FIXTURE_ATTEMPTS {
            fs::create_dir(owned.0.join(format!("bounded-{suffix}"))).unwrap();
        }
        let failure = allocate_fixture_dir(&owned.0, "bounded", &seq).unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(seq.load(Ordering::Relaxed), MAX_FIXTURE_ATTEMPTS as u64);
        assert_eq!(
            fs::symlink_metadata(owned.0.join(format!("bounded-{MAX_FIXTURE_ATTEMPTS}")))
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
        for suffix in 0..MAX_FIXTURE_ATTEMPTS {
            assert_eq!(
                fs::read_dir(owned.0.join(format!("bounded-{suffix}")))
                    .unwrap()
                    .count(),
                0
            );
        }

        // Only collisions are retried; another I/O error is returned immediately.
        let seq = AtomicU64::new(0);
        let missing_parent = owned.0.join("missing");
        assert_eq!(
            allocate_fixture_dir(&missing_parent, "unused", &seq)
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(seq.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn survives_reopening_and_clears_only_the_cache() {
        let fixture = Fixture::new();
        let db = fixture.0.join("cache.db");
        let data = fixture.data();
        assert!(load(&db).unwrap().is_none());
        save(&db, &data).unwrap();
        let restored = load(&db).unwrap().unwrap();
        assert_eq!(restored.scanned_at, 1700000000);
        assert_eq!(restored.files.len(), 2);
        assert!(restored.files.iter().any(|f| f.mtime.is_none()));
        assert_eq!(
            restored.report().unwrap().sizes().observed_logical_bytes,
            Some(8)
        );
        assert_eq!(restored.directories.len(), 2);
        clear(&db).unwrap();
        assert!(load(&db).unwrap().is_none());
        assert!(!Path::new(&data.root).exists()); // restoration never browses the recorded path
    }
    #[test]
    fn genuine_schema_with_orphan_entries_refuses_load_and_clears_only_cache() {
        let fixture = Fixture::new();
        let db = fixture.0.join("cache.db");
        let data = fixture.data();
        save(&db, &data).unwrap();
        // Corrupt only this owned fixture with the real migration schema.
        let connection = Connection::open(&db).unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys=OFF;")
            .unwrap();
        connection.execute("DELETE FROM scan_cache", []).unwrap();
        let orphan_count: i64 = connection
            .query_row("SELECT count(*) FROM scan_cache_entry", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(orphan_count, 4);
        drop(connection);
        assert!(load(&db).is_err());
        clear(&db).unwrap();
        assert!(load(&db).unwrap().is_none());
        let connection = open(&db, false, false).unwrap();
        let counts: (i64, i64) = connection
            .query_row(
                "SELECT (SELECT count(*) FROM scan_cache), (SELECT count(*) FROM scan_cache_entry)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(counts, (0, 0));
        drop(connection);
        save(&db, &data).unwrap();
        assert_eq!(load(&db).unwrap().unwrap().files.len(), 2);

        // A new explicit save also replaces orphan entries rather than
        // relying on the absent header's foreign-key cascade.
        let connection = Connection::open(&db).unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys=OFF;")
            .unwrap();
        connection.execute("DELETE FROM scan_cache", []).unwrap();
        drop(connection);
        assert!(load(&db).is_err());
        save(&db, &data).unwrap();
        let restored = load(&db).unwrap().unwrap();
        assert_eq!(restored.files.len(), data.files.len());
        assert_eq!(restored.directories.len(), data.directories.len());
    }

    #[test]
    fn unexpected_trigger_view_or_cascade_refuses_without_changing_database() {
        for extra in [
            "CREATE TRIGGER unexpected AFTER DELETE ON scan_cache_entry \
             BEGIN UPDATE scan_cache SET entry_count=0; END;",
            "DROP TABLE scan_cache_entry; \
             CREATE VIEW scan_cache_entry AS SELECT root AS path, id AS cache_id, \
             0 AS kind, 1 AS size, NULL AS mtime FROM scan_cache; \
             CREATE TRIGGER unexpected INSTEAD OF DELETE ON scan_cache_entry \
             BEGIN DELETE FROM scan_cache; END;",
            "CREATE TABLE unexpected(path TEXT REFERENCES scan_cache_entry(path) ON DELETE CASCADE); \
             INSERT INTO unexpected SELECT path FROM scan_cache_entry LIMIT 1;",
        ] {
            let fixture = Fixture::new();
            let db = fixture.0.join("cache.db");
            let data = fixture.data();
            save(&db, &data).unwrap();
            let connection = Connection::open(&db).unwrap();
            connection.execute_batch(extra).unwrap();
            drop(connection);
            let before = fs::read(&db).unwrap();
            assert!(load(&db).is_err());
            assert!(clear(&db).is_err());
            assert_eq!(fs::read(&db).unwrap(), before);
            assert!(save(&db, &data).is_err());
            assert_eq!(fs::read(&db).unwrap(), before);
        }
    }

    #[test]
    fn rejects_bad_snapshot_without_replacing_saved_data() {
        let fixture = Fixture::new();
        let db = fixture.0.join("cache.db");
        let mut data = fixture.data();
        save(&db, &data).unwrap();
        data.files[0].path = fixture.0.join("outside.txt").to_string_lossy().into_owned();
        assert!(save(&db, &data).is_err());
        assert_eq!(load(&db).unwrap().unwrap().files.len(), 2);
        let conn = Connection::open(&db).unwrap();
        conn.execute("UPDATE scan_cache SET entry_count=0", [])
            .unwrap();
        drop(conn);
        assert!(load(&db).is_err());
    }
}
