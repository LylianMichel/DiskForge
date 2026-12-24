//! Test-only migration runner. No IPC; not registered in the production crate.
//! Callers must supply their own new synthetic fixture workspace.
use rusqlite::{params_from_iter, types::Value, Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const ERR: &str = "Migration fixture refusée";
type Result<T> = std::result::Result<T, String>;
pub const SCAN: &str = "scan-cache.sqlite3";
pub const JOURNAL: &str = "transfer-journal.sqlite3";
pub const COMMON: &str = "ultimate-staging.sqlite3";
pub const SCAN_SQL: &str = include_str!("../../../../migrations/001_scan_cache.sql");
const COMMON_SQL: &str = include_str!("../../../../migrations/dfu_009_common_v1.sql");
pub const LEGACY_JOURNAL_SQL: &str = "CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
                  total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
                  status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
                  partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL);";
const MAX_SCAN: u64 = 256 * 1024 * 1024;
const MAX_JOURNAL: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evidence {
    pub scan_rows: usize,
    pub entry_rows: usize,
    pub transfer_rows: usize,
    pub logical_hashes: Vec<[u8; 32]>,
}
#[derive(Clone, Copy)]
struct Table {
    select: &'static str,
    insert: &'static str,
    cols: usize,
    max: usize,
}
const CACHE: Table = Table {
    select: "SELECT id,root,scanned_at,entry_count FROM scan_cache ORDER BY id",
    insert: "INSERT INTO scan_cache(id,root,scanned_at,entry_count) VALUES(?1,?2,?3,?4)",
    cols: 4,
    max: 1,
};
const ENTRIES: Table = Table {
    select:
        "SELECT path,cache_id,kind,size,mtime FROM scan_cache_entry ORDER BY path COLLATE BINARY",
    insert: "INSERT INTO scan_cache_entry(path,cache_id,kind,size,mtime) VALUES(?1,?2,?3,?4,?5)",
    cols: 5,
    max: 250_000,
};
const TRANSFERS: Table = Table {
    select: "SELECT id,source,destination,total_bytes,copied_bytes,status,partial_name,sha256,error,updated_at FROM transfers ORDER BY id",
    insert: "INSERT INTO transfers(id,source,destination,total_bytes,copied_bytes,status,partial_name,sha256,error,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
    cols: 10, max: 20_000,
};
const SEQUENCE: Table = Table {
    select: "SELECT name,seq FROM sqlite_sequence ORDER BY name",
    // Import explicit IDs first, then replace the target's auto-generated sequence
    // using an UPDATE if a source sequence exists. No source mutation.
    insert: "INSERT INTO sqlite_sequence(name,seq) VALUES(?1,?2)",
    cols: 2,
    max: 1,
};
fn err<T>(_: T) -> String {
    ERR.into()
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(ERR.into())
    }
}

fn regular_file(path: &Path, max: u64) -> Result<()> {
    let m = fs::symlink_metadata(path).map_err(err)?;
    require(m.is_file() && !m.file_type().is_symlink() && m.len() <= max)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        require(m.file_attributes() & 0x400 == 0)?;
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        match fs::symlink_metadata(PathBuf::from(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(ERR.into()),
        }
    }
    Ok(())
}

pub fn file_hash(path: &Path, max: u64) -> Result<[u8; 32]> {
    regular_file(path, max)?;
    let mut f = File::open(path).map_err(err)?;
    let mut buf = [0; 65536];
    let mut h = Sha256::new();
    let mut count = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        require(count <= max)?;
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

fn copy_verified(source: &Path, dest: &Path, max: u64) -> Result<[u8; 32]> {
    let expected = file_hash(source, max)?;
    let mut input = File::open(source).map_err(err)?.take(max + 1);
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(err)?;
    require(std::io::copy(&mut input, &mut output).map_err(err)? <= max)?;
    output.flush().map_err(err)?;
    output.sync_all().map_err(err)?;
    drop(output);
    require(file_hash(dest, max)? == expected && file_hash(source, max)? == expected)?;
    Ok(expected)
}

fn readonly(path: &Path, max: u64) -> Result<Connection> {
    regular_file(path, max)?;
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(err)?;
    conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA foreign_keys=ON;")
        .map_err(err)?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .map_err(err)?;
    require(mode.eq_ignore_ascii_case("delete"))?;
    Ok(conn)
}

fn check_integrity(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("PRAGMA integrity_check").map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let row = rows.next().map_err(err)?.ok_or_else(|| ERR.to_string())?;
    require(row.get::<_, String>(0).map_err(err)? == "ok" && rows.next().map_err(err)?.is_none())?;
    let mut fk = conn.prepare("PRAGMA foreign_key_check").map_err(err)?;
    let mut violations = fk.query([]).map_err(err)?;
    require(violations.next().map_err(err)?.is_none())
}

fn verify_legacy(conn: &Connection, scan: bool) -> Result<()> {
    require(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .map_err(err)?
            == 1,
    )?;
    // Exactly the expected named SQL objects. Refuse unknown objects rather than lose them.
    let mut stmt = conn
        .prepare("SELECT type,name FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(err)?;
    let objects = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    let expected = if scan {
        vec![
            ("table".into(), "scan_cache".into()),
            ("table".into(), "scan_cache_entry".into()),
        ]
    } else {
        vec![("table".into(), "transfers".into())]
    };
    require(objects == expected)?;
    // Exact column lists prevent dropping unrecognised data. Table constraints and
    // types are checked again by the staged STRICT schema and logical digest.
    let tables = if scan {
        vec![
            ("scan_cache", "id,root,scanned_at,entry_count"),
            ("scan_cache_entry", "path,cache_id,kind,size,mtime"),
        ]
    } else {
        vec![("transfers", "id,source,destination,total_bytes,copied_bytes,status,partial_name,sha256,error,updated_at")]
    };
    for (name, columns) in tables {
        let sql = format!("SELECT group_concat(name, ',') FROM (SELECT name FROM pragma_table_xinfo('{name}') ORDER BY cid)");
        require(
            conn.query_row(&sql, [], |r| r.get::<_, String>(0))
                .map_err(err)?
                == columns,
        )?;
    }
    check_integrity(conn)?;
    if scan {
        check_scan_count(conn)?;
    } else {
        check_sequence(conn)?;
    }
    Ok(())
}

fn check_scan_count(conn: &Connection) -> Result<()> {
    let bad: i64 = conn.query_row("SELECT count(*) FROM scan_cache WHERE entry_count != (SELECT count(*) FROM scan_cache_entry WHERE cache_id=scan_cache.id)",[],|r|r.get(0)).map_err(err)?;
    require(bad == 0)?;
    let orphan: i64 = conn.query_row("SELECT count(*) FROM scan_cache_entry WHERE cache_id NOT IN (SELECT id FROM scan_cache)", [], |r|r.get(0)).map_err(err)?;
    require(orphan == 0)
}
fn check_sequence(conn: &Connection) -> Result<()> {
    let bad: i64 = conn.query_row("SELECT count(*) FROM sqlite_sequence WHERE name!='transfers' OR typeof(seq)!='integer' OR seq<0 OR seq<COALESCE((SELECT max(id) FROM transfers),0)",[],|r|r.get(0)).map_err(err)?;
    let n: i64 = conn
        .query_row("SELECT count(*) FROM sqlite_sequence", [], |r| r.get(0))
        .map_err(err)?;
    let transfers: i64 = conn
        .query_row("SELECT count(*) FROM transfers", [], |r| r.get(0))
        .map_err(err)?;
    require(bad == 0 && n <= 1 && (transfers == 0 || n == 1))
}

fn hash_value(h: &mut Sha256, value: &Value) {
    match value {
        Value::Null => h.update([0]),
        Value::Integer(v) => {
            h.update([1]);
            h.update(v.to_le_bytes());
        }
        Value::Real(v) => {
            h.update([2]);
            h.update(v.to_bits().to_le_bytes());
        }
        Value::Text(v) => {
            h.update([3]);
            h.update((v.len() as u64).to_le_bytes());
            h.update(v.as_bytes());
        }
        Value::Blob(v) => {
            h.update([4]);
            h.update((v.len() as u64).to_le_bytes());
            h.update(v);
        }
    }
}

fn table_digest(
    source: &Connection,
    table: Table,
    destination: Option<&Connection>,
) -> Result<(usize, [u8; 32])> {
    let mut h = Sha256::new();
    let mut count = 0;
    let mut stmt = source.prepare(table.select).map_err(err)?;
    let mut dest_stmt = destination
        .map(|d| d.prepare(table.insert))
        .transpose()
        .map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    while let Some(row) = rows.next().map_err(err)? {
        count += 1;
        require(count <= table.max)?;
        let values = (0..table.cols)
            .map(|i| row.get::<_, Value>(i))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        h.update((table.cols as u64).to_le_bytes());
        for v in &values {
            hash_value(&mut h, v);
        }
        if let Some(insert) = dest_stmt.as_mut() {
            insert
                .execute(params_from_iter(values.iter()))
                .map_err(err)?;
        }
    }
    h.update((count as u64).to_le_bytes());
    Ok((count, h.finalize().into()))
}

fn evidence(scan: &Connection, journal: &Connection) -> Result<Evidence> {
    let a = table_digest(scan, CACHE, None)?;
    let b = table_digest(scan, ENTRIES, None)?;
    let c = table_digest(journal, TRANSFERS, None)?;
    let d = table_digest(journal, SEQUENCE, None)?;
    Ok(Evidence {
        scan_rows: a.0,
        entry_rows: b.0,
        transfer_rows: c.0,
        logical_hashes: vec![a.1, b.1, c.1, d.1],
    })
}

pub struct BackupProof {
    pub scan_hash: [u8; 32],
    pub journal_hash: [u8; 32],
}
/// Works ONLY in a new synthetic workspace. The source pair is never changed.
pub fn backup_fixture(workspace: &Path) -> Result<BackupProof> {
    let backup = workspace.join("backup");
    fs::create_dir(&backup).map_err(err)?;
    let scan_hash = copy_verified(&workspace.join(SCAN), &backup.join(SCAN), MAX_SCAN)?;
    let journal_hash = copy_verified(&workspace.join(JOURNAL), &backup.join(JOURNAL), MAX_JOURNAL)?;
    let s = readonly(&backup.join(SCAN), MAX_SCAN)?;
    let j = readonly(&backup.join(JOURNAL), MAX_JOURNAL)?;
    verify_legacy(&s, true)?;
    verify_legacy(&j, false)?;
    Ok(BackupProof {
        scan_hash,
        journal_hash,
    })
}
pub fn migrate_fixture(
    workspace: &Path,
    proof: &BackupProof,
    inject_failure: bool,
) -> Result<Evidence> {
    let backup = workspace.join("backup");
    require(file_hash(&backup.join(SCAN), MAX_SCAN)? == proof.scan_hash)?;
    require(file_hash(&backup.join(JOURNAL), MAX_JOURNAL)? == proof.journal_hash)?;
    require(file_hash(&workspace.join(SCAN), MAX_SCAN)? == proof.scan_hash)?;
    require(file_hash(&workspace.join(JOURNAL), MAX_JOURNAL)? == proof.journal_hash)?;
    let scan = readonly(&backup.join(SCAN), MAX_SCAN)?;
    let journal = readonly(&backup.join(JOURNAL), MAX_JOURNAL)?;
    verify_legacy(&scan, true)?;
    verify_legacy(&journal, false)?;
    let expected = evidence(&scan, &journal)?;
    let path = workspace.join(COMMON);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(err)?
        .sync_all()
        .map_err(err)?;
    let mut destination = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(err)?;
    destination.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA journal_mode=DELETE;").map_err(err)?;
    let tx = destination.transaction().map_err(err)?;
    tx.execute_batch(COMMON_SQL).map_err(err)?;
    tx.execute_batch(SCAN_SQL).map_err(err)?;
    table_digest(&scan, CACHE, Some(&tx))?;
    table_digest(&scan, ENTRIES, Some(&tx))?;
    table_digest(&journal, TRANSFERS, Some(&tx))?;
    let seq: Option<i64> = {
        use rusqlite::OptionalExtension;
        journal
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name='transfers'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?
    };
    if let Some(seq) = seq {
        let changed = tx
            .execute(
                "UPDATE sqlite_sequence SET seq=?1 WHERE name='transfers'",
                [seq],
            )
            .map_err(err)?;
        if changed == 0 {
            tx.execute(
                "INSERT INTO sqlite_sequence(name,seq) VALUES('transfers',?1)",
                [seq],
            )
            .map_err(err)?;
        }
    }
    check_scan_count(&tx)?;
    check_sequence(&tx)?;
    check_integrity(&tx)?;
    require(evidence(&tx, &tx)? == expected)?;
    require(file_hash(&workspace.join(SCAN), MAX_SCAN)? == proof.scan_hash)?;
    require(file_hash(&workspace.join(JOURNAL), MAX_JOURNAL)? == proof.journal_hash)?;
    tx.pragma_update(None, "user_version", 1).map_err(err)?;
    if inject_failure {
        tx.rollback().map_err(err)?;
        return Err("Échec synthétique après validation, transaction annulée".into());
    }
    tx.commit().map_err(err)?;
    drop(destination);
    let reopened = readonly(&path, MAX_SCAN + MAX_JOURNAL)?;
    check_integrity(&reopened)?;
    require(
        reopened
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .map_err(err)?
            == 1,
    )?;
    require(reopened.query_row("SELECT count(*) FROM ultimate_schema WHERE id=1 AND format='diskforge-ultimate-v1'",[],|r|r.get::<_,i64>(0)).map_err(err)? == 1)?;
    require(evidence(&reopened, &reopened)? == expected)?;
    require(
        file_hash(&backup.join(SCAN), MAX_SCAN)? == proof.scan_hash
            && file_hash(&backup.join(JOURNAL), MAX_JOURNAL)? == proof.journal_hash,
    )?;
    // A caller cannot activate this staged DB: there is no activation path here.
    Ok(expected)
}
/// Restore to a new directory only. Never replace the old DB or delete either copy.
pub fn restore_fixture(workspace: &Path, proof: &BackupProof) -> Result<Evidence> {
    let backup = workspace.join("backup");
    require(
        file_hash(&backup.join(SCAN), MAX_SCAN)? == proof.scan_hash
            && file_hash(&backup.join(JOURNAL), MAX_JOURNAL)? == proof.journal_hash,
    )?;
    let restored = workspace.join("restored");
    fs::create_dir(&restored).map_err(err)?;
    require(copy_verified(&backup.join(SCAN), &restored.join(SCAN), MAX_SCAN)? == proof.scan_hash)?;
    require(
        copy_verified(&backup.join(JOURNAL), &restored.join(JOURNAL), MAX_JOURNAL)?
            == proof.journal_hash,
    )?;
    let scan = readonly(&restored.join(SCAN), MAX_SCAN)?;
    let journal = readonly(&restored.join(JOURNAL), MAX_JOURNAL)?;
    verify_legacy(&scan, true)?;
    verify_legacy(&journal, false)?;
    evidence(&scan, &journal)
}
