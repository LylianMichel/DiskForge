//! Local SQLite cache. A caller supplies only the app-owned DB path, never a renderer path.
use crate::{js_number, visualization::IndexedFile};
use diskforge_domain::{aggregate_entries, total_file_size, Entry, EntryKind, ScanStatus};
use diskforge_scanner::ScanReport;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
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
            let objects: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| INVALID)?;
            if objects != 0 {
                return Err(INVALID.into());
            }
            let tx = conn.transaction().map_err(|_| IO_ERROR)?;
            tx.execute_batch(MIGRATION).map_err(|_| IO_ERROR)?;
            tx.pragma_update(None, "user_version", 1)
                .map_err(|_| IO_ERROR)?;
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
    let tx = conn.transaction().map_err(|_| IO_ERROR)?;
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
    let conn = open(path, false, false)?;
    let meta: Option<(String, i64, i64)> = conn
        .query_row(
            "SELECT root,scanned_at,entry_count FROM scan_cache WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|_| INVALID)?;
    let Some((root, scanned_at, count)) = meta else {
        return Ok(None);
    };
    let (observed, path_bytes): (i64, i64) = conn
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
    let mut statement = conn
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
    let tx = conn.transaction().map_err(|_| IO_ERROR)?;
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
