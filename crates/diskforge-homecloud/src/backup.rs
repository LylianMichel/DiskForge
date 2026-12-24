//! Trusted, dormant local backup adapter. No user-facing API, network or scheduler.
//! Fixture archives contain private metadata and contents, no account passwords,
//! sessions, grant tokens or audit ring. Never export to a shared directory.
use crate::{
    blob_store::{hex_digest, BlobStore},
    metadata::MetadataStore,
    storage_limits::MAX_BLOB_BYTES,
};
use diskforge_domain::{homecloud::contract::BlobId, syncforge::sync_contract::Digest};
use sha2::{Digest as _, Sha256};

pub(crate) const MAX_DATABASE_BYTES: usize = 4 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"DFHCBK01";
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BlobRecord {
    pub id: BlobId,
    pub size: u64,
    pub hash: Digest,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BackupError {
    Refused,
    Limit,
    Integrity,
    Unavailable,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BackupReceipt {
    pub id: BlobId,
    pub size: u64,
    pub hash: Digest,
}
fn push(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), BackupError> {
    if out
        .len()
        .checked_add(bytes.len())
        .is_none_or(|n| n > MAX_BLOB_BYTES as usize)
    {
        return Err(BackupError::Limit);
    }
    out.extend_from_slice(bytes);
    Ok(())
}
pub(crate) fn digest(bytes: &[u8]) -> Result<Digest, BackupError> {
    let mut sha = Sha256::new();
    sha.update(bytes);
    Digest::new(&hex_digest(sha)).map_err(|_| BackupError::Integrity)
}
pub(crate) fn capture(
    metadata: &mut MetadataStore,
    source: &BlobStore,
    dest: &BlobStore,
    confirmed: bool,
) -> Result<BackupReceipt, BackupError> {
    if !confirmed
        || source.same_root(dest)
        || !dest.empty_root().map_err(|_| BackupError::Refused)?
    {
        return Err(BackupError::Refused);
    }
    // Exclusive mutable direct service call prevents concurrent local mutations.
    // Reservations or inconsistent references refuse before any destination stage.
    let inventory = metadata
        .backup_inventory()
        .map_err(|_| BackupError::Refused)?;
    let db = metadata.backup_db_bytes().map_err(|_| BackupError::Limit)?;
    let mut archive = Vec::new();
    push(&mut archive, MAGIC)?;
    push(&mut archive, &(db.len() as u64).to_le_bytes())?;
    push(&mut archive, &db)?;
    push(&mut archive, &(inventory.len() as u64).to_le_bytes())?;
    for row in &inventory {
        let bytes = source
            .read_verified(&row.id, row.size, &row.hash)
            .map_err(|_| BackupError::Integrity)?;
        push(&mut archive, row.id.as_str().as_bytes())?;
        push(&mut archive, &row.size.to_le_bytes())?;
        push(&mut archive, row.hash.as_str().as_bytes())?;
        push(&mut archive, &bytes)?;
    }
    if metadata
        .backup_inventory()
        .map_err(|_| BackupError::Refused)?
        != inventory
        || metadata
            .backup_db_bytes()
            .map_err(|_| BackupError::Refused)?
            != db
    {
        return Err(BackupError::Refused);
    }
    let hash = digest(&archive)?;
    let size = archive.len() as u64;
    let id = BlobStore::fresh_id().map_err(|_| BackupError::Unavailable)?;
    let mut stage = dest
        .stage(id.clone(), size)
        .map_err(|_| BackupError::Unavailable)?;
    dest.append_stream(&mut stage, &mut &archive[..])
        .map_err(|_| BackupError::Unavailable)?;
    dest.verify_publish(stage, &hash)
        .map_err(|_| BackupError::Integrity)?;
    Ok(BackupReceipt { id, size, hash })
}
