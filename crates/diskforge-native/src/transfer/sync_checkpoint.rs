//! Private, dormant historical evidence for a durable SyncForge prefix.
//! It owns no path opener for the DB, no transfer/write/publication API,
//! no grant, and no credentials. A future host must establish real fresh
//! authorization, native selection/identity and exclusive ownership first.
use super::{
    directory_verify::{checkpoint_file_identity, checkpoint_unchanged, observation_identity},
    sync_versions::fingerprint,
    BLOCK_BYTES,
};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, OpenOptions};
use diskforge_scanner::CancellationToken;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom};

const PART_NAME: &str = ".diskforge-sync-checkpoint.part";
const MAX_BLOCKS: u64 = 127;
const BLOCK: u64 = BLOCK_BYTES as u64;
const MAX_BYTES: u64 = MAX_BLOCKS * BLOCK;
const SCHEMA: &str = "CREATE TABLE checkpoint (slot INTEGER PRIMARY KEY CHECK(slot=1), binding BLOB NOT NULL CHECK(length(binding)=32), generation INTEGER NOT NULL CHECK(generation BETWEEN 1 AND 127), offset INTEGER NOT NULL CHECK(offset>0 AND offset<8323072 AND offset%65536=0), prefix BLOB NOT NULL CHECK(length(prefix)=32), state INTEGER NOT NULL CHECK(state IN (0,1,2))) STRICT";

type Hash = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    Invalid,
    State,
    Integrity,
    Cancelled,
    Io,
    Database,
}

impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Self::Io
    }
}
impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

/// Independently reconstructed by a future, trusted owner-side host.
/// Nonsecret identifiers/fingerprints only. Never parsed from a receipt,
/// renderer, file name, DB row, socket, or peer-provided grant.
struct Plan {
    transfer: Hash,
    owner_scope: Hash,
    local_pin: Hash,
    peer_pin: Hash,
    source_version: u64,
    epoch: u64,
    total: u64,
    quota: u64,
    expected_source: Hash,
}

impl Plan {
    fn validate(&self, offset: u64) -> Result<(), Failure> {
        if self.transfer == [0; 32]
            || self.owner_scope == [0; 32]
            || self.local_pin == [0; 32]
            || self.peer_pin == [0; 32]
            || self.local_pin == self.peer_pin
            || self.source_version == 0
            || self.epoch == 0
            || self.total > self.quota
            || self.quota > MAX_BYTES
            || offset == 0
            || offset >= self.total
            || offset % BLOCK != 0
        {
            return Err(Failure::Invalid);
        }
        Ok(())
    }

    fn binding(&self, root: &Hash, source: &Hash, part: &Hash) -> Hash {
        fingerprint(&[
            b"diskforge-sync-persistent-checkpoint-v1",
            &self.transfer,
            &self.owner_scope,
            &self.local_pin,
            &self.peer_pin,
            &self.source_version.to_le_bytes(),
            &self.epoch.to_le_bytes(),
            &self.total.to_le_bytes(),
            &self.quota.to_le_bytes(),
            &self.expected_source,
            root,
            source,
            part,
        ])
    }
}

fn live(cancel: &CancellationToken) -> Result<(), Failure> {
    if cancel.is_cancelled() {
        return Err(Failure::Cancelled);
    }
    Ok(())
}

fn open_part(root: &Dir, sync: bool) -> Result<File, Failure> {
    // Existing ordinary file only. No create, truncate, remove or rename,
    // no ambient path, and no caller/peer-provided component.
    let before = root.symlink_metadata(PART_NAME)?;
    if !before.is_file() || before.is_symlink() {
        return Err(Failure::Invalid);
    }
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        if crate::path_policy::forbidden_content_attributes(before.file_attributes()) {
            return Err(Failure::Invalid);
        }
    }
    let mut options = OpenOptions::new();
    options.read(true).write(sync).follow(FollowSymlinks::No);
    #[cfg(unix)]
    {
        use cap_fs_ext::OpenOptionsSyncExt;
        options.nonblock(true);
    }
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };
        // The first handle excludes new writers/deletes; the second
        // read-only re-observation is compatible with that first handle.
        options.share_mode(if sync {
            FILE_SHARE_READ
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        });
    }
    let file = root.open_with(PART_NAME, &options)?;
    checkpoint_unchanged(&before, &file.metadata()?)?;
    Ok(file)
}

struct Evidence {
    binding: Hash,
    prefix: Hash,
    previous_prefix: Option<Hash>,
    // Retain the checked handle (and Windows write/delete sharing fence)
    // until the receipt transaction completes. Never return it to a caller.
    _held_part: File,
}

fn read_exact_checked(
    file: &mut File,
    bytes: &mut [u8],
    cancel: &CancellationToken,
) -> Result<(), Failure> {
    live(cancel)?;
    file.read_exact(bytes)?;
    live(cancel)
}

/// Re-observe the actual retained file and the independently opened entire
/// source from byte zero. No serialized hasher or offset is trusted.
/// A receipt can never be made for an incomplete block or the final file.
fn observe(
    plan: &Plan,
    root: &Dir,
    source: &mut File,
    offset: u64,
    previous: Option<u64>,
    sync: bool,
    cancel: &CancellationToken,
) -> Result<Evidence, Failure> {
    plan.validate(offset)?;
    if previous.is_some_and(|n| n == 0 || n > offset || n % BLOCK != 0) {
        return Err(Failure::Invalid);
    }
    live(cancel)?;
    // Refuse unknown root birth time rather than accept a fallback zero.
    root.dir_metadata()?
        .created()?
        .into_std()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Failure::Invalid)?;
    let root_id = observation_identity(root)?;
    let source_id = checkpoint_file_identity(source)?;
    let source_before = source.metadata()?;
    if source_before.len() != plan.total {
        return Err(Failure::Integrity);
    }
    let mut part = open_part(root, sync)?;
    let part_id = checkpoint_file_identity(&part)?;
    if source_id == part_id {
        return Err(Failure::Invalid);
    }
    let part_before = part.metadata()?;
    if part_before.len() != offset {
        return Err(Failure::Integrity);
    }
    // Critical durability order: OS flush of the already-written ordinary
    // file succeeds BEFORE the SQLite receipt transaction writes anything.
    if sync {
        part.sync_all()?;
    }
    live(cancel)?;
    source.seek(SeekFrom::Start(0))?;
    part.seek(SeekFrom::Start(0))?;
    let mut whole = Sha256::new();
    let mut prefix = Sha256::new();
    let mut previous_prefix = None;
    let mut source_buffer = vec![0u8; BLOCK_BYTES];
    let mut part_buffer = vec![0u8; BLOCK_BYTES];
    let mut position = 0;
    while position < plan.total {
        let n = (plan.total - position).min(BLOCK) as usize;
        read_exact_checked(source, &mut source_buffer[..n], cancel)?;
        whole.update(&source_buffer[..n]);
        if position < offset {
            // Geometry guarantees that retained bytes are complete blocks.
            read_exact_checked(&mut part, &mut part_buffer[..n], cancel)?;
            if source_buffer[..n] != part_buffer[..n] {
                return Err(Failure::Integrity);
            }
            prefix.update(&part_buffer[..n]);
        }
        position += n as u64;
        if previous == Some(position) {
            previous_prefix = Some(prefix.clone().finalize().into());
        }
    }
    live(cancel)?;
    if source.read(&mut source_buffer[..1])? != 0
        || part.read(&mut part_buffer[..1])? != 0
        || <Hash>::from(whole.finalize()) != plan.expected_source
    {
        return Err(Failure::Integrity);
    }
    checkpoint_unchanged(&source_before, &source.metadata()?)?;
    checkpoint_unchanged(&part_before, &part.metadata()?)?;
    // Check the held root, source handle and *named* part again. Same
    // filesystem identity is necessary, never sufficient for permission.
    let reopened = open_part(root, false)?;
    checkpoint_unchanged(&part_before, &reopened.metadata()?)?;
    if observation_identity(root)? != root_id
        || checkpoint_file_identity(source)? != source_id
        || checkpoint_file_identity(&part)? != part_id
        || checkpoint_file_identity(&reopened)? != part_id
    {
        return Err(Failure::Integrity);
    }
    live(cancel)?;
    Ok(Evidence {
        binding: plan.binding(&root_id, &source_id, &part_id),
        prefix: prefix.finalize().into(),
        previous_prefix,
        _held_part: part,
    })
}

#[derive(Debug, PartialEq, Eq)]
struct Record {
    binding: Hash,
    generation: u64,
    offset: u64,
    prefix: Hash,
    state: i64,
}

fn read_record(conn: &Connection) -> Result<Option<Record>, Failure> {
    let rows: i64 = conn.query_row("SELECT count(*) FROM checkpoint", [], |r| r.get(0))?;
    if !(0..=1).contains(&rows) {
        return Err(Failure::Database);
    }
    let raw = conn
        .query_row(
            "SELECT binding, generation, offset, prefix, state FROM checkpoint WHERE slot=1",
            [],
            |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?;
    if raw.is_some() != (rows == 1) {
        return Err(Failure::Database);
    }
    raw.map(|(binding, generation, offset, prefix, state)| {
        let generation = u64::try_from(generation).map_err(|_| Failure::Database)?;
        let offset = u64::try_from(offset).map_err(|_| Failure::Database)?;
        if generation == 0
            || generation > MAX_BLOCKS
            || offset == 0
            || offset >= MAX_BYTES
            || offset % BLOCK != 0
            || generation > offset / BLOCK
            || !matches!(state, 0..=2)
        {
            return Err(Failure::Database);
        }
        Ok(Record {
            binding: binding.try_into().map_err(|_| Failure::Database)?,
            generation,
            offset,
            prefix: prefix.try_into().map_err(|_| Failure::Database)?,
            state,
        })
    })
    .transpose()
}

/// A durable, independently rehashed historical observation, NOT a permit.
/// It contains no handle, payload, key, path or grant. A subsequent actual
/// receive needs separate native confirmation + fresh live authorization.
#[derive(Debug, PartialEq, Eq)]
struct HistoricalPrefix {
    offset: u64,
    digest: Hash,
}

/// One dedicated app-owned DB connection, already safely opened by a future
/// host or by an isolated test. Deliberately no way to open arbitrary paths.
struct Checkpoint(Connection);

impl Checkpoint {
    fn open(mut conn: Connection, create: bool) -> Result<Self, Failure> {
        // A preexisting TEMP table can shadow the main checkpoint, and a
        // TEMP trigger may change its behavior. This connection is owned
        // exclusively by Checkpoint after admission; never accept those
        // objects or initialize a main DB through such a connection.
        let temp_objects: i64 =
            conn.query_row("SELECT count(*) FROM temp.sqlite_schema", [], |r| r.get(0))?;
        if temp_objects != 0 {
            return Err(Failure::Database);
        }
        conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA busy_timeout=1000;")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
        let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
        let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
        // Never switch an unexpected WAL/memory DB or alter a foreign layout.
        if mode != "delete" || page_size != 4096 || !(0..=64).contains(&pages) {
            return Err(Failure::Database);
        }
        conn.execute_batch("PRAGMA synchronous=FULL; PRAGMA max_page_count=64;")?;
        let synchronous: i64 = conn.query_row("PRAGMA synchronous", [], |r| r.get(0))?;
        if synchronous != 2 {
            return Err(Failure::Database);
        }
        if create {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let objects: i64 =
                tx.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))?;
            let live_version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if version != 0 || live_version != 0 || objects != 0 {
                return Err(Failure::Database);
            }
            tx.execute_batch(&format!("{SCHEMA}; PRAGMA user_version=1;"))?;
            tx.commit()?;
        } else if version != 1 || pages < 1 {
            return Err(Failure::Database);
        }
        let schemas = {
            let mut query = conn.prepare("SELECT sql FROM sqlite_schema ORDER BY name")?;
            let rows = query.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let integrity: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if schemas != [SCHEMA] || integrity != "ok" {
            return Err(Failure::Database);
        }
        let _ = read_record(&conn)?;
        Ok(Self(conn))
    }

    /// Advance only on monotonic full-block progress with the exact current
    /// receipt generation. Part bytes must already exist; the module never
    /// writes them. No success if fsync, rehash, or SQLite commit fails.
    fn checkpoint(
        &mut self,
        plan: &Plan,
        root: &Dir,
        source: &mut File,
        generation: u64,
        offset: u64,
        cancel: &CancellationToken,
    ) -> Result<u64, Failure> {
        live(cancel)?;
        plan.validate(offset)?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior = read_record(&tx)?;
        if let Some(record) = &prior {
            if record.state != 0 || record.generation != generation || offset <= record.offset {
                return Err(Failure::State);
            }
        } else if generation != 0 {
            return Err(Failure::State);
        }
        let next = generation.checked_add(1).ok_or(Failure::State)?;
        if next > MAX_BLOCKS {
            return Err(Failure::State);
        }
        let proof = observe(
            plan,
            root,
            source,
            offset,
            prior.as_ref().map(|r| r.offset),
            true,
            cancel,
        )?;
        if let Some(record) = prior {
            if record.binding != proof.binding || proof.previous_prefix != Some(record.prefix) {
                return Err(Failure::Integrity);
            }
            live(cancel)?;
            if tx.execute(
                "UPDATE checkpoint SET generation=?1, offset=?2, prefix=?3 WHERE slot=1 AND generation=?4 AND state=0",
                params![next as i64, offset as i64, proof.prefix.as_slice(), generation as i64],
            )? != 1
            {
                return Err(Failure::State);
            }
        } else {
            live(cancel)?;
            tx.execute(
                "INSERT INTO checkpoint VALUES(1,?1,?2,?3,?4,0)",
                params![
                    proof.binding.as_slice(),
                    next as i64,
                    offset as i64,
                    proof.prefix.as_slice()
                ],
            )?;
        }
        live(cancel)?;
        tx.commit()?;
        Ok(next)
    }

    /// A one-use consumption of evidence for REVIEW only, not for restart
    /// authorization. A changed DB cannot authorize a transfer. The host
    /// must establish actual consent, current source/root/peer/epoch, fresh
    /// channel grant and no rollback independently before any future resume.
    fn consume_for_review(
        &mut self,
        plan: &Plan,
        root: &Dir,
        source: &mut File,
        generation: u64,
        cancel: &CancellationToken,
    ) -> Result<HistoricalPrefix, Failure> {
        live(cancel)?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior = read_record(&tx)?.ok_or(Failure::State)?;
        if prior.state != 0 || prior.generation != generation {
            return Err(Failure::State);
        }
        let proof = observe(plan, root, source, prior.offset, None, true, cancel)?;
        if proof.binding != prior.binding || proof.prefix != prior.prefix {
            return Err(Failure::Integrity);
        }
        live(cancel)?;
        if tx.execute(
            "UPDATE checkpoint SET state=1 WHERE slot=1 AND generation=?1 AND state=0",
            params![generation as i64],
        )? != 1
        {
            return Err(Failure::State);
        }
        live(cancel)?;
        tx.commit()?;
        Ok(HistoricalPrefix {
            offset: prior.offset,
            digest: proof.prefix,
        })
    }

    /// Terminal local invalidation; no automatic deletion/cleanup/retry.
    fn revoke(&mut self, generation: u64) -> Result<(), Failure> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior = read_record(&tx)?.ok_or(Failure::State)?;
        if prior.state != 0 || prior.generation != generation {
            return Err(Failure::State);
        }
        if tx.execute(
            "UPDATE checkpoint SET state=2 WHERE slot=1 AND generation=?1 AND state=0",
            params![generation as i64],
        )? != 1
        {
            return Err(Failure::State);
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
