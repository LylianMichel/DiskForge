//! P14-011: local, opt-in version observations from exhaustive native manifests.
//! No file content, absolute/relative cleartext paths, filesystem authority or
//! transfer intent is persisted. Re-selection and confirmation remain mandatory.
use super::directory_verify::{DirectoryManifest, ManifestEntry};
use diskforge_scanner::CancellationToken;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const MAX_VERSIONS: i64 = 500_000;
const MAX_DB: u64 = 128 * 1024 * 1024;
const MAX_REVISION: i64 = 1_000_000;
const ERROR: &str = "Index local de versions indisponible, invalide ou plein.";
const SALT_SQL: &str = "CREATE TABLE salt(id INTEGER PRIMARY KEY CHECK(id=1), value BLOB NOT NULL CHECK(length(value)=32)) STRICT";
const SCOPE_SQL: &str = "CREATE TABLE scope(pair BLOB PRIMARY KEY NOT NULL CHECK(length(pair)=32), revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 1000000)) STRICT";
const VERSION_SQL: &str = "CREATE TABLE version(pair BLOB NOT NULL REFERENCES scope(pair), side INTEGER NOT NULL CHECK(side IN (0,1)), item BLOB NOT NULL CHECK(length(item)=32), revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 1000000), last_seen INTEGER NOT NULL CHECK(last_seen BETWEEN revision AND 1000000), kind INTEGER NOT NULL CHECK(kind IN (0,1)), size INTEGER, digest BLOB, CHECK((kind=0 AND size IS NULL AND digest IS NULL) OR (kind=1 AND size IS NOT NULL AND digest IS NOT NULL AND size BETWEEN 0 AND 274877906944 AND length(digest)=32)), PRIMARY KEY(pair,side,item,revision)) STRICT";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct VersionSummary {
    pub revision: u64,
    pub new_versions: u64,
    pub unchanged: u64,
    pub absent: u64,
    pub history_count: u64,
}

fn err<T>(_: T) -> String {
    ERROR.to_owned()
}
fn guard(cancel: &CancellationToken) -> Result<(), String> {
    if cancel.is_cancelled() {
        Err("Indexation annulée avant validation.".into())
    } else {
        Ok(())
    }
}

pub(super) fn fingerprint(parts: &[&[u8]]) -> [u8; 32] {
    let mut sha = Sha256::new();
    for part in parts {
        sha.update((part.len() as u64).to_le_bytes());
        sha.update(part);
    }
    sha.finalize().into()
}

// App-owned fixed filename only. NOFOLLOW and ordinary-file checks mirror
// the common SQLite cache; same-user tampering is not a security boundary.
fn ordinary(path: &Path, directory: bool) -> Result<(), String> {
    let m = fs::symlink_metadata(path).map_err(err)?;
    if m.file_type().is_symlink()
        || (if directory {
            !m.is_dir()
        } else {
            !m.is_file() || m.len() > MAX_DB
        })
    {
        return Err(ERROR.into());
    }
    #[cfg(unix)]
    if !directory {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(ERROR.into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if crate::path_policy::forbidden_content_attributes(m.file_attributes()) {
            return Err(ERROR.into());
        }
    }
    Ok(())
}
fn open(path: &Path, write: bool) -> Result<(Connection, fs::File), String> {
    if path.file_name().and_then(|v| v.to_str()) != Some("sync-versions.sqlite3") {
        return Err(ERROR.into());
    }
    let parent = path.parent().ok_or(ERROR)?;
    for ancestor in parent.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(m) => {
                if !m.is_dir() || m.file_type().is_symlink() {
                    return Err(ERROR.into());
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if m.file_attributes() & 0x400 != 0 {
                        return Err(ERROR.into());
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(ERROR.into()),
        }
    }
    if write {
        fs::create_dir_all(parent).map_err(err)?;
    }
    ordinary(parent, true)?;
    // Refuse preexisting sidecars, rather than replaying untrusted recovery.
    for suffix in ["-journal", "-wal", "-shm"] {
        let sidecar = parent.join(format!("sync-versions.sqlite3{suffix}"));
        match fs::symlink_metadata(sidecar) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(ERROR.into()),
        }
    }
    match fs::symlink_metadata(path) {
        Ok(_) => ordinary(path, false)?,
        Err(e) if write && e.kind() == std::io::ErrorKind::NotFound => {
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.open(path).map_err(err)?;
        }
        Err(_) => return Err(ERROR.into()),
    }
    // Hold an ordinary no-reparse, single-link file handle throughout SQLite
    // use on Windows; deny delete sharing so path replacement is refused.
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
    let file = options.open(path).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata().map_err(err)?;
        if !meta.is_file() || meta.nlink() != 1 || meta.len() > MAX_DB {
            return Err(ERROR.into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || crate::path_policy::forbidden_content_attributes(info.dwFileAttributes)
            || info.dwFileAttributes & 0x10 != 0
        {
            return Err(ERROR.into());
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
    conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")
        .map_err(err)?;
    let page_size: i64 = conn
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .map_err(err)?;
    if page_size != 4096 {
        return Err(ERROR.into());
    }
    // Keep handle until after transaction by returning both.
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    if version == 0 && write {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        if count != 0 {
            return Err(ERROR.into());
        }
        let tx = conn.transaction().map_err(err)?;
        tx.execute_batch(&format!("{SALT_SQL};{SCOPE_SQL};{VERSION_SQL};INSERT INTO salt VALUES(1,randomblob(32));PRAGMA user_version=1;"))
            .map_err(err)?;
        tx.commit().map_err(err)?;
    } else if version != 1 {
        return Err(ERROR.into());
    }
    let mut q = conn
        .prepare("SELECT sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(err)?;
    let actual = q
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    if actual != [SALT_SQL, SCOPE_SQL, VERSION_SQL] {
        return Err(ERROR.into());
    }
    drop(q);
    let ok: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(err)?;
    if ok != "ok" {
        return Err(ERROR.into());
    }
    if write {
        conn.execute_batch(
            "PRAGMA secure_delete=ON; PRAGMA journal_mode=DELETE; PRAGMA max_page_count=32768;",
        )
        .map_err(err)?;
    } else {
        conn.execute_batch("PRAGMA query_only=ON;").map_err(err)?;
    }
    Ok((conn, file))
}

type Evidence = (i64, Option<i64>, Option<Vec<u8>>);
fn item_key(salt: &[u8], pair: &[u8; 32], side: u8, name: &str) -> [u8; 32] {
    fingerprint(&[
        b"diskforge-sync-path-v1",
        salt,
        pair,
        &[side],
        name.as_bytes(),
    ])
}
fn entry_evidence(salt: &[u8], entry: &ManifestEntry) -> Result<Evidence, String> {
    Ok(match entry {
        ManifestEntry::Directory => (0, None, None),
        ManifestEntry::File { bytes, sha256 } => (
            1,
            Some(i64::try_from(*bytes).map_err(err)?),
            Some(fingerprint(&[b"diskforge-local-content-v1", salt, sha256]).to_vec()),
        ),
    })
}
#[derive(Clone, Debug)]
struct Interval {
    start: i64,
    end: i64,
    evidence: Evidence,
}
fn validate_intervals(rows: &[Interval], revision: i64) -> Result<(), String> {
    let mut previous = 0;
    for row in rows {
        if row.start <= previous || row.start > row.end || row.end > revision {
            return Err(ERROR.into());
        }
        match &row.evidence {
            (0, None, None) => (),
            (1, Some(size), Some(digest))
                if (0..=274877906944).contains(size) && digest.len() == 32 =>
            {
                ()
            }
            _ => return Err(ERROR.into()),
        }
        previous = row.end;
    }
    Ok(())
}
/// Find the latest recorded revision where both exact paths had equal observed
/// evidence. This proves an observed common state, not causal synchronization.
fn common_base(a: &[Interval], b: &[Interval]) -> Option<(i64, Evidence)> {
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 && j > 0 {
        let (left, right) = (&a[i - 1], &b[j - 1]);
        let last = left.end.min(right.end);
        if left.start.max(right.start) <= last && left.evidence == right.evidence {
            return Some((last, left.evidence.clone()));
        }
        if left.start >= right.start {
            i -= 1;
        }
        if right.start >= left.start {
            j -= 1;
        }
    }
    None
}

pub(super) struct HistoryReader {
    conn: Connection,
    _file: fs::File,
    salt: Vec<u8>,
    pair: [u8; 32],
    revision: i64,
}
impl HistoryReader {
    pub(super) fn read(path: &Path, unsalted_pair: [u8; 32]) -> Result<Option<Self>, String> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(_) => (),
            Err(_) => return Err(ERROR.into()),
        }
        let (conn, file) = open(path, false)?;
        conn.execute_batch("BEGIN DEFERRED TRANSACTION;")
            .map_err(err)?;
        let salt: Vec<u8> = conn
            .query_row("SELECT value FROM salt WHERE id=1", [], |r| r.get(0))
            .map_err(err)?;
        if salt.len() != 32 {
            return Err(ERROR.into());
        }
        let pair = fingerprint(&[b"diskforge-local-pair-v1", &salt, &unsalted_pair]);
        let revision: Option<i64> = conn
            .query_row(
                "SELECT revision FROM scope WHERE pair=?1",
                [pair.as_slice()],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let Some(revision) = revision else {
            return Ok(None);
        };
        let count: i64 = conn
            .query_row("SELECT count(*) FROM version", [], |r| r.get(0))
            .map_err(err)?;
        if !(1..=MAX_REVISION).contains(&revision) || !(0..=MAX_VERSIONS).contains(&count) {
            return Err(ERROR.into());
        }
        let invalid:i64=conn.query_row("SELECT count(*) FROM version v LEFT JOIN scope s ON s.pair=v.pair WHERE s.pair IS NULL OR v.last_seen>s.revision",[],|r|r.get(0)).map_err(err)?;
        if invalid != 0 {
            return Err(ERROR.into());
        }
        Ok(Some(Self {
            conn,
            _file: file,
            salt,
            pair,
            revision,
        }))
    }
    pub(super) fn revision(&self) -> u64 {
        self.revision as u64
    }
    fn intervals(
        &self,
        side: u8,
        name: &str,
        cancel: &CancellationToken,
    ) -> Result<Option<Vec<Interval>>, String> {
        let key = item_key(&self.salt, &self.pair, side, name);
        let mut stmt=self.conn.prepare_cached("SELECT revision,last_seen,kind,size,digest FROM version WHERE pair=?1 AND side=?2 AND item=?3 ORDER BY revision LIMIT 4097").map_err(err)?;
        let mut rows = stmt
            .query(params![
                self.pair.as_slice(),
                i64::from(side),
                key.as_slice()
            ])
            .map_err(err)?;
        let mut history = Vec::new();
        while let Some(row) = rows.next().map_err(err)? {
            guard(cancel)?;
            if history.len() == 4096 {
                return Ok(None);
            }
            history.push(Interval {
                start: row.get(0).map_err(err)?,
                end: row.get(1).map_err(err)?,
                evidence: (
                    row.get(2).map_err(err)?,
                    row.get(3).map_err(err)?,
                    row.get(4).map_err(err)?,
                ),
            });
        }
        validate_intervals(&history, self.revision)?;
        Ok(Some(history))
    }
    /// Return common observation revision and comparison of each current side.
    /// Absence is an observed difference, never a deletion instruction.
    pub(super) fn changes(
        &self,
        name: &str,
        a: Option<&ManifestEntry>,
        b: Option<&ManifestEntry>,
        cancel: &CancellationToken,
    ) -> Result<Option<(u64, bool, bool)>, String> {
        let Some(left) = self.intervals(0, name, cancel)? else {
            return Ok(None);
        };
        let Some(right) = self.intervals(1, name, cancel)? else {
            return Ok(None);
        };
        let Some((base, evidence)) = common_base(&left, &right) else {
            return Ok(None);
        };
        let a = a
            .map(|entry| entry_evidence(&self.salt, entry))
            .transpose()?;
        let b = b
            .map(|entry| entry_evidence(&self.salt, entry))
            .transpose()?;
        Ok(Some((
            base as u64,
            a.as_ref() != Some(&evidence),
            b.as_ref() != Some(&evidence),
        )))
    }
}

pub(super) fn record(
    path: &Path,
    pair: [u8; 32],
    source: &DirectoryManifest,
    dest: &DirectoryManifest,
    cancel: &CancellationToken,
) -> Result<VersionSummary, String> {
    guard(cancel)?;
    let (mut conn, _file) = open(path, true)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let salt: Vec<u8> = tx
        .query_row("SELECT value FROM salt WHERE id=1", [], |r| r.get(0))
        .map_err(err)?;
    if salt.len() != 32 {
        return Err(ERROR.into());
    }
    let pair = fingerprint(&[b"diskforge-local-pair-v1", &salt, &pair]);
    let scope_count: i64 = tx
        .query_row("SELECT count(*) FROM scope", [], |r| r.get(0))
        .map_err(err)?;
    if !(0..=1024).contains(&scope_count) {
        return Err(ERROR.into());
    }
    let old: i64 = tx
        .query_row(
            "SELECT revision FROM scope WHERE pair=?1",
            [pair.as_slice()],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0);
    if !(0..MAX_REVISION).contains(&old) {
        return Err(ERROR.into());
    }
    if old == 0 && scope_count == 1024 {
        return Err(ERROR.into());
    }
    let next = old + 1;
    let count: i64 = tx
        .query_row("SELECT count(*) FROM version", [], |r| r.get(0))
        .map_err(err)?;
    if !(0..=MAX_VERSIONS).contains(&count) {
        return Err(ERROR.into());
    }
    let previous_active: i64 = tx
        .query_row(
            "SELECT count(*) FROM version WHERE pair=?1 AND last_seen=?2",
            params![pair.as_slice(), old],
            |r| r.get(0),
        )
        .map_err(err)?;
    // Check an inconsistent/foreign revision before modifying storage.
    let invalid:i64=tx.query_row("SELECT count(*) FROM version v LEFT JOIN scope s ON s.pair=v.pair WHERE s.pair IS NULL OR v.last_seen>s.revision",[],|r|r.get(0)).map_err(err)?;
    let duplicates:i64=tx.query_row("SELECT count(*) FROM (SELECT pair,side,item,last_seen FROM version GROUP BY pair,side,item,last_seen HAVING count(*)>1)",[],|r|r.get(0)).map_err(err)?;
    if invalid != 0 || duplicates != 0 {
        return Err(ERROR.into());
    }
    tx.execute("INSERT INTO scope(pair,revision) VALUES(?1,?2) ON CONFLICT(pair) DO UPDATE SET revision=excluded.revision",params![pair.as_slice(),next]).map_err(err)?;
    let mut summary = VersionSummary {
        revision: next as u64,
        ..Default::default()
    };
    let mut retained = 0i64;
    {
        let mut lookup=tx.prepare_cached("SELECT revision,kind,size,digest FROM version WHERE pair=?1 AND side=?2 AND item=?3 AND last_seen=?4").map_err(err)?;
        let mut update=tx.prepare_cached("UPDATE version SET last_seen=?5 WHERE pair=?1 AND side=?2 AND item=?3 AND revision=?4").map_err(err)?;
        let mut insert=tx.prepare_cached("INSERT INTO version(pair,side,item,revision,last_seen,kind,size,digest) VALUES(?1,?2,?3,?4,?4,?5,?6,?7)").map_err(err)?;
        for (side, manifest) in [(0, source), (1, dest)] {
            for (relative, entry) in manifest.entries() {
                guard(cancel)?;
                let item = item_key(&salt, &pair, side as u8, relative);
                let (kind, size, digest) = entry_evidence(&salt, entry)?;
                let former: Option<(i64, i64, Option<i64>, Option<Vec<u8>>)> = lookup
                    .query_row(params![pair.as_slice(), side, item.as_slice(), old], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                    })
                    .optional()
                    .map_err(err)?;
                if let Some((id, k, s, d)) = former {
                    retained += 1;
                    if (k, s, d) == (kind, size, digest.clone()) {
                        if update
                            .execute(params![pair.as_slice(), side, item.as_slice(), id, next])
                            .map_err(err)?
                            != 1
                        {
                            return Err(ERROR.into());
                        }
                        summary.unchanged += 1;
                        continue;
                    }
                }
                summary.new_versions += 1;
                if count + summary.new_versions as i64 > MAX_VERSIONS {
                    return Err(ERROR.into());
                }
                insert
                    .execute(params![
                        pair.as_slice(),
                        side,
                        item.as_slice(),
                        next,
                        kind,
                        size,
                        digest
                    ])
                    .map_err(err)?;
            }
        }
    }
    summary.absent = u64::try_from(previous_active - retained).map_err(err)?;
    summary.history_count = u64::try_from(
        tx.query_row(
            "SELECT count(*) FROM version WHERE pair=?1",
            [pair.as_slice()],
            |r| r.get::<_, i64>(0),
        )
        .map_err(err)?,
    )
    .map_err(err)?;
    guard(cancel)?;
    tx.commit().map_err(err)?;
    Ok(summary)
}

/// Explicit local purge, no source/destination selection or file deletion.
/// SQLite secure_delete reduces residual pages but is not physical SSD erasure.
pub fn clear(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(_) => (),
        Err(_) => return Err(ERROR.into()),
    }
    let (mut conn, _file) = open(path, true)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    tx.execute_batch(
        "DELETE FROM version; DELETE FROM scope; UPDATE salt SET value=randomblob(32) WHERE id=1;",
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(())
}
