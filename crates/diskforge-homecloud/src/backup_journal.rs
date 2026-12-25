//! Redacted, explicit maintenance observations using the existing immutable
//! BlobStore publication/receipt contract. No generic journal restore authority,
//! network, UI, scheduler or production path constructor.
use crate::{
    backup::{digest, BackupError, BackupMonitor, BackupPhase, BackupReport},
    blob_store::{BlobError, BlobStore},
    storage_limits::{MAX_BLOB_BYTES, MAX_UPLOAD_ROWS},
};
use cap_std::fs::Dir;
use diskforge_domain::{homecloud::contract::BlobId, syncforge::sync_contract::Digest};

const MAX_RECORDS: usize = 128;
const MAX_RECORD_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObservedBackup {
    CaptureFixture,
    RestoreFixture,
    CaptureCredentialFree,
    RestoreCredentialFree,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum JournalError {
    Refused,
    Full,
    Integrity,
    Unconfirmed,
}

/// Only redacted values and the journal object's own opaque receipt. Not a
/// backup receipt, remote ID, user path, content digest or an authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ObservationReceipt {
    ordinal: usize,
    kind: ObservedBackup,
    report: BackupReport,
    id: BlobId,
    bytes: u64,
    hash: Digest,
}
impl ObservationReceipt {
    pub(crate) fn report(&self) -> BackupReport {
        self.report
    }
}

/// Preserve actual backup outcome separately from logging success/failure.
/// In particular, if logging fails after publication, do not claim rollback
/// or repeat the backup on the user's behalf.
pub(crate) struct ObservedOutcome<T> {
    pub operation: Result<T, BackupError>,
    pub observation: Result<ObservationReceipt, JournalError>,
}

fn encode(
    ordinal: usize,
    kind: ObservedBackup,
    report: BackupReport,
) -> Result<Vec<u8>, JournalError> {
    if ordinal == 0
        || ordinal > MAX_RECORDS
        || report.phase == BackupPhase::Idle
        || (report.phase == BackupPhase::Complete) != report.error.is_none()
        || (report.error.is_none() && report.storage_error.is_some())
        || report.checks_attempted > 1024
        || report.observations > report.checks_attempted
        || report.accepted_bytes > MAX_BLOB_BYTES
        || report.published_objects > MAX_UPLOAD_ROWS as u64
        || (!report.destination_started
            && (report.accepted_bytes != 0 || report.published_objects != 0))
        || (report.observations == 0) != report.min_available_bytes.is_none()
    {
        return Err(JournalError::Integrity);
    }
    if let Some(space) = report.latest_space {
        if space.available_bytes > space.total_bytes
            || space.sufficient != (space.available_bytes >= space.required_bytes)
            || report
                .min_available_bytes
                .is_none_or(|n| n > space.available_bytes)
        {
            return Err(JournalError::Integrity);
        }
    }
    // Explicit exhaustive enums; every value below is a fixed token,
    // bounded numeric field or option. No formatting of user/OS strings.
    let kind = match kind {
        ObservedBackup::CaptureFixture => "capture_fixture",
        ObservedBackup::RestoreFixture => "restore_fixture",
        ObservedBackup::CaptureCredentialFree => "capture_credential_free",
        ObservedBackup::RestoreCredentialFree => "restore_credential_free",
    };
    let phase = match report.phase {
        BackupPhase::Idle => return Err(JournalError::Integrity),
        BackupPhase::Validate => "validate",
        BackupPhase::Preflight => "preflight",
        BackupPhase::BeforeStage => "before_stage",
        BackupPhase::Streaming => "streaming",
        BackupPhase::BeforePublish => "before_publish",
        BackupPhase::Verify => "verify",
        BackupPhase::Complete => "complete",
    };
    let error = match report.error {
        None => "none",
        Some(BackupError::Refused) => "refused",
        Some(BackupError::Limit) => "limit",
        Some(BackupError::Integrity) => "integrity",
        Some(BackupError::Unavailable) => "unavailable",
    };
    let storage_error = match report.storage_error {
        None => "none",
        Some(BlobError::Refused) => "refused",
        Some(BlobError::Collision) => "collision",
        Some(BlobError::Limit) => "limit",
        Some(BlobError::Interrupted) => "interrupted",
        Some(BlobError::Integrity) => "integrity",
        Some(BlobError::Unavailable) => "unavailable",
    };
    let sample = report.latest_space.map_or_else(
        || "unknown".to_owned(),
        |s| {
            format!(
                "{},{},{},{}",
                s.total_bytes, s.available_bytes, s.required_bytes, s.sufficient
            )
        },
    );
    let minimum = report
        .min_available_bytes
        .map_or_else(|| "unknown".to_owned(), |v| v.to_string());
    let bytes = format!(
        "DFHC-OBS1\nordinal={ordinal}\nkind={kind}\nphase={phase}\nattempts={}\nobservations={}\nlatest_space={sample}\nminimum={minimum}\naccepted_bytes={}\npublished_objects={}\ndestination_started={}\nerror={error}\nstorage_error={storage_error}\n",
        report.checks_attempted, report.observations, report.accepted_bytes,
        report.published_objects, report.destination_started,
    ).into_bytes();
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(JournalError::Full);
    }
    Ok(bytes)
}

/// Explicit authorisation of a separate private directory is required.
/// No automatic path construction or discovery. Receipts must be retained
/// independently to re-read the bounded, immutable journal; no automatic
/// recovery of records with unknown proof, purge, retry or resume.
pub(crate) struct BackupObservationJournal {
    store: BlobStore,
    receipts: Vec<ObservationReceipt>,
}

impl BackupObservationJournal {
    pub(crate) fn open(root: Dir, receipts: Vec<ObservationReceipt>) -> Result<Self, JournalError> {
        let journal = Self {
            store: BlobStore::from_dir(root).map_err(|_| JournalError::Refused)?,
            receipts,
        };
        journal.verify_inventory()?;
        Ok(journal)
    }

    fn verify_inventory(&self) -> Result<(), JournalError> {
        if self.receipts.len() > MAX_RECORDS {
            return Err(JournalError::Full);
        }
        if !self
            .store
            .matches_inventory(self.receipts.iter().map(|r| r.id.clone()))
            .map_err(|_| JournalError::Unconfirmed)?
        {
            return Err(JournalError::Integrity);
        }
        for (i, receipt) in self.receipts.iter().enumerate() {
            if receipt.ordinal != i + 1 || receipt.bytes > MAX_RECORD_BYTES as u64 {
                return Err(JournalError::Integrity);
            }
            let expected = encode(receipt.ordinal, receipt.kind, receipt.report)?;
            let actual = self
                .store
                .read_verified(&receipt.id, receipt.bytes, &receipt.hash)
                .map_err(|_| JournalError::Integrity)?;
            if actual != expected {
                return Err(JournalError::Integrity);
            }
        }
        Ok(())
    }

    /// Check all affected root identities and the journal before running
    /// any backup. Equal/nested roots or unknown metadata walks are refused.
    pub(crate) fn preflight(&self, affected: &[&BlobStore]) -> Result<(), JournalError> {
        if affected.is_empty()
            || affected
                .iter()
                .any(|root| self.store.disjoint_root(root) != Ok(true))
        {
            return Err(JournalError::Refused);
        }
        self.verify_inventory()?;
        if self.receipts.len() >= MAX_RECORDS {
            return Err(JournalError::Full);
        }
        Ok(())
    }

    /// Only call after a real BackupMonitor-run operation. The already
    /// verified common stage/publish/sync path supplies durability and
    /// no-replace semantics. Failure may leave an uncertain part or record;
    /// the next inventory verification will refuse any unknown artifact.
    pub(crate) fn record(
        &mut self,
        kind: ObservedBackup,
        monitor: &BackupMonitor,
    ) -> Result<ObservationReceipt, JournalError> {
        self.verify_inventory()?;
        let report = monitor.report();
        let ordinal = self.receipts.len() + 1;
        let bytes = encode(ordinal, kind, report)?;
        let hash = digest(&bytes).map_err(|_| JournalError::Integrity)?;
        let id = BlobStore::fresh_id().map_err(|_| JournalError::Unconfirmed)?;
        let mut pending = self
            .store
            .stage(id, bytes.len() as u64)
            .map_err(|_| JournalError::Unconfirmed)?;
        self.store
            .append_stream(&mut pending, &mut &bytes[..])
            .map_err(|_| JournalError::Unconfirmed)?;
        let verified = self
            .store
            .verify_publish(pending, &hash)
            .map_err(|_| JournalError::Unconfirmed)?;
        let receipt = ObservationReceipt {
            ordinal,
            kind,
            report,
            id: verified.id().clone(),
            bytes: verified.bytes(),
            hash: verified.hash().clone(),
        };
        self.receipts.push(receipt.clone());
        Ok(receipt)
    }

    pub(crate) fn receipts(&self) -> Result<Vec<ObservationReceipt>, JournalError> {
        self.verify_inventory()?;
        Ok(self.receipts.clone())
    }
}
