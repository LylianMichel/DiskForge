//! Trusted, dormant local backup adapter. No user-facing API, network or scheduler.
//! Fixture archives contain private metadata and contents, no account passwords,
//! sessions, grant tokens or audit ring. Never export to a shared directory.
use crate::{
    blob_store::{hex_digest, BlobError, BlobStore},
    metadata::MetadataStore,
    storage_limits::MAX_BLOB_BYTES,
};
use diskforge_domain::{homecloud::contract::BlobId, syncforge::sync_contract::Digest};
use sha2::{Digest as _, Sha256};
use std::io::{self, Read};

pub(crate) const MAX_DATABASE_BYTES: usize = 4 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"DFHCBK01";
const PROJECTED_MAGIC: &[u8; 8] = b"DFHCBK02";
// The archive itself is capped at 16 MiB and 128 objects. One observation
// per bounded read plus per-object staging/EOF/publication fits under 1024.
const MAX_MONITOR_CHECKS: u64 = 1024;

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
fn space_from_capacity(
    payload: u64,
    objects: u64,
    capacity: (u64, u64),
) -> Result<BackupSpace, BackupError> {
    let required_bytes = required_space(payload, objects)?;
    let (total_bytes, available_bytes) = capacity;
    if available_bytes > total_bytes {
        return Err(BackupError::Unavailable);
    }
    Ok(BackupSpace {
        total_bytes,
        available_bytes,
        required_bytes,
        sufficient: available_bytes >= required_bytes,
    })
}
pub(crate) fn inspect_space(
    dest: &BlobStore,
    payload: u64,
    objects: u64,
) -> Result<BackupSpace, BackupError> {
    space_from_capacity(
        payload,
        objects,
        dest.capacity().map_err(|_| BackupError::Unavailable)?,
    )
}
#[cfg(test)]
fn require_space(dest: &BlobStore, payload: u64, objects: u64) -> Result<(), BackupError> {
    required_space(payload, objects)?;
    if !inspect_space(dest, payload, objects)?.sufficient {
        return Err(BackupError::Limit);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum BackupPhase {
    #[default]
    Idle,
    Validate,
    Preflight,
    BeforeStage,
    Streaming,
    BeforePublish,
    Verify,
    Complete,
}

/// A bounded, path-free observation of one explicit local operation. It is
/// not a durable journal or capacity reservation. In particular accepted
/// bytes are a lower bound (a failing write_all may have written a prefix).
/// Published objects count only verified successful publications: an error
/// after rename but before the final sync may leave additional uncertain data.
/// On any failed operation, `destination_started` warns that artifacts may
/// remain. Complete is set only when the existing operation returned success.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct BackupReport {
    pub phase: BackupPhase,
    pub checks_attempted: u64,
    pub observations: u64,
    /// Last attempted observation, absent if that capacity query failed.
    /// This is a historical sample, not the current free space after completion.
    pub latest_space: Option<BackupSpace>,
    pub min_available_bytes: Option<u64>,
    pub accepted_bytes: u64,
    pub published_objects: u64,
    pub destination_started: bool,
    pub error: Option<BackupError>,
    /// Typed storage fault if a real verification read or staging/publication
    /// operation reported one. Never an OS error string, path, ID or secret.
    pub storage_error: Option<BlobError>,
}

/// Caller-owned report, reset for each explicit maintenance operation.
/// No background polling, network, paths, IDs, secrets, or logs.
#[derive(Default)]
pub(crate) struct BackupMonitor {
    report: BackupReport,
    #[cfg(test)]
    capacity_fixture: Option<Box<dyn FnMut(BackupPhase) -> Result<(u64, u64), BackupError>>>,
}
impl BackupMonitor {
    pub(crate) fn report(&self) -> BackupReport {
        self.report
    }

    /// Preserve the underlying bounded storage category without changing the
    /// established business error or granting recovery/restore authority.
    fn storage_failure(&mut self, error: BlobError, mapped: BackupError) -> BackupError {
        self.report.storage_error = Some(error);
        mapped
    }

    pub(crate) fn run<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T, BackupError>,
    ) -> Result<T, BackupError> {
        self.report = BackupReport {
            phase: BackupPhase::Validate,
            ..BackupReport::default()
        };
        let result = operation(self);
        match &result {
            Ok(_) => self.report.phase = BackupPhase::Complete,
            Err(error) => self.report.error = Some(*error),
        }
        result
    }

    fn check(
        &mut self,
        dest: &BlobStore,
        payload: u64,
        objects: u64,
        phase: BackupPhase,
    ) -> Result<(), BackupError> {
        self.report.phase = phase;
        self.report.latest_space = None; // never present a stale reading as current.
        if self.report.checks_attempted >= MAX_MONITOR_CHECKS {
            return Err(BackupError::Limit);
        }
        self.report.checks_attempted += 1;
        required_space(payload, objects)?;
        // The real capacity is always queried through the authorized directory
        // handle. Fault injection cannot be selected by production callers.
        #[cfg(test)]
        let capacity = match &mut self.capacity_fixture {
            Some(fixture) => fixture(phase)?,
            None => dest.capacity().map_err(|_| BackupError::Unavailable)?,
        };
        #[cfg(not(test))]
        let capacity = dest.capacity().map_err(|_| BackupError::Unavailable)?;
        let space = space_from_capacity(payload, objects, capacity)?;
        self.report.observations += 1;
        self.report.latest_space = Some(space);
        self.report.min_available_bytes = Some(
            self.report
                .min_available_bytes
                .map_or(space.available_bytes, |prior| {
                    prior.min(space.available_bytes)
                }),
        );
        if !space.sufficient {
            return Err(BackupError::Limit);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn with_capacity_fixture(
        probe: impl FnMut(BackupPhase) -> Result<(u64, u64), BackupError> + 'static,
    ) -> Self {
        Self {
            capacity_fixture: Some(Box::new(probe)),
            ..Self::default()
        }
    }
}

/// Existing BlobStore staging writes at most 64 KiB per read and then
/// revalidates the part. Recheck remaining payload and margin immediately
/// before every read (including the oversized-stream/EOF probe). A failed
/// check surfaces as a read error, so the existing staging path poisons
/// the part and never calls publication.
struct MonitoredRead<'a> {
    input: &'a [u8],
    dest: &'a BlobStore,
    monitor: &'a mut BackupMonitor,
    payload_left: u64,
    objects_left: u64,
    failure: Option<BackupError>,
}
impl Read for MonitoredRead<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Err(error) = self.monitor.check(
            self.dest,
            self.payload_left,
            self.objects_left,
            BackupPhase::Streaming,
        ) {
            self.failure = Some(error);
            return Err(io::Error::other("backup space unavailable or insufficient"));
        }
        let count = self.input.read(buf)?;
        self.payload_left = self.payload_left.checked_sub(count as u64).ok_or_else(|| {
            self.failure = Some(BackupError::Integrity);
            io::Error::other("backup size mismatch")
        })?;
        Ok(count)
    }
}

fn write_object(
    dest: &BlobStore,
    id: BlobId,
    data: &[u8],
    hash: &Digest,
    payload_left: u64,
    objects_left: u64,
    monitor: &mut BackupMonitor,
) -> Result<(), BackupError> {
    let size = data.len() as u64;
    let remainder = payload_left.checked_sub(size).ok_or(BackupError::Limit)?;
    monitor.check(dest, payload_left, objects_left, BackupPhase::BeforeStage)?;
    // Stage creation may leave an uncertain part on failure. Never auto-clean
    // or allow a retry into the same nonempty destination.
    monitor.report.destination_started = true;
    let mut stage = dest.stage(id, size).map_err(|error| {
        monitor.report.storage_error = Some(error);
        BackupError::Unavailable
    })?;
    let (write_result, failure) = {
        let mut reader = MonitoredRead {
            input: data,
            dest,
            monitor,
            payload_left,
            objects_left,
            failure: None,
        };
        let result = dest.append_stream(&mut stage, &mut reader);
        (result, reader.failure)
    };
    monitor.report.accepted_bytes = monitor
        .report
        .accepted_bytes
        .checked_add(stage.written)
        .ok_or(BackupError::Limit)?;
    write_result.map_err(|error| {
        if failure.is_none() {
            monitor.report.storage_error = Some(error);
        }
        failure.unwrap_or(BackupError::Unavailable)
    })?;
    // The part already occupies disk space. Budget for the remaining objects
    // and publication overhead, not the bytes already accepted.
    monitor.check(dest, remainder, objects_left, BackupPhase::BeforePublish)?;
    monitor.report.phase = BackupPhase::Verify;
    dest.verify_publish(stage, hash).map_err(|error| {
        monitor.report.storage_error = Some(error);
        BackupError::Integrity
    })?;
    monitor.report.published_objects = monitor
        .report
        .published_objects
        .checked_add(1)
        .ok_or(BackupError::Limit)?;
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
    monitor: &mut BackupMonitor,
) -> Result<BackupReceipt, BackupError> {
    capture_kind(
        metadata,
        source,
        dest,
        confirmed,
        ArchiveKind::LegacyFixture,
        monitor,
    )
}

pub(crate) fn capture_projection(
    metadata: &mut MetadataStore,
    source: &BlobStore,
    dest: &BlobStore,
    confirmed: bool,
    monitor: &mut BackupMonitor,
) -> Result<BackupReceipt, BackupError> {
    capture_kind(
        metadata,
        source,
        dest,
        confirmed,
        ArchiveKind::CredentialFreeV5,
        monitor,
    )
}

fn capture_kind(
    metadata: &mut MetadataStore,
    source: &BlobStore,
    dest: &BlobStore,
    confirmed: bool,
    kind: ArchiveKind,
    monitor: &mut BackupMonitor,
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
            .map_err(|error| monitor.storage_failure(error, BackupError::Integrity))?;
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
    monitor.check(dest, size, 1, BackupPhase::Preflight)?;
    let id = BlobStore::fresh_id().map_err(|_| BackupError::Unavailable)?;
    write_object(dest, id.clone(), &archive, &hash, size, 1, monitor)?;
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
    verify_kind(source, receipt, confirmed, ArchiveKind::LegacyFixture, None)
}

pub(crate) fn verify_projection(
    source: &BlobStore,
    receipt: &BackupReceipt,
    confirmed: bool,
) -> Result<VerifiedArchive, BackupError> {
    verify_kind(
        source,
        receipt,
        confirmed,
        ArchiveKind::CredentialFreeV5,
        None,
    )
}

fn verify_kind(
    source: &BlobStore,
    receipt: &BackupReceipt,
    confirmed: bool,
    kind: ArchiveKind,
    monitor: Option<&mut BackupMonitor>,
) -> Result<VerifiedArchive, BackupError> {
    if !confirmed {
        return Err(BackupError::Refused);
    }
    let archive = source
        .read_verified(&receipt.id, receipt.size, &receipt.hash)
        .map_err(|error| match monitor {
            Some(monitor) => monitor.storage_failure(error, BackupError::Integrity),
            None => BackupError::Integrity,
        })?;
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
    monitor: &mut BackupMonitor,
) -> Result<MetadataStore, BackupError> {
    restore_kind(
        source,
        dest,
        receipt,
        accounts,
        confirmed,
        ArchiveKind::LegacyFixture,
        monitor,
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
    monitor: &mut BackupMonitor,
) -> Result<MetadataStore, BackupError> {
    restore_kind(
        source,
        dest,
        receipt,
        accounts,
        confirmed,
        ArchiveKind::CredentialFreeV5,
        monitor,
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
        &mut BackupMonitor::default(),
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
    monitor: &mut BackupMonitor,
    mut after_publish: impl FnMut(usize) -> Result<(), BackupError>,
) -> Result<MetadataStore, BackupError> {
    if !confirmed
        || source.same_root(dest)
        || !dest.empty_root().map_err(|_| BackupError::Refused)?
    {
        return Err(BackupError::Refused);
    }
    let verified = verify_kind(source, receipt, true, kind, Some(&mut *monitor))?;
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
    let mut payload_left = payload;
    let mut objects_left = verified.blobs.len() as u64;
    monitor.check(dest, payload_left, objects_left, BackupPhase::Preflight)?;
    for (index, (record, bytes)) in verified.blobs.iter().enumerate() {
        write_object(
            dest,
            record.id.clone(),
            bytes,
            &record.hash,
            payload_left,
            objects_left,
            monitor,
        )?;
        payload_left = payload_left
            .checked_sub(record.size)
            .ok_or(BackupError::Integrity)?;
        objects_left = objects_left.checked_sub(1).ok_or(BackupError::Integrity)?;
        if dest
            .read_verified(&record.id, record.size, &record.hash)
            .map_err(|error| monitor.storage_failure(error, BackupError::Integrity))?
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
    fn backup_monitor_bounds_observations_and_reports_check_limit() {
        let root = crate::blob_store::tests::RootFixture::new();
        let store = root.store();
        let mut monitor = BackupMonitor::with_capacity_fixture(|_| Ok((64 << 20, 32 << 20)));
        let result = monitor.run(|monitor| {
            for _ in 0..MAX_MONITOR_CHECKS {
                monitor.check(&store, 0, 0, BackupPhase::Streaming)?;
            }
            monitor.check(&store, 0, 0, BackupPhase::Streaming)
        });
        assert_eq!(result, Err(BackupError::Limit));
        let report = monitor.report();
        assert_eq!(report.phase, BackupPhase::Streaming);
        assert_eq!(report.error, Some(BackupError::Limit));
        assert_eq!(report.checks_attempted, MAX_MONITOR_CHECKS);
        assert_eq!(report.observations, MAX_MONITOR_CHECKS);
        assert_eq!(report.latest_space, None);
        assert_eq!(report.min_available_bytes, Some(32 << 20));
        assert!(!report.destination_started);
        assert!(store.empty_root().unwrap());
    }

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
