//! Journal local et orchestration de transfert : ne supprime jamais la source.
use super::*;
#[cfg(any(windows, test))]
use rusqlite::params;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde::Serialize;
use std::path::Path;

#[cfg(any(windows, test))]
const MAX_JOURNAL_ROWS: i64 = 20_000;
const SELECT: &str = "SELECT id, source, destination, total_bytes, copied_bytes, status, partial_name, sha256, error, updated_at, origin FROM transfers";
const LEGACY_SQL: &str = "CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL);";
const CURRENT_SQL: &str = "CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL,
                  origin TEXT NOT NULL DEFAULT 'unknown' CHECK(origin IN ('unknown','syncforge_distinct')));";
const MIGRATE_SQL: &str = "ALTER TABLE transfers ADD COLUMN origin TEXT NOT NULL DEFAULT 'unknown' CHECK(origin IN ('unknown','syncforge_distinct'));";
const ERR: &str = "Journal local indisponible ou invalide.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferOrigin {
    Unknown,
    SyncForgeDistinct,
}
impl TransferOrigin {
    #[cfg(any(windows, test))]
    fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::SyncForgeDistinct => "syncforge_distinct",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferRecord {
    pub id: u64,
    pub source: String,
    pub destination: String,
    pub total_bytes: u64,
    pub copied_bytes: u64,
    pub status: String,
    pub partial_name: Option<String>,
    pub sha256: Option<String>,
    pub error: Option<String>,
    pub updated_at: i64,
    pub origin: TransferOrigin,
    /// Ephemeral native worker observation; never persisted nor used as authorization.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<TransferPhase>,
}

#[cfg(any(windows, test))]
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| d.as_secs().try_into().ok())
        .unwrap_or_default()
}

fn read_u64(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let n: i64 = row.get(index)?;
    if n < 0 || n as u64 > crate::JS_MAX {
        return Err(rusqlite::Error::IntegralValueOutOfRange(index, n));
    }
    Ok(n as u64)
}
fn row_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<TransferRecord> {
    Ok(TransferRecord {
        id: read_u64(row, 0)?,
        source: row.get(1)?,
        destination: row.get(2)?,
        total_bytes: read_u64(row, 3)?,
        copied_bytes: read_u64(row, 4)?,
        status: row.get(5)?,
        partial_name: row.get(6)?,
        sha256: row.get(7)?,
        error: row.get(8)?,
        updated_at: row.get(9)?,
        phase: None,
        origin: match row.get::<_, String>(10)?.as_str() {
            "unknown" => TransferOrigin::Unknown,
            "syncforge_distinct" => TransferOrigin::SyncForgeDistinct,
            _ => return Err(rusqlite::Error::InvalidQuery),
        },
    })
}

// Only main and an empty TEMP namespace are permitted on a journal
// connection. Unqualified SQL in existing journal methods must not resolve
// to an attached or shadow table.
type SchemaObject = (String, String, String, Option<String>);

fn require_namespaces(conn: &Connection) -> Result<(), String> {
    let mut databases = conn.prepare("PRAGMA database_list").map_err(|_| ERR)?;
    let names = databases
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|_| ERR)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ERR)?;
    if !names.iter().any(|name| name == "main")
        || names.iter().any(|name| name != "main" && name != "temp")
    {
        return Err(ERR.into());
    }
    let temp_count: i64 = conn
        .query_row("SELECT count(*) FROM temp.sqlite_schema", [], |row| {
            row.get(0)
        })
        .map_err(|_| ERR)?;
    if temp_count != 0 {
        return Err(ERR.into());
    }
    Ok(())
}

fn schema_objects(conn: &Connection) -> Result<Vec<SchemaObject>, String> {
    require_namespaces(conn)?;
    let count: i64 = conn
        .query_row("SELECT count(*) FROM main.sqlite_schema", [], |row| {
            row.get(0)
        })
        .map_err(|_| ERR)?;
    if !(0..=2).contains(&count) {
        return Err(ERR.into());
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
        .map_err(|_| ERR)?;
    if oversized {
        return Err(ERR.into());
    }
    let mut statement = conn
        .prepare(
            "SELECT type,name,tbl_name,sql FROM main.sqlite_schema ORDER BY type,name,tbl_name,sql",
        )
        .map_err(|_| ERR)?;
    let rows = statement
        .query_map([], |row| {
            let sql: Option<String> = row.get(3)?;
            // Preserve the historical legacy whitespace-insensitive comparison.
            // These fixed DDL literals contain no whitespace within quoted values.
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                sql.map(|value| value.split_whitespace().collect::<Vec<_>>().join(" ")),
            ))
        })
        .map_err(|_| ERR)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|_| ERR.into())
}

fn schema_version(conn: &Connection) -> Result<i64, String> {
    conn.query_row("PRAGMA main.user_version", [], |row| row.get(0))
        .map_err(|_| ERR.into())
}

fn require_schema(conn: &Connection, version: i64) -> Result<(), String> {
    if schema_version(conn)? != version {
        return Err(ERR.into());
    }
    let actual = schema_objects(conn)?;
    if version == 0 {
        return if actual.is_empty() {
            Ok(())
        } else {
            Err(ERR.into())
        };
    }
    let expected = Connection::open_in_memory().map_err(|_| ERR)?;
    match version {
        1 => expected.execute_batch(LEGACY_SQL).map_err(|_| ERR)?,
        2 => expected.execute_batch(CURRENT_SQL).map_err(|_| ERR)?,
        _ => return Err(ERR.into()),
    }
    if actual == schema_objects(&expected)? {
        return Ok(());
    }
    if version == 2 {
        // The ALTER migration produces a different canonical SQL string.
        // Generate the exact second supported layout independently.
        let migrated = Connection::open_in_memory().map_err(|_| ERR)?;
        migrated.execute_batch(LEGACY_SQL).map_err(|_| ERR)?;
        migrated.execute_batch(MIGRATE_SQL).map_err(|_| ERR)?;
        if actual == schema_objects(&migrated)? {
            return Ok(());
        }
    }
    Err(ERR.into())
}

pub(crate) struct Journal(Connection);
impl Journal {
    #[cfg(test)]
    pub(super) fn fixture_refuse_publication_record(&self) {
        // Inject a real SQLite failure only in the isolated test connection.
        // A successful filesystem publication must not become a false receipt.
        self.0
            .execute_batch(
                "CREATE TEMP TRIGGER fixture_fail_publication BEFORE UPDATE ON main.transfers
             WHEN NEW.status='published' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )
            .unwrap();
    }

    pub(crate) fn new(mut connection: Connection) -> Result<Self, String> {
        connection
            .execute_batch(
                "PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL; PRAGMA busy_timeout=2000;",
            )
            .map_err(|_| ERR)?;
        require_namespaces(&connection)?;
        // Refuse the schema before changing the persistent journal mode.
        // Revalidate inside the later write transaction before mutation.
        {
            let tx = connection.transaction().map_err(|_| ERR)?;
            require_schema(&tx, schema_version(&tx)?)?;
            tx.commit().map_err(|_| ERR)?;
        }
        connection
            .execute_batch("PRAGMA journal_mode=DELETE;")
            .map_err(|_| ERR)?;
        // Validate and migrate with the same write reservation.
        {
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| ERR)?;
            let version = schema_version(&tx)?;
            require_schema(&tx, version)?;
            match version {
                0 => tx.execute_batch(CURRENT_SQL).map_err(|_| ERR)?,
                1 => tx.execute_batch(MIGRATE_SQL).map_err(|_| ERR)?,
                2 => {}
                _ => return Err(ERR.into()),
            }
            if version != 2 {
                tx.pragma_update(None, "user_version", 2).map_err(|_| ERR)?;
                require_schema(&tx, 2)?;
            }
            tx.commit().map_err(|_| ERR)?;
        }
        Ok(Self(connection))
    }

    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        // Fixed app-owned path, not chosen by the renderer.
        let parent = path.parent().ok_or(ERR)?;
        std::fs::create_dir_all(parent).map_err(|_| ERR)?;
        let parent_meta = std::fs::symlink_metadata(parent).map_err(|_| ERR)?;
        if !parent_meta.is_dir() || parent_meta.file_type().is_symlink() {
            return Err(ERR.into());
        }
        match std::fs::symlink_metadata(path) {
            Ok(m) if !m.is_file() || m.file_type().is_symlink() || m.len() > 64 * 1024 * 1024 => {
                return Err(ERR.into())
            }
            #[cfg(windows)]
            Ok(m) if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 => {
                return Err(ERR.into())
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(ERR.into()),
        }
        #[cfg(windows)]
        if std::os::windows::fs::MetadataExt::file_attributes(&parent_meta) & 0x400 != 0 {
            return Err(ERR.into());
        }
        Self::new(
            Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_WRITE
                    | OpenFlags::SQLITE_OPEN_CREATE
                    | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )
            .map_err(|_| ERR)?,
        )
    }

    #[cfg(any(windows, test))]
    pub(crate) fn plan(
        &self,
        source: &str,
        destination: &str,
        total: u64,
    ) -> Result<TransferRecord, String> {
        self.plan_with_origin(source, destination, total, TransferOrigin::Unknown)
    }

    #[cfg(any(windows, test))]
    pub(crate) fn plan_with_origin(
        &self,
        source: &str,
        destination: &str,
        total: u64,
        origin: TransferOrigin,
    ) -> Result<TransferRecord, String> {
        if source.is_empty()
            || destination.is_empty()
            || source.len() > 32768
            || destination.len() > 32768
            || total > crate::JS_MAX
        {
            return Err(ERR.into());
        }
        let count: i64 = self
            .0
            .query_row("SELECT count(*) FROM transfers", [], |r| r.get(0))
            .map_err(|_| ERR)?;
        if count >= MAX_JOURNAL_ROWS {
            return Err("Journal plein : archive manuelle nécessaire.".into());
        }
        self.0.execute("INSERT INTO transfers(source,destination,total_bytes,copied_bytes,status,updated_at,origin) VALUES(?1,?2,?3,0,'planned',?4,?5)",params![source,destination,total as i64,now(),origin.as_str()]).map_err(|_| ERR)?;
        self.get(self.0.last_insert_rowid() as u64)
    }

    #[cfg(any(windows, test))]
    pub(crate) fn get(&self, id: u64) -> Result<TransferRecord, String> {
        self.0
            .query_row(
                &format!("{SELECT} WHERE id=?1"),
                params![i64::try_from(id).map_err(|_| ERR)?],
                row_record,
            )
            .map_err(|_| ERR.into())
    }

    pub(crate) fn recent(&self) -> Result<Vec<TransferRecord>, String> {
        let mut stmt = self
            .0
            .prepare(&format!("{SELECT} ORDER BY id DESC LIMIT 100"))
            .map_err(|_| ERR)?;
        let rows = stmt.query_map([], row_record).map_err(|_| ERR)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|_| ERR.into())
    }

    pub(crate) fn recent_sync(&self) -> Result<Vec<TransferRecord>, String> {
        let mut stmt = self
            .0
            .prepare(&format!(
                "{SELECT} WHERE origin='syncforge_distinct' ORDER BY id DESC LIMIT 100"
            ))
            .map_err(|_| ERR)?;
        let rows = stmt.query_map([], row_record).map_err(|_| ERR)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|_| ERR.into())
    }

    #[cfg(any(windows, test))]
    fn save(&self, record: &mut TransferRecord) -> Result<(), String> {
        record.updated_at = now();
        let n=self.0.execute("UPDATE transfers SET copied_bytes=?2,status=?3,partial_name=?4,sha256=?5,error=?6,updated_at=?7 WHERE id=?1",params![record.id as i64,record.copied_bytes as i64, record.status,record.partial_name,record.sha256,record.error,record.updated_at]).map_err(|_| ERR)?;
        if n != 1 {
            return Err(ERR.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod schema_boundary_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(std::path::PathBuf);

    impl Fixture {
        fn new() -> Self {
            let time = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            for _ in 0..128 {
                let seq = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "diskforge-journal-schema-{}-{time}-{seq}",
                    std::process::id()
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("fixture directory: {:?}", error.kind()),
                }
            }
            panic!("fixture directory exhausted")
        }

        fn db(&self) -> std::path::PathBuf {
            self.0.join("journal.sqlite3")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            // Fixed private fixture filenames; never recursively remove paths.
            let _ = std::fs::remove_file(self.db());
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn exact_new_and_migrated_v1_journals_keep_history_and_identity() {
        let direct = Journal::new(Connection::open_in_memory().unwrap()).unwrap();
        let direct_row = direct.plan("fixture-a", "fixture-b", 3).unwrap();
        assert_eq!(direct_row.status, "planned");

        let legacy = Connection::open_in_memory().unwrap();
        legacy.execute_batch(LEGACY_SQL).unwrap();
        legacy.execute_batch(
            "PRAGMA user_version=1; INSERT INTO transfers(id,source,destination,total_bytes,copied_bytes,status,updated_at) VALUES(7,'fixture-old','fixture-dest',3,0,'planned',1);"
        ).unwrap();
        let migrated = Journal::new(legacy).unwrap();
        let old = migrated.get(7).unwrap();
        assert_eq!(old.source, "fixture-old");
        assert_eq!(old.origin, TransferOrigin::Unknown);
        let fresh = migrated.plan("fixture-new", "fixture-target", 2).unwrap();
        assert_eq!(fresh.id, 8);
        assert_eq!(migrated.recent().unwrap().len(), 2);
    }

    #[test]
    fn extra_schema_objects_refuse_reopen_without_changing_owned_fixture() {
        for extra in [
            "CREATE TRIGGER sqliteX AFTER INSERT ON transfers BEGIN UPDATE transfers SET status='failed' WHERE id=NEW.id; END;",
            "CREATE TABLE unexpected(id INTEGER REFERENCES transfers(id) ON DELETE CASCADE);",
            "CREATE VIEW unexpected AS SELECT id FROM transfers;",
        ] {
            let fixture = Fixture::new();
            let path = fixture.db();
            let journal = Journal::open(&path).unwrap();
            journal.plan("fixture-a", "fixture-b", 3).unwrap();
            drop(journal);
            let connection = Connection::open(&path).unwrap();
            connection.execute_batch(extra).unwrap();
            drop(connection);
            let before = std::fs::read(&path).unwrap();
            assert!(Journal::open(&path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
    }

    #[test]
    fn temporary_or_attached_shadow_namespace_refuses() {
        for extra in [
            "CREATE TEMP TABLE transfers(id INTEGER);",
            "ATTACH DATABASE ':memory:' AS other;",
        ] {
            let connection = Connection::open_in_memory().unwrap();
            connection.execute_batch(extra).unwrap();
            assert!(Journal::new(connection).is_err());
        }
    }
}

/// Reuse the transfer journal's existing SQLite format and durability on a
/// distinct, native-owned HomeCloud maintenance file. Do not mix these
/// redacted observations with the ordinary copy/restore journal. No origin
/// migration, path, account, token, remote identifier, or digest is persisted.
#[cfg(any(windows, test))]
const REMOTE_JOURNAL_NAME: &str = "homecloud-restore-journal.sqlite3";
#[cfg(any(windows, test))]
const REMOTE_SOURCE: &str = "homecloud_remote_download";
#[cfg(any(windows, test))]
const REMOTE_DESTINATION: &str = "native_selected_destination";
#[cfg(any(windows, test))]
const REMOTE_PART_INTENT: &str = ".diskforge-homecloud-restore.part";

/// No production constructor: the writable SQLite path capability of a
/// future app-owned HomeCloud host is not yet attested. Only fresh isolated
/// test fixtures can construct this dormant journal. Its held file handle
/// outlives the connection; no existing DB is ever opened writable here.
#[cfg(any(windows, test))]
pub(super) struct RemoteRestoreJournal {
    journal: Journal,
    _fixture_file: std::fs::File,
}

#[cfg(test)]
fn remote_fixture_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || !safe_display_path(path)
        || path.file_name().and_then(|name| name.to_str()) != Some(REMOTE_JOURNAL_NAME)
    {
        return Err(ERR.into());
    }
    let parent = path.parent().ok_or(ERR)?;
    // Every existing ancestor must be ordinary. The tests allocate their
    // own private root; a name alone does not grant filesystem authority.
    for ancestor in parent.ancestors() {
        let metadata = std::fs::symlink_metadata(ancestor).map_err(|_| ERR)?;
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if std::fs::symlink_metadata(parent).map_err(|_| ERR)?.mode() & 0o777 != 0o700 {
            return Err(ERR.into());
        }
    }
    for suffix in ["-journal", "-wal", "-shm"] {
        let sidecar = parent.join(format!("{REMOTE_JOURNAL_NAME}{suffix}"));
        match std::fs::symlink_metadata(sidecar) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            _ => return Err(ERR.into()),
        }
    }
    Ok(())
}

#[cfg(test)]
fn remote_fixture_file(path: &Path, create: bool) -> Result<std::fs::File, String> {
    remote_fixture_path(path)?;
    if !create {
        let metadata = std::fs::symlink_metadata(path).map_err(|_| ERR)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(ERR.into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if crate::path_policy::forbidden_content_attributes(metadata.file_attributes()) {
                return Err(ERR.into());
            }
        }
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    if create {
        // Atomic exclusive creation; a pre-existing regular file, alias,
        // reparse point or symlink is refused before SQLite is called.
        options.write(true).create_new(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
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
    let file = options.open(path).map_err(|_| ERR)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata().map_err(|_| ERR)?;
        let observed = std::fs::symlink_metadata(path).map_err(|_| ERR)?;
        if !meta.is_file()
            || !observed.is_file()
            || observed.file_type().is_symlink()
            || meta.nlink() != 1
            || observed.nlink() != 1
            || meta.mode() & 0o777 != 0o600
            || (meta.dev(), meta.ino()) != (observed.dev(), observed.ino())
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
        // SAFETY: held file handle and writable fixed-size structure.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || crate::path_policy::forbidden_content_attributes(info.dwFileAttributes)
            || info.dwFileAttributes & 0x10 != 0
        {
            return Err(ERR.into());
        }
    }
    if file.metadata().map_err(|_| ERR)?.len() > 64 * 1024 * 1024
        || (create && file.metadata().map_err(|_| ERR)?.len() != 0)
    {
        return Err(ERR.into());
    }
    Ok(file)
}

#[cfg(any(windows, test))]
impl RemoteRestoreJournal {
    #[cfg(test)]
    pub(super) fn fixture_create_new(path: &Path) -> Result<Self, String> {
        let file = remote_fixture_file(path, true)?;
        // This is a new exclusively created file in a synthetic private
        // directory. Do not pass an existing DB to Journal::open/new.
        // On Windows the held handle denies delete sharing. A production
        // SQLite VFS/path-capability proof (including same-UID races) is
        // deliberately not claimed; this constructor is test-only.
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(|_| ERR)?;
        // A nonempty or versioned DB cannot enter Journal::new here.
        // In particular, never invoke the shared legacy migration.
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| ERR)?;
        let objects: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )
            .map_err(|_| ERR)?;
        if version != 0 || objects != 0 {
            return Err(ERR.into());
        }
        let journal = Journal::new(connection)?;
        Ok(Self {
            journal,
            _fixture_file: file,
        })
    }

    /// Read-only inspection of a completed synthetic fixture. No schema
    /// creation, migration, PRAGMA journal mode change, WAL or replay.
    #[cfg(test)]
    pub(super) fn fixture_read_rows(path: &Path) -> Result<Vec<TransferRecord>, String> {
        use std::io::Read;
        let mut file = remote_fixture_file(path, false)?;
        // SQLite read-only mode can still need WAL/SHM sidecars for a WAL
        // database. Refuse non-rollback journal versions before SQLite opens.
        let mut header = [0u8; 100];
        file.read_exact(&mut header).map_err(|_| ERR)?;
        if &header[..16] != b"SQLite format 3\0" || header[18] != 1 || header[19] != 1 {
            return Err(ERR.into());
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(|_| ERR)?;
        connection
            .execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
            .map_err(|_| ERR)?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| ERR)?;
        if version != 2 {
            return Err(ERR.into());
        }
        let objects: i64 = connection.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' AND NOT (type='table' AND name='transfers')",
            [], |r| r.get(0),
        ).map_err(|_| ERR)?;
        if objects != 0 {
            return Err(ERR.into());
        }
        let mut columns = connection
            .prepare("PRAGMA table_info(transfers)")
            .map_err(|_| ERR)?;
        let names = columns
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|_| ERR)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| ERR)?;
        if names
            != [
                "id",
                "source",
                "destination",
                "total_bytes",
                "copied_bytes",
                "status",
                "partial_name",
                "sha256",
                "error",
                "updated_at",
                "origin",
            ]
        {
            return Err(ERR.into());
        }
        let foreign: i64 = connection.query_row(
            "SELECT count(*) FROM transfers WHERE source!=?1 OR destination!=?2 OR origin!='unknown' OR sha256 IS NOT NULL",
            params![REMOTE_SOURCE, REMOTE_DESTINATION], |r| r.get(0),
        ).map_err(|_| ERR)?;
        if foreign != 0 {
            return Err(ERR.into());
        }
        let mut query = connection
            .prepare(&format!("{SELECT} ORDER BY id DESC LIMIT 100"))
            .map_err(|_| ERR)?;
        let rows = query.query_map([], row_record).map_err(|_| ERR)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|_| ERR.into())
    }

    pub(super) fn begin(&self, total: u64) -> Result<RemoteRestoreAttempt<'_>, String> {
        let record = self
            .journal
            .plan(REMOTE_SOURCE, REMOTE_DESTINATION, total)?;
        let mut attempt = RemoteRestoreAttempt {
            journal: &self.journal,
            id: record.id,
            total,
            status: "planned",
            copied: 0,
        };
        // Persist intent before creating any part. No journal entry can
        // ever act as authority for the local destination or remote data.
        attempt.transition("copying", 0, true, None)?;
        Ok(attempt)
    }

    #[cfg(test)]
    pub(super) fn fixture_rows(&self) -> Vec<TransferRecord> {
        self.journal.recent().unwrap()
    }

    #[cfg(test)]
    pub(super) fn fixture_refuse_verification_record(&self) {
        self.journal
            .0
            .execute_batch(
                "CREATE TEMP TRIGGER fixture_fail_verification BEFORE UPDATE ON main.transfers
             WHEN NEW.status='verified' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )
            .unwrap();
    }

    #[cfg(test)]
    pub(super) fn fixture_refuse_publication_record(&self) {
        self.journal.fixture_refuse_publication_record();
    }
}

/// A consumed, single-use attempt; no API to resume by an existing ID.
/// The CAS also refuses a stale observation or a second terminal update.
#[cfg(any(windows, test))]
pub(super) struct RemoteRestoreAttempt<'a> {
    journal: &'a Journal,
    id: u64,
    total: u64,
    status: &'static str,
    copied: u64,
}

#[cfg(any(windows, test))]
impl RemoteRestoreAttempt<'_> {
    fn transition(
        &mut self,
        status: &'static str,
        copied: u64,
        part_intended: bool,
        error: Option<&'static str>,
    ) -> Result<(), String> {
        let part = part_intended.then_some(REMOTE_PART_INTENT);
        let changed = self.journal.0.execute(
            "UPDATE transfers SET copied_bytes=?2,status=?3,partial_name=?4,error=?5,updated_at=?6
             WHERE id=?1 AND status=?7 AND copied_bytes=?8 AND total_bytes=?9 AND source=?10 AND destination=?11
             AND origin='unknown' AND sha256 IS NULL AND error IS NULL",
            params![self.id as i64, copied as i64, status, part, error, now(),
                    self.status, self.copied as i64, self.total as i64, REMOTE_SOURCE, REMOTE_DESTINATION],
        ).map_err(|_| ERR)?;
        if changed != 1 {
            return Err(ERR.into());
        }
        self.status = status;
        self.copied = copied;
        Ok(())
    }

    /// The caller has successfully re-read the entire staged file with the
    /// independently expected digest. Do not persist the sensitive digest:
    /// ordinary journal reports cannot treat this row as a restore candidate.
    pub(super) fn verified(&mut self) -> Result<(), String> {
        if self.status != "copying" {
            return Err(ERR.into());
        }
        self.transition("verified", self.total, true, None)
    }

    pub(super) fn refused(mut self, cancelled: bool) -> Result<(), String> {
        if self.status != "copying" {
            return Err(ERR.into());
        }
        self.transition(
            if cancelled { "interrupted" } else { "failed" },
            0,
            false,
            Some("Refus avant création du partiel."),
        )
    }

    /// Do not invent failure rollback or claim a verified part still exists.
    /// Keep a nonterminal, manual-review state plus a static reason.
    pub(super) fn uncertain(mut self) -> Result<(), String> {
        if !matches!(self.status, "copying" | "verified") {
            return Err(ERR.into());
        }
        self.transition(
            self.status,
            self.copied,
            true,
            Some("Résultat non confirmé."),
        )
    }

    pub(super) fn published(mut self) -> Result<u64, String> {
        if self.status != "verified" {
            return Err(ERR.into());
        }
        self.transition("published", self.total, false, None)?;
        Ok(self.id)
    }
}

#[cfg(any(windows, test))]
#[derive(Debug)]
pub(super) struct PublicationOutcomeUnknown;

#[cfg(any(windows, test))]
impl std::fmt::Display for PublicationOutcomeUnknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Publication incertaine : attente du noyau impossible")
    }
}

#[cfg(any(windows, test))]
impl std::error::Error for PublicationOutcomeUnknown {}

#[cfg(any(windows, test))]
fn describe(error: &io::Error) -> String {
    format!("{:?} : {}", error.kind(), error)
        .chars()
        .take(500)
        .collect()
}
#[cfg(any(windows, test))]
use crate::path_policy::unsafe_confirmation_char as unsafe_display_char;

/// Confirmation must faithfully display the entire chosen path, including
/// parent components. Refuse non-UTF-8 and bidi/control spoofing.
#[cfg(any(windows, test))]
pub(crate) fn safe_display_path(path: &Path) -> bool {
    path.to_str()
        .is_some_and(|value| !value.is_empty() && !value.chars().any(unsafe_display_char))
}

#[cfg(any(windows, test))]
pub(crate) fn safe_name(name: &str) -> bool {
    if name.is_empty()
        || name.encode_utf16().count() > 255
        || name.to_ascii_lowercase().starts_with(".diskforge-")
        || name.ends_with('.')
        || name.ends_with(' ')
        || name
            .chars()
            .any(|c| unsafe_display_char(c) || "<>:\"/\\|?*~".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !((stem.starts_with("COM") || stem.starts_with("LPT"))
        && matches!(
            stem.get(3..),
            Some("0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        ))
}
#[cfg(any(windows, test))]
pub(crate) fn require_absent(dir: &Dir, name: &str) -> io::Result<()> {
    if !safe_name(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Nom final non autorisé",
        ));
    }
    match dir.symlink_metadata(name) {
        Ok(_) => Err(io::Error::from(io::ErrorKind::AlreadyExists)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Explicit refusal before creating a partial. Same durable row/state machine.
#[cfg(any(windows, test))]
pub(crate) fn fail_preflight(
    journal: &Journal,
    mut record: TransferRecord,
    error: &str,
    cancelled: bool,
) -> Result<TransferRecord, String> {
    if record.status != "planned"
        || record.copied_bytes != 0
        || record.partial_name.is_some()
        || record.sha256.is_some()
    {
        return Err("État préflight invalide.".into());
    }
    record.status = if cancelled { "interrupted" } else { "failed" }.into();
    record.error = Some(error.into());
    journal.save(&mut record)?;
    Ok(record)
}
#[cfg(any(windows, test))]
pub(crate) fn execute_with_publisher(
    journal: &Journal,
    record: TransferRecord,
    source: &mut File,
    destination: &Dir,
    final_name: &str,
    available: u64,
    cancel: &CancellationToken,
    progress: impl FnMut(CopyProgress),
    publish: impl FnOnce(&mut PartialCopy, &Dir, &str) -> io::Result<()>,
) -> Result<TransferRecord, String> {
    execute_with_pause(
        journal,
        record,
        source,
        destination,
        final_name,
        available,
        cancel,
        None,
        |_, _, _| Ok(()),
        progress,
        |_, _, _| Ok(()),
        publish,
    )
}
#[cfg(any(windows, test))]
pub(super) fn execute_with_pause(
    journal: &Journal,
    mut record: TransferRecord,
    source: &mut File,
    destination: &Dir,
    final_name: &str,
    available: u64,
    cancel: &CancellationToken,
    pause: Option<&super::pause::PauseControl>,
    revalidate: impl FnMut(&File, &Dir, Option<(&File, &str, u64)>) -> io::Result<()>,
    progress: impl FnMut(CopyProgress),
    pre_publish: impl FnOnce(&mut PartialCopy, &Dir, &str) -> io::Result<()>,
    publish: impl FnOnce(&mut PartialCopy, &Dir, &str) -> io::Result<()>,
) -> Result<TransferRecord, String> {
    if record.status != "planned" {
        return Err("Plan déjà utilisé.".into());
    }
    if let Err(e) = require_absent(destination, final_name).and_then(|_| cancelled(cancel)) {
        record.status = if cancel.is_cancelled() {
            "interrupted"
        } else {
            "failed"
        }
        .into();
        record.error = Some(describe(&e));
        journal.save(&mut record)?;
        return Ok(record);
    }
    // Persist the intended part name before a byte can be written. A crash
    // leaves a nonterminal, uncertain record; never auto-clean or auto-resume.
    record.status = "copying".into();
    record.partial_name = Some(format!(".diskforge-{:016x}.part", record.id));
    journal.save(&mut record)?;
    let mut partial = match super::copy_to_partial_controlled(
        source,
        destination,
        record.id,
        record.total_bytes,
        available,
        cancel,
        pause,
        revalidate,
        progress,
    ) {
        Ok(p) => p,
        Err(e) => {
            record.copied_bytes = e.copied_bytes;
            record.partial_name = e.partial_name;
            record.status = if cancel.is_cancelled() {
                "interrupted"
            } else {
                "failed"
            }
            .into();
            record.error = Some(describe(&e.error));
            journal.save(&mut record)?;
            return Ok(record);
        }
    };
    record.copied_bytes = partial.bytes;
    match verify_partial(source, &mut partial, cancel) {
        Ok(v) => {
            record.sha256 = Some(v.sha256.iter().map(|b| format!("{b:02x}")).collect());
            record.status = "verified".into();
            journal.save(&mut record)?;
        }
        Err(e) => {
            record.status = if cancel.is_cancelled() {
                "interrupted"
            } else {
                "failed"
            }
            .into();
            record.error = Some(describe(&e));
            journal.save(&mut record)?;
            return Ok(record);
        }
    }
    // Do not publish unless a durable verification record was written first.
    match cancelled(cancel)
        .and_then(|_| require_absent(destination, final_name))
        .and_then(|_| pre_publish(&mut partial, destination, final_name))
        .and_then(|_| {
            // Path/capacity/handle checks may take time. A cancellation
            // accepted during them must never reach publication. The active
            // pause gate serializes cancellation against the final rename.
            if let Some(pause) = pause {
                pause.begin_publication(cancel)?;
            } else {
                cancelled(cancel)?;
            }
            publish(&mut partial, destination, final_name)
        }) {
        Ok(()) => {
            record.status = "published".into();
            record.partial_name = None;
        }
        Err(e) => {
            record.status = if e
                .get_ref()
                .is_some_and(|cause| cause.is::<PublicationOutcomeUnknown>())
            {
                // Verification is durable, but no publication result is known.
                "verified"
            } else if cancel.is_cancelled() {
                "interrupted"
            } else {
                "verified_unpublished"
            }
            .into();
            record.error = Some(describe(&e));
        }
    }
    journal.save(&mut record).map_err(|_| "Résultat final incertain : journal inaccessible, vérifiez la destination. Ne relancez pas automatiquement.".to_owned())?;
    Ok(record)
}
