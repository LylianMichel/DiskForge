//! An on-demand, app-owned FileForge layout store. Persisted state is presentation
//! metadata only: it never records names, paths, native references, or permissions.
//! A renderer must obtain a fresh native root selection before applying this layout.
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::Path,
    sync::{Arc, Mutex},
};

const FILE: &str = "fileforge-layout.sqlite3";
const VERSION: u8 = 1;
const MAX_TABS: usize = 8;
const MAX_PAYLOAD: usize = 256;
const MAX_DB: u64 = 256 * 1024;
const SQL: &str = "CREATE TABLE layout(id INTEGER PRIMARY KEY CHECK(id=1), payload TEXT NOT NULL CHECK(length(CAST(payload AS BLOB)) BETWEEN 1 AND 256)) STRICT";
const ERR: &str = "Disposition FileForge locale indisponible ou invalide.";

// A private fixed-schema descriptor, never selected by the renderer. The
// existing layout file/schema remain exactly unchanged.
#[derive(Copy, Clone)]
struct StoreSpec {
    file: &'static str,
    schema: &'static str,
    max_payload: usize,
}
const LAYOUT_SPEC: StoreSpec = StoreSpec {
    file: FILE,
    schema: SQL,
    max_payload: MAX_PAYLOAD,
};
pub mod resume;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    List,
    Grid,
}

/// Tab indices, not identities. The right pane is absent when right_mode is
/// None. No serializable field can identify a directory or authorize an action.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionLayout {
    pub version: u8,
    pub tabs: Vec<LayoutMode>,
    pub active: usize,
    // Mandatory nullable field rather than an implicit serde default: a
    // malformed or different schema cannot masquerade as this version.
    #[serde(deserialize_with = "required_optional_mode")]
    pub right_mode: Option<LayoutMode>,
}

fn required_optional_mode<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LayoutMode>, D::Error> {
    Option::<LayoutMode>::deserialize(deserializer)
}

impl SessionLayout {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.version != VERSION
            || self.tabs.is_empty()
            || self.tabs.len() > MAX_TABS
            || self.active >= self.tabs.len()
        {
            return Err(ERR.into());
        }
        Ok(())
    }
}

fn err<T>(_: T) -> String {
    ERR.into()
}

fn exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ERR.into()),
    }
}

fn ordinary(path: &Path, directory: bool) -> Result<(), String> {
    let m = fs::symlink_metadata(path).map_err(err)?;
    if m.file_type().is_symlink()
        || if directory {
            !m.is_dir()
        } else {
            !m.is_file() || m.len() > MAX_DB
        }
    {
        return Err(ERR.into());
    }
    #[cfg(unix)]
    if !directory {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(ERR.into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if crate::path_policy::forbidden_content_attributes(m.file_attributes()) {
            return Err(ERR.into());
        }
    }
    Ok(())
}

fn prepare_directory(dir: &Path, create: bool, spec: StoreSpec) -> Result<bool, String> {
    if !dir.is_absolute() {
        return Err(ERR.into());
    }
    // Same fixed app directory policy as the shared SQLite stores. New
    // directories are created only after an explicit save, never by load.
    for ancestor in dir.ancestors() {
        if exists(ancestor)? {
            let metadata = fs::symlink_metadata(ancestor).map_err(err)?;
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(ERR.into());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    return Err(ERR.into());
                }
            }
        }
    }
    if !exists(dir)? {
        if !create {
            return Ok(false);
        }
        fs::create_dir_all(dir).map_err(err)?;
    }
    ordinary(dir, true)?;
    for suffix in ["-journal", "-wal", "-shm"] {
        if exists(&dir.join(format!("{}{suffix}", spec.file)))? {
            return Err(ERR.into());
        }
    }
    Ok(true)
}

fn open(
    dir: &Path,
    write: bool,
    create: bool,
    spec: StoreSpec,
) -> Result<Option<(Connection, fs::File)>, String> {
    if !prepare_directory(dir, create, spec)? {
        return Ok(None);
    }
    let path = dir.join(spec.file);
    let created = if exists(&path)? {
        ordinary(&path, false)?;
        false
    } else if create {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path).map_err(err)?;
        true
    } else {
        return Ok(None);
    };

    // An ordinary single-link handle guards the fixed path throughout use,
    // with no delete sharing on Windows. Same-user concurrent filesystem
    // tampering is not an authorization boundary.
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };
        options
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    let guard = options.open(&path).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let actual = guard.metadata().map_err(err)?;
        let named = fs::symlink_metadata(&path).map_err(err)?;
        if !actual.is_file()
            || actual.nlink() != 1
            || actual.len() > MAX_DB
            || (actual.dev(), actual.ino()) != (named.dev(), named.ino())
            || named.file_type().is_symlink()
        {
            return Err(ERR.into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(guard.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || crate::path_policy::forbidden_content_attributes(info.dwFileAttributes)
            || info.dwFileAttributes & 0x10 != 0
            || guard.metadata().map_err(err)?.len() > MAX_DB
        {
            return Err(ERR.into());
        }
    }

    let mut conn = Connection::open_with_flags(
        path,
        (if write {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        }) | OpenFlags::SQLITE_OPEN_NOFOLLOW
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(err)?;
    conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA busy_timeout=1000;")
        .map_err(err)?;

    let version: u8 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    if created {
        if version != 0 {
            return Err(ERR.into());
        }
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let objects: i64 = tx
            .query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))
            .map_err(err)?;
        if objects != 0 {
            return Err(ERR.into());
        }
        tx.execute_batch(&format!("{}; PRAGMA user_version=1;", spec.schema))
            .map_err(err)?;
        tx.commit().map_err(err)?;
    } else if version != VERSION {
        return Err(ERR.into());
    }
    // Verify exact expected schema, integrity and page limits before accepting
    // a persisted layout. No triggers, other tables, or future migrations.
    let page_size: i64 = conn
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .map_err(err)?;
    let pages: i64 = conn
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .map_err(err)?;
    if page_size != 4096 || pages < 1 || pages > MAX_DB as i64 / page_size {
        return Err(ERR.into());
    }
    let actual = {
        let mut q = conn
            .prepare("SELECT sql FROM sqlite_schema ORDER BY name")
            .map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)?
    };
    if actual != [spec.schema] {
        return Err(ERR.into());
    }
    let integrity: String = conn
        .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))
        .map_err(err)?;
    if integrity != "ok" {
        return Err(ERR.into());
    }
    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .map_err(err)?;
    if journal != "delete" {
        return Err(ERR.into());
    }
    if write {
        conn.execute_batch(
            "PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA max_page_count=64;",
        )
        .map_err(err)?;
    } else {
        conn.execute_batch("PRAGMA query_only=ON;").map_err(err)?;
    }
    Ok(Some((conn, guard)))
}

fn read_payload(conn: &Connection, spec: StoreSpec) -> Result<Option<String>, String> {
    let count: i64 = conn
        .query_row("SELECT count(*) FROM layout", [], |r| r.get(0))
        .map_err(err)?;
    if count > 1 {
        return Err(ERR.into());
    }
    let row: Option<(i64, Option<String>)> = conn
        .query_row(
            "SELECT length(CAST(payload AS BLOB)), CASE WHEN length(CAST(payload AS BLOB)) <= ?1 THEN payload ELSE NULL END FROM layout WHERE id=1",
            params![spec.max_payload as i64],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional().map_err(err)?;
    if count == 0 && row.is_none() {
        return Ok(None);
    }
    let Some((length, Some(payload))) = row else {
        return Err(ERR.into());
    };
    if length <= 0 || length as usize != payload.len() {
        return Err(ERR.into());
    }
    Ok(Some(payload))
}
fn read(conn: &Connection) -> Result<Option<SessionLayout>, String> {
    let Some(payload) = read_payload(conn, LAYOUT_SPEC)? else {
        return Ok(None);
    };
    let layout: SessionLayout = serde_json::from_str(&payload).map_err(err)?;
    layout.validate()?;
    Ok(Some(layout))
}

/// The Tauri adapter supplies its app-owned directory, never a renderer path.
/// Serialization excludes concurrent app requests; no connection and no root
/// handles are held between calls. Loading a missing layout creates nothing.
#[derive(Clone, Default)]
pub struct LayoutStore {
    lock: Arc<Mutex<()>>,
}
impl LayoutStore {
    pub fn load(&self, app_dir: &Path) -> Result<Option<SessionLayout>, String> {
        let _lock = self.lock.lock().map_err(err)?;
        let Some((conn, _guard)) = open(app_dir, false, false, LAYOUT_SPEC)? else {
            return Ok(None);
        };
        read(&conn)
    }

    pub fn save(&self, app_dir: &Path, layout: SessionLayout) -> Result<(), String> {
        layout.validate()?;
        let payload = serde_json::to_string(&layout).map_err(err)?;
        if payload.len() > MAX_PAYLOAD {
            return Err(ERR.into());
        }
        let _lock = self.lock.lock().map_err(err)?;
        let (mut conn, _guard) = open(app_dir, true, true, LAYOUT_SPEC)?.ok_or(ERR)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        // Never silently replace corrupt or incompatible previous metadata.
        read(&tx)?;
        tx.execute(
            "INSERT INTO layout VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",
            params![payload],
        ).map_err(err)?;
        tx.commit().map_err(err)
    }

    pub fn clear(&self, app_dir: &Path) -> Result<(), String> {
        let _lock = self.lock.lock().map_err(err)?;
        let Some((mut conn, _guard)) = open(app_dir, true, false, LAYOUT_SPEC)? else {
            return Ok(());
        };
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        read(&tx)?;
        tx.execute("DELETE FROM layout WHERE id=1", [])
            .map_err(err)?;
        tx.commit().map_err(err)
    }
}

#[cfg(test)]
mod tests;
