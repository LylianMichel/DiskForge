//! Journal local et orchestration de transfert : ne supprime jamais la source.
use super::*;
#[cfg(any(windows, test))]
use rusqlite::params;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::Path;

#[cfg(any(windows, test))]
const MAX_JOURNAL_ROWS: i64 = 20_000;
const SELECT: &str = "SELECT id, source, destination, total_bytes, copied_bytes, status, partial_name, sha256, error, updated_at, origin FROM transfers";
const LEGACY_SQL: &str = "CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL);";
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

pub(crate) struct Journal(Connection);
impl Journal {
    pub(crate) fn new(connection: Connection) -> Result<Self, String> {
        connection.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL; PRAGMA journal_mode=DELETE; PRAGMA busy_timeout=2000;").map_err(|_| ERR)?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| ERR)?;
        if version != 0 {
            let objects: i64 = connection.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' AND NOT (type='table' AND name='transfers')", [], |r| r.get(0)
            ).map_err(|_| ERR)?;
            if objects != 0 {
                return Err(ERR.into());
            }
        }
        if version == 0 {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| ERR)?;
            if count != 0 {
                return Err(ERR.into());
            }
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL,
                  origin TEXT NOT NULL DEFAULT 'unknown' CHECK(origin IN ('unknown','syncforge_distinct')));
                PRAGMA user_version=2; COMMIT;").map_err(|_| ERR)?;
        } else if version == 1 {
            // Validate the legacy table layout before touching it. The ALTER is
            // atomic, preserves all IDs, sqlite_sequence, historical bytes and
            // status; old observations are deliberately unattributed.
            let actual: String = connection
                .query_row(
                    "SELECT sql FROM sqlite_schema WHERE name='transfers' AND type='table'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| ERR)?;
            if actual.split_whitespace().collect::<Vec<_>>().join(" ")
                != LEGACY_SQL
                    .trim_end_matches(';')
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            {
                return Err(ERR.into());
            }
            let mut query = connection
                .prepare("PRAGMA table_info(transfers)")
                .map_err(|_| ERR)?;
            let columns = query
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|_| ERR)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| ERR)?;
            drop(query);
            if columns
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
                ]
            {
                return Err(ERR.into());
            }
            connection.execute_batch("BEGIN IMMEDIATE;
                ALTER TABLE transfers ADD COLUMN origin TEXT NOT NULL DEFAULT 'unknown' CHECK(origin IN ('unknown','syncforge_distinct'));
                PRAGMA user_version=2; COMMIT;").map_err(|_| ERR)?;
        } else if version != 2 {
            return Err(ERR.into());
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
            record.status = if cancel.is_cancelled() {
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
