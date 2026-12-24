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
const PROJECTED_MAGIC: &[u8; 8] = b"DFHCBK02";

#[derive(Clone, Copy, Eq, PartialEq)]
enum ArchiveKind {
    LegacyFixture,
    CredentialFreeV5,
}
impl ArchiveKind {
    fn magic(self) -> &'static [u8; 8] {
        match self {
            Self::LegacyFixture => MAGIC,
            Self::CredentialFreeV5 => PROJECTED_MAGIC,
        }
    }

    fn metadata_bytes(self, metadata: &mut MetadataStore) -> Result<Vec<u8>, BackupError> {
        match self {
            Self::LegacyFixture => metadata.backup_db_bytes().map_err(|_| BackupError::Limit),
            Self::CredentialFreeV5 => metadata
                .credential_free_backup_projection()
                .map_err(|_| BackupError::Refused),
        }
    }
}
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
/// Observation only: filesystem availability is not a reservation or quota.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BackupSpace {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub required_bytes: u64,
    pub sufficient: bool,
}
fn required_space(payload: u64, objects: u64) -> Result<u64, BackupError> {
    // Conservative staging overhead and margin, not a physical guarantee.
    payload
        .checked_add(objects.checked_mul(64 * 1024).ok_or(BackupError::Limit)?)
        .and_then(|v| v.checked_add(1024 * 1024))
        .ok_or(BackupError::Limit)
}
pub(crate) fn inspect_space(
    dest: &BlobStore,
    payload: u64,
    objects: u64,
) -> Result<BackupSpace, BackupError> {
    let required_bytes = required_space(payload, objects)?;
    let (total_bytes, available_bytes) = dest.capacity().map_err(|_| BackupError::Unavailable)?;
    Ok(BackupSpace {
        total_bytes,
        available_bytes,
        required_bytes,
        sufficient: available_bytes >= required_bytes,
    })
}
fn require_space(dest: &BlobStore, payload: u64, objects: u64) -> Result<(), BackupError> {
    if !inspect_space(dest, payload, objects)?.sufficient {
        return Err(BackupError::Limit);
    }
    Ok(())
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
    capture_kind(
        metadata,
        source,
        dest,
        confirmed,
        ArchiveKind::LegacyFixture,
    )
}

pub(crate) fn capture_projection(
    metadata: &mut MetadataStore,
    source: &BlobStore,
    dest: &BlobStore,
    confirmed: bool,
) -> Result<BackupReceipt, BackupError> {
    capture_kind(
        metadata,
        source,
        dest,
        confirmed,
        ArchiveKind::CredentialFreeV5,
    )
}

fn capture_kind(
    metadata: &mut MetadataStore,
    source: &BlobStore,
    dest: &BlobStore,
    confirmed: bool,
    kind: ArchiveKind,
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
    if !source
        .matches_inventory(inventory.iter().map(|r| r.id.clone()))
        .map_err(|_| BackupError::Refused)?
    {
        return Err(BackupError::Refused);
    }
    let db = kind.metadata_bytes(metadata)?;
    if kind == ArchiveKind::CredentialFreeV5 {
        MetadataStore::from_backup_bytes(&db)
            .and_then(|projected| projected.validate_credential_free_projection())
            .map_err(|_| BackupError::Integrity)?;
    }
    let mut archive = Vec::new();
    push(&mut archive, kind.magic())?;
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
        || kind
            .metadata_bytes(metadata)
            .map_err(|_| BackupError::Refused)?
            != db
    {
        return Err(BackupError::Refused);
    }
    let hash = digest(&archive)?;
    let size = archive.len() as u64;
    require_space(dest, size, 1)?;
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

pub(crate) struct VerifiedArchive {
    pub(crate) metadata: MetadataStore,
    pub(crate) blobs: Vec<(BlobRecord, Vec<u8>)>,
}
fn take<'a>(input: &mut &'a [u8], count: usize) -> Result<&'a [u8], BackupError> {
    if input.len() < count {
        return Err(BackupError::Integrity);
    }
    let (a, b) = input.split_at(count);
    *input = b;
    Ok(a)
}
fn read_u64(input: &mut &[u8]) -> Result<u64, BackupError> {
    Ok(u64::from_le_bytes(
        take(input, 8)?
            .try_into()
            .map_err(|_| BackupError::Integrity)?,
    ))
}
fn parse(archive: &[u8], kind: ArchiveKind) -> Result<VerifiedArchive, BackupError> {
    if archive.len() > MAX_BLOB_BYTES as usize {
        return Err(BackupError::Limit);
    }
    let mut input = archive;
    if take(&mut input, 8)? != kind.magic() {
        return Err(BackupError::Integrity);
    }
    let db_len = usize::try_from(read_u64(&mut input)?).map_err(|_| BackupError::Limit)?;
    if db_len == 0 || db_len > MAX_DATABASE_BYTES {
        return Err(BackupError::Limit);
    }
    let db = take(&mut input, db_len)?;
    let count = read_u64(&mut input)?;
    if count > crate::storage_limits::MAX_UPLOAD_ROWS as u64 {
        return Err(BackupError::Limit);
    }
    let mut blobs: Vec<(BlobRecord, Vec<u8>)> = Vec::new();
    for _ in 0..count {
        let text =
            std::str::from_utf8(take(&mut input, 32)?).map_err(|_| BackupError::Integrity)?;
        if !text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(BackupError::Integrity);
        }
        let id = BlobId::new(text).map_err(|_| BackupError::Integrity)?;
        if blobs.last().is_some_and(|(v, _)| v.id >= id) {
            return Err(BackupError::Integrity);
        }
        let size = read_u64(&mut input)?;
        if size > MAX_BLOB_BYTES {
            return Err(BackupError::Limit);
        }
        let hash = Digest::new(
            std::str::from_utf8(take(&mut input, 64)?).map_err(|_| BackupError::Integrity)?,
        )
        .map_err(|_| BackupError::Integrity)?;
        let bytes = take(&mut input, size as usize)?;
        if digest(bytes)? != hash {
            return Err(BackupError::Integrity);
        }
        blobs.push((BlobRecord { id, size, hash }, bytes.to_vec()));
    }
    if !input.is_empty() {
        return Err(BackupError::Integrity);
    }
    let metadata = MetadataStore::from_backup_bytes(db).map_err(|_| BackupError::Integrity)?;
    if kind == ArchiveKind::CredentialFreeV5 {
        metadata
            .validate_credential_free_projection()
            .map_err(|_| BackupError::Integrity)?;
    }
    let inventory = metadata
        .backup_inventory()
        .map_err(|_| BackupError::Integrity)?;
    if inventory != blobs.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>() {
        return Err(BackupError::Integrity);
    }
    Ok(VerifiedArchive { metadata, blobs })
}
pub(crate) fn verify(
    source: &BlobStore,
    receipt: &BackupReceipt,
    confirmed: bool,
) -> Result<VerifiedArchive, BackupError> {
    verify_kind(source, receipt, confirmed, ArchiveKind::LegacyFixture)
}

pub(crate) fn verify_projection(
    source: &BlobStore,
    receipt: &BackupReceipt,
    confirmed: bool,
) -> Result<VerifiedArchive, BackupError> {
    verify_kind(source, receipt, confirmed, ArchiveKind::CredentialFreeV5)
}

fn verify_kind(
    source: &BlobStore,
    receipt: &BackupReceipt,
    confirmed: bool,
    kind: ArchiveKind,
) -> Result<VerifiedArchive, BackupError> {
    if !confirmed {
        return Err(BackupError::Refused);
    }
    let archive = source
        .read_verified(&receipt.id, receipt.size, &receipt.hash)
        .map_err(|_| BackupError::Integrity)?;
    parse(&archive, kind)
}

/// Write only verified archive to a newly supplied empty private root.
/// On any interruption, no metadata/service is returned; retain uncertain
/// outputs without deleting them, and refuse retry into the same nonempty root.
pub(crate) fn restore(
    source: &BlobStore,
    dest: &BlobStore,
    receipt: &BackupReceipt,
    accounts: &crate::accounts::AccountStore,
    confirmed: bool,
) -> Result<MetadataStore, BackupError> {
    restore_kind(
        source,
        dest,
        receipt,
        accounts,
        confirmed,
        ArchiveKind::LegacyFixture,
        |_| Ok(()),
    )
}

/// A v5-derived archive restores only the isolated metadata/blobs, with a
/// complete fresh account store from a trusted caller. Never a v5 DB file.
pub(crate) fn restore_projection(
    source: &BlobStore,
    dest: &BlobStore,
    receipt: &BackupReceipt,
    accounts: &crate::accounts::AccountStore,
    confirmed: bool,
) -> Result<MetadataStore, BackupError> {
    restore_kind(
        source,
        dest,
        receipt,
        accounts,
        confirmed,
        ArchiveKind::CredentialFreeV5,
        |_| Ok(()),
    )
}

#[cfg(test)]
pub(crate) fn restore_projection_fault_fixture(
    source: &BlobStore,
    dest: &BlobStore,
    receipt: &BackupReceipt,
    accounts: &crate::accounts::AccountStore,
) -> Result<MetadataStore, BackupError> {
    // Fault injected only in a test after one actual blob was published. No
    // external callback or fault setting is available to the service.
    restore_kind(
        source,
        dest,
        receipt,
        accounts,
        true,
        ArchiveKind::CredentialFreeV5,
        |published| {
            if published == 1 {
                Err(BackupError::Unavailable)
            } else {
                Ok(())
            }
        },
    )
}

fn restore_kind(
    source: &BlobStore,
    dest: &BlobStore,
    receipt: &BackupReceipt,
    accounts: &crate::accounts::AccountStore,
    confirmed: bool,
    kind: ArchiveKind,
    mut after_publish: impl FnMut(usize) -> Result<(), BackupError>,
) -> Result<MetadataStore, BackupError> {
    if !confirmed
        || source.same_root(dest)
        || !dest.empty_root().map_err(|_| BackupError::Refused)?
    {
        return Err(BackupError::Refused);
    }
    let verified = verify_kind(source, receipt, true, kind)?;
    if verified
        .metadata
        .backup_accounts()
        .map_err(|_| BackupError::Integrity)?
        != accounts.account_ids()
    {
        return Err(BackupError::Refused);
    }
    let payload = verified.blobs.iter().try_fold(0u64, |sum, (r, _)| {
        sum.checked_add(r.size).ok_or(BackupError::Limit)
    })?;
    require_space(dest, payload, verified.blobs.len() as u64)?;
    for (index, (record, bytes)) in verified.blobs.iter().enumerate() {
        require_space(dest, record.size, 1)?;
        let mut stage = dest
            .stage(record.id.clone(), record.size)
            .map_err(|_| BackupError::Unavailable)?;
        dest.append_stream(&mut stage, &mut &bytes[..])
            .map_err(|_| BackupError::Unavailable)?;
        dest.verify_publish(stage, &record.hash)
            .map_err(|_| BackupError::Integrity)?;
        if dest
            .read_verified(&record.id, record.size, &record.hash)
            .map_err(|_| BackupError::Integrity)?
            != *bytes
        {
            return Err(BackupError::Integrity);
        }
        after_publish(index + 1)?;
    }
    if !dest
        .matches_inventory(verified.blobs.iter().map(|(r, _)| r.id.clone()))
        .map_err(|_| BackupError::Refused)?
    {
        return Err(BackupError::Refused);
    }
    Ok(verified.metadata)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_space_arithmetic_and_real_capacity() {
        let root = crate::blob_store::tests::RootFixture::new();
        let store = root.store();
        assert_eq!(required_space(u64::MAX, 1), Err(BackupError::Limit));
        assert_eq!(required_space(0, u64::MAX), Err(BackupError::Limit));
        let report = inspect_space(&store, 3, 1).unwrap();
        assert!(report.total_bytes >= report.available_bytes);
        assert!(report.required_bytes > 3);
        assert_eq!(
            report.sufficient,
            report.available_bytes >= report.required_bytes
        );
        assert_eq!(require_space(&store, u64::MAX, 1), Err(BackupError::Limit));
        assert!(store.empty_root().unwrap());
    }
}
