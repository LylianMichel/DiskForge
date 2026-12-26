//! Local Linux-only direct service using existing session and metadata authority.
//! No IPC, route, server or automatic filesystem discovery.
use crate::{
    accounts::AccountStore,
    blob_store::{BlobError, BlobStore, PendingBlob},
    local_service::{FolderView, LocalError, LocalService},
    metadata::{FileObservation, FolderObservation, FolderRow, MetadataError, OrganizationError},
    sessions::SessionToken,
    share_audit::{ShareAction, ShareAudit, ShareAuditEvent},
    shares::{CreatedShare, GrantId, ShareError, SharePermission, ShareStore},
};
use cap_std::fs::Dir;
use diskforge_domain::{
    homecloud::contract::{AccountId, BlobId, DisplayName, FileId, FolderId, VersionId},
    syncforge::sync_contract::Digest,
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageError {
    Refused,
    Limit,
    Interrupted,
    Integrity,
    Unavailable,
}
impl From<LocalError> for StorageError {
    fn from(error: LocalError) -> Self {
        match error {
            LocalError::Refused => Self::Refused,
            LocalError::Unavailable => Self::Unavailable,
        }
    }
}
impl From<MetadataError> for StorageError {
    fn from(error: MetadataError) -> Self {
        match error {
            MetadataError::Refused => Self::Refused,
            MetadataError::Quota => Self::Limit,
            MetadataError::Unavailable => Self::Unavailable,
        }
    }
}
impl From<BlobError> for StorageError {
    fn from(error: BlobError) -> Self {
        match error {
            BlobError::Refused | BlobError::Collision => Self::Refused,
            BlobError::Limit => Self::Limit,
            BlobError::Interrupted => Self::Interrupted,
            BlobError::Integrity => Self::Integrity,
            BlobError::Unavailable => Self::Unavailable,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadResult {
    pub file: FileId,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DownloadResult {
    pub label: DisplayName,
    pub size_bytes: u64,
}

/// Independently observed committed metadata, not a permission or a path.
/// A later download must revalidate the session and this exact revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DownloadProof {
    pub file: FileId,
    pub label: DisplayName,
    pub revision: u64,
    pub size_bytes: u64,
    pub digest: Digest,
}

// Upload reference is opaque and must be resolved only through the session
// and exact reservation scope; possession alone carries no permission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadRef(BlobId);
impl UploadRef {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
    pub fn new(opaque: &str) -> Result<Self, StorageError> {
        if opaque.len() != 32
            || !opaque
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(StorageError::Refused);
        }
        Ok(Self(
            BlobId::new(opaque).map_err(|_| StorageError::Refused)?,
        ))
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadProgress {
    pub reference: UploadRef,
    pub received: u64,
    pub expected: u64,
    pub prefix_sha256: String,
}
struct PendingTransfer {
    owner: AccountId,
    folder: FolderId,
    label: DisplayName,
    expected_hash: Digest,
    version_target: Option<(FileId, u64)>,
    stage: PendingBlob,
}

pub struct StorageService {
    local: LocalService,
    blobs: BlobStore,
    pending: BTreeMap<BlobId, PendingTransfer>,
    shares: ShareStore,
    share_audit: ShareAudit,
    // Last field: SQLite, blobs and pending descriptors drop before the lock.
    _durable_lease: Option<crate::durable::DurableLease>,
}

impl StorageService {
    pub fn isolated(accounts: AccountStore, directory: Dir) -> Result<Self, StorageError> {
        Ok(Self {
            local: LocalService::isolated(accounts)?,
            blobs: BlobStore::from_dir(directory)?,
            pending: BTreeMap::new(),
            shares: ShareStore::default(),
            share_audit: ShareAudit::default(),
            _durable_lease: None,
        })
    }
    pub(crate) fn durable(
        metadata: crate::metadata::MetadataStore,
        directory: Dir,
        lease: crate::durable::DurableLease,
    ) -> Result<Self, crate::durable::DurableError> {
        use crate::durable::DurableError;
        let blobs = BlobStore::from_dir(directory).map_err(|_| DurableError::Refused)?;
        let reservations = metadata
            .reservation_count()
            .map_err(|_| DurableError::Refused)?;
        // An interrupted process or a charged orphan must not be silently erased,
        // reclaimed or promoted to committed data. Keep evidence for maintenance.
        if reservations != 0 {
            return Err(DurableError::RecoveryRequired { reservations });
        }
        let inventory = metadata
            .backup_inventory()
            .map_err(|_| DurableError::RecoveryRequired { reservations: 0 })?;
        if !blobs
            .matches_inventory(inventory.iter().map(|record| record.id.clone()))
            .map_err(|_| DurableError::Refused)?
        {
            return Err(DurableError::RecoveryRequired { reservations: 0 });
        }
        for record in inventory {
            blobs
                .read_verified(&record.id, record.size, &record.hash)
                .map_err(|_| DurableError::RecoveryRequired { reservations: 0 })?;
        }
        Ok(Self {
            local: LocalService::durable(metadata).map_err(|_| DurableError::Unavailable)?,
            blobs,
            pending: BTreeMap::new(),
            shares: ShareStore::default(),
            share_audit: ShareAudit::default(),
            _durable_lease: Some(lease),
        })
    }

    pub(crate) fn provision_durable_account(
        &mut self,
        owner: &AccountId,
        password: &[u8],
        root: &FolderId,
        label: &DisplayName,
        quota: u64,
    ) -> Result<(), crate::durable::DurableError> {
        use crate::durable::DurableError;
        if !self.local.is_durable() {
            return Err(DurableError::Refused);
        }
        let phc =
            crate::accounts::prepare_persisted_hash(password).map_err(|_| DurableError::Refused)?;
        self.local
            .metadata
            .provision_durable_account(owner, root, label, &phc, quota)
            .map_err(|_| DurableError::Refused)
    }

    // Trusted local maintenance path only, intentionally not exposed through IPC.
    pub(crate) fn capture_backup(
        &mut self,
        destination: Dir,
        confirmed: bool,
    ) -> Result<crate::backup::BackupReceipt, crate::backup::BackupError> {
        self.capture_backup_monitored(destination, confirmed, &mut Default::default())
    }

    pub(crate) fn capture_backup_monitored(
        &mut self,
        destination: Dir,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
    ) -> Result<crate::backup::BackupReceipt, crate::backup::BackupError> {
        use crate::backup::BackupError;
        monitor.run(|monitor| {
            // The v4 fixture archive format deliberately excludes durable credentials.
            if self.local.is_durable() || !self.pending.is_empty() || !confirmed {
                return Err(BackupError::Refused);
            }
            let dest = BlobStore::from_dir(destination).map_err(|_| BackupError::Refused)?;
            crate::backup::capture(
                &mut self.local.metadata,
                &self.blobs,
                &dest,
                confirmed,
                monitor,
            )
        })
    }

    /// Distinct credential-free recovery archive; never exports the durable
    /// v5 database file. Dormant maintenance method, no IPC/CLI/route.
    pub(crate) fn capture_credential_free_backup(
        &mut self,
        destination: Dir,
        confirmed: bool,
    ) -> Result<crate::backup::BackupReceipt, crate::backup::BackupError> {
        self.capture_credential_free_backup_monitored(
            destination,
            confirmed,
            &mut Default::default(),
        )
    }

    pub(crate) fn capture_credential_free_backup_monitored(
        &mut self,
        destination: Dir,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
    ) -> Result<crate::backup::BackupReceipt, crate::backup::BackupError> {
        use crate::backup::BackupError;
        monitor.run(|monitor| {
            if !self.local.is_durable() || !self.pending.is_empty() || !confirmed {
                return Err(BackupError::Refused);
            }
            let dest = BlobStore::from_dir(destination).map_err(|_| BackupError::Refused)?;
            crate::backup::capture_projection(
                &mut self.local.metadata,
                &self.blobs,
                &dest,
                confirmed,
                monitor,
            )
        })
    }

    /// Trusted local recovery only: re-provisioned identities explicitly
    /// provided by trusted maintenance caller; no secrets restored.
    pub(crate) fn restore_backup(
        accounts: AccountStore,
        archive: Dir,
        destination: Dir,
        receipt: &crate::backup::BackupReceipt,
        confirmed: bool,
    ) -> Result<Self, crate::backup::BackupError> {
        Self::restore_backup_monitored(
            accounts,
            archive,
            destination,
            receipt,
            confirmed,
            &mut Default::default(),
        )
    }

    pub(crate) fn restore_backup_monitored(
        accounts: AccountStore,
        archive: Dir,
        destination: Dir,
        receipt: &crate::backup::BackupReceipt,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
    ) -> Result<Self, crate::backup::BackupError> {
        use crate::backup::BackupError;
        monitor.run(|monitor| {
            if !confirmed {
                return Err(BackupError::Refused);
            }
            let source = BlobStore::from_dir(archive).map_err(|_| BackupError::Refused)?;
            let dest = BlobStore::from_dir(destination).map_err(|_| BackupError::Refused)?;
            let metadata =
                crate::backup::restore(&source, &dest, receipt, &accounts, confirmed, monitor)?;
            Ok(Self::restored_fixture(accounts, metadata, dest))
        })
    }

    /// Restore the versioned credential-free archive into a new isolated
    /// capability only. The caller must explicitly provision *new* passwords
    /// for the exact account set; nothing is imported from old credentials.
    /// No durable v5 database, service lease, route or IPC is activated.
    pub(crate) fn restore_credential_free_backup(
        accounts: AccountStore,
        archive: Dir,
        destination: Dir,
        receipt: &crate::backup::BackupReceipt,
        confirmed: bool,
    ) -> Result<Self, crate::backup::BackupError> {
        Self::restore_credential_free_backup_monitored(
            accounts,
            archive,
            destination,
            receipt,
            confirmed,
            &mut Default::default(),
        )
    }

    pub(crate) fn restore_credential_free_backup_monitored(
        accounts: AccountStore,
        archive: Dir,
        destination: Dir,
        receipt: &crate::backup::BackupReceipt,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
    ) -> Result<Self, crate::backup::BackupError> {
        use crate::backup::BackupError;
        monitor.run(|monitor| {
            if !confirmed {
                return Err(BackupError::Refused);
            }
            let source = BlobStore::from_dir(archive).map_err(|_| BackupError::Refused)?;
            let dest = BlobStore::from_dir(destination).map_err(|_| BackupError::Refused)?;
            let metadata = crate::backup::restore_projection(
                &source, &dest, receipt, &accounts, confirmed, monitor,
            )?;
            Ok(Self::restored_fixture(accounts, metadata, dest))
        })
    }

    /// Explicit local maintenance + separate redacted journal capability.
    /// No default logging, scheduler, route or IPC. The backup outcome is
    /// preserved even if the subsequent observation publication is uncertain.
    pub(crate) fn capture_backup_journaled(
        &mut self,
        destination: Dir,
        credential_free: bool,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
        journal: &mut crate::backup_journal::BackupObservationJournal,
    ) -> Result<
        crate::backup_journal::ObservedOutcome<crate::backup::BackupReceipt>,
        crate::backup_journal::JournalError,
    > {
        use crate::backup_journal::{JournalError, ObservedBackup, ObservedOutcome};
        if !confirmed {
            // Journal selection does not consent to the backup itself.
            // No monitor run, publication or durable observation on refusal.
            return Err(JournalError::Refused);
        }
        let destination_scope =
            BlobStore::from_dir(destination.try_clone().map_err(|_| JournalError::Refused)?)
                .map_err(|_| JournalError::Refused)?;
        journal.preflight(&[&self.blobs, &destination_scope])?;
        let (kind, operation) = if credential_free {
            (
                ObservedBackup::CaptureCredentialFree,
                self.capture_credential_free_backup_monitored(destination, confirmed, monitor),
            )
        } else {
            (
                ObservedBackup::CaptureFixture,
                self.capture_backup_monitored(destination, confirmed, monitor),
            )
        };
        let observation = journal
            .preflight(&[&self.blobs, &destination_scope])
            .and_then(|_| journal.record(kind, monitor));
        Ok(ObservedOutcome {
            operation,
            observation,
        })
    }

    pub(crate) fn restore_backup_journaled(
        accounts: AccountStore,
        archive: Dir,
        destination: Dir,
        receipt: &crate::backup::BackupReceipt,
        credential_free: bool,
        confirmed: bool,
        monitor: &mut crate::backup::BackupMonitor,
        journal: &mut crate::backup_journal::BackupObservationJournal,
    ) -> Result<crate::backup_journal::ObservedOutcome<Self>, crate::backup_journal::JournalError>
    {
        use crate::backup_journal::{JournalError, ObservedBackup, ObservedOutcome};
        if !confirmed {
            return Err(JournalError::Refused);
        }
        let archive_scope =
            BlobStore::from_dir(archive.try_clone().map_err(|_| JournalError::Refused)?)
                .map_err(|_| JournalError::Refused)?;
        let destination_scope =
            BlobStore::from_dir(destination.try_clone().map_err(|_| JournalError::Refused)?)
                .map_err(|_| JournalError::Refused)?;
        journal.preflight(&[&archive_scope, &destination_scope])?;
        let (kind, operation) = if credential_free {
            (
                ObservedBackup::RestoreCredentialFree,
                Self::restore_credential_free_backup_monitored(
                    accounts,
                    archive,
                    destination,
                    receipt,
                    confirmed,
                    monitor,
                ),
            )
        } else {
            (
                ObservedBackup::RestoreFixture,
                Self::restore_backup_monitored(
                    accounts,
                    archive,
                    destination,
                    receipt,
                    confirmed,
                    monitor,
                ),
            )
        };
        let observation = journal
            .preflight(&[&archive_scope, &destination_scope])
            .and_then(|_| journal.record(kind, monitor));
        Ok(ObservedOutcome {
            operation,
            observation,
        })
    }

    fn restored_fixture(
        accounts: AccountStore,
        metadata: crate::metadata::MetadataStore,
        dest: BlobStore,
    ) -> Self {
        // New isolated session, share and audit state; never resurrect tokens.
        Self {
            local: LocalService::restored_isolated(accounts, metadata),
            blobs: dest,
            pending: BTreeMap::new(),
            shares: ShareStore::default(),
            share_audit: ShareAudit::default(),
            _durable_lease: None,
        }
    }
    pub fn login(
        &mut self,
        account: &AccountId,
        password: &[u8],
    ) -> Result<SessionToken, StorageError> {
        Ok(self.local.login(account, password)?)
    }
    pub fn roots(&mut self, bearer: &[u8]) -> Result<Vec<FolderRow>, StorageError> {
        Ok(self.local.roots(bearer)?)
    }
    pub fn files(&mut self, bearer: &[u8], folder: &FolderId) -> Result<FolderView, StorageError> {
        Ok(self.local.files(bearer, folder)?)
    }
    pub fn observe_folder(
        &mut self,
        bearer: &[u8],
        id: &FolderId,
    ) -> Result<FolderObservation, OrganizationError> {
        self.local.observe_folder(bearer, id)
    }
    pub fn observe_file(
        &mut self,
        bearer: &[u8],
        id: &FileId,
    ) -> Result<FileObservation, OrganizationError> {
        self.local.observe_file(bearer, id)
    }
    pub fn create_folder(
        &mut self,
        bearer: &[u8],
        parent: Option<&FolderId>,
        label: &str,
    ) -> Result<FolderObservation, OrganizationError> {
        self.local.create_folder(bearer, parent, label)
    }
    pub fn organize_folder(
        &mut self,
        bearer: &[u8],
        id: &FolderId,
        revision: u64,
        parent: Option<&FolderId>,
        label: &str,
    ) -> Result<FolderObservation, OrganizationError> {
        self.local
            .organize_folder(bearer, id, revision, parent, label)
    }
    pub fn organize_file(
        &mut self,
        bearer: &[u8],
        id: &FileId,
        revision: u64,
        parent: &FolderId,
        label: &str,
    ) -> Result<FileObservation, OrganizationError> {
        self.local
            .organize_file(bearer, id, revision, parent, label)
    }

    pub fn browse_catalog(
        &mut self,
        bearer: &[u8],
        request: &crate::metadata::CatalogRequest,
    ) -> Result<crate::metadata::CatalogPage, OrganizationError> {
        self.local.browse_catalog(bearer, request)
    }

    pub fn list_versions(
        &mut self,
        bearer: &[u8],
        file: &FileId,
    ) -> Result<Vec<crate::metadata::VersionObservation>, OrganizationError> {
        self.local.list_versions(bearer, file)
    }
    pub fn list_trash(
        &mut self,
        bearer: &[u8],
    ) -> Result<Vec<crate::metadata::TrashObservation>, OrganizationError> {
        self.local.list_trash(bearer)
    }
    pub fn trash_file(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        confirmed: bool,
    ) -> Result<crate::metadata::TrashObservation, OrganizationError> {
        self.local.trash_file(bearer, file, revision, confirmed)
    }

    pub fn begin_version_upload(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        size: u64,
        expected_hash: &str,
    ) -> Result<UploadProgress, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let observed = self
            .local
            .metadata
            .observe_file(&owner, file)
            .map_err(|_| StorageError::Refused)?;
        if observed.revision != revision {
            return Err(StorageError::Refused);
        }
        self.local
            .metadata
            .list_versions(&owner, file)
            .map_err(|_| StorageError::Refused)?;
        let hash = Digest::new(expected_hash).map_err(|_| StorageError::Refused)?;
        let id = BlobStore::fresh_id()?;
        self.local
            .metadata
            .reserve_upload(&owner, &observed.folder, &id, size)?;
        let mut stage = self.blobs.stage(id.clone(), size)?;
        let prefix_sha256 = self.blobs.prefix_proof(&mut stage)?;
        let progress = UploadProgress {
            reference: UploadRef(id.clone()),
            received: 0,
            expected: size,
            prefix_sha256,
        };
        self.pending.insert(
            id,
            PendingTransfer {
                owner,
                folder: observed.folder,
                label: observed.label,
                expected_hash: hash,
                version_target: Some((file.clone(), revision)),
                stage,
            },
        );
        Ok(progress)
    }

    /// Restore a selected immutable version to an explicitly chosen free label.
    /// No replacement, filesystem path, quota refund or physical deletion.
    pub fn restore_trash(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        version: &VersionId,
        target: &FolderId,
        label: &str,
        confirmed: bool,
    ) -> Result<FileObservation, OrganizationError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(|_| OrganizationError::Refused)?;
        let label = DisplayName::new(label).map_err(|_| OrganizationError::Refused)?;
        let plan = self
            .local
            .metadata
            .prepare_restore(&owner, file, revision, version, target, &label, confirmed)?;
        // Read immutable committed bytes and verify SHA-256 before changing metadata.
        self.blobs
            .read_verified(&plan.blob, plan.bytes, &plan.hash)
            .map_err(|_| OrganizationError::Refused)?;
        if self
            .local
            .sessions
            .resolve(bearer)
            .map_err(|_| OrganizationError::Refused)?
            != owner
        {
            return Err(OrganizationError::Refused);
        }
        self.local.metadata.commit_restore(&owner, &plan)
    }

    /// Optional, exact-file and exact-revision share, no path or URL.
    pub fn create_share(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        ttl: std::time::Duration,
        confirmed: bool,
    ) -> Result<CreatedShare, ShareError> {
        let result = self.create_share_inner(bearer, file, revision, ttl, confirmed);
        if result.is_err() {
            self.share_audit.refused();
        }
        result
    }
    fn create_share_inner(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        ttl: std::time::Duration,
        confirmed: bool,
    ) -> Result<CreatedShare, ShareError> {
        if !confirmed {
            return Err(ShareError::Refused);
        }
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(|_| ShareError::Refused)?;
        let current = self
            .local
            .metadata
            .observe_file(&owner, file)
            .map_err(|_| ShareError::Refused)?;
        if current.revision != revision {
            return Err(ShareError::Refused);
        }
        self.local
            .metadata
            .download_info(&owner, file)
            .map_err(|_| ShareError::Refused)?;
        let created = self.shares.create(
            owner.clone(),
            file.clone(),
            revision,
            ttl,
            std::time::Instant::now(),
        )?;
        self.share_audit
            .record(owner, ShareAction::Created, created.id);
        Ok(created)
    }

    /// One exact file only; shared writes are deliberately outside V0.4.
    /// No grant can authorize enumeration, upload, rename, delete or a path.
    pub fn shared_download(
        &mut self,
        token: &[u8],
        file: &FileId,
        permission: SharePermission,
        output: &mut impl Write,
    ) -> Result<DownloadResult, ShareError> {
        let result = self.shared_download_inner(token, file, permission, output);
        if result.is_err() {
            self.share_audit.refused();
        }
        result
    }
    fn shared_download_inner(
        &mut self,
        token: &[u8],
        file: &FileId,
        permission: SharePermission,
        output: &mut impl Write,
    ) -> Result<DownloadResult, ShareError> {
        if permission != SharePermission::Read {
            return Err(ShareError::Refused);
        }
        let grant = self.shares.resolve(token, std::time::Instant::now())?;
        if &grant.file != file {
            return Err(ShareError::Refused);
        }
        let observed = self
            .local
            .metadata
            .observe_file(&grant.owner, file)
            .map_err(|_| ShareError::Refused)?;
        if observed.revision != grant.revision {
            return Err(ShareError::Refused);
        }
        let (label, id, bytes, hash) = self
            .local
            .metadata
            .download_info(&grant.owner, file)
            .map_err(|_| ShareError::Refused)?;
        let data = self
            .blobs
            .read_verified(&id, bytes, &hash)
            .map_err(|_| ShareError::Refused)?;
        if self.shares.resolve(token, std::time::Instant::now())? != grant {
            return Err(ShareError::Refused);
        }
        let current = self
            .local
            .metadata
            .observe_file(&grant.owner, file)
            .map_err(|_| ShareError::Refused)?;
        if current != observed
            || self
                .local
                .metadata
                .download_info(&grant.owner, file)
                .map_err(|_| ShareError::Refused)?
                != (label.clone(), id, bytes, hash)
        {
            return Err(ShareError::Refused);
        }
        for chunk in data.chunks(64 * 1024) {
            output
                .write_all(chunk)
                .map_err(|_| ShareError::Unavailable)?;
        }
        self.share_audit
            .record(grant.owner, ShareAction::Downloaded, grant.id);
        Ok(DownloadResult {
            label,
            size_bytes: bytes,
        })
    }

    /// Revoke one grant using a distinct non-secret ID. Never accept share
    /// bearer as owner authority; explicit confirmation required.
    pub fn revoke_share(
        &mut self,
        bearer: &[u8],
        id: GrantId,
        confirmed: bool,
    ) -> Result<(), ShareError> {
        let result = self.revoke_share_inner(bearer, id, confirmed);
        if result.is_err() {
            self.share_audit.refused();
        }
        result
    }
    fn revoke_share_inner(
        &mut self,
        bearer: &[u8],
        id: GrantId,
        confirmed: bool,
    ) -> Result<(), ShareError> {
        if !confirmed {
            return Err(ShareError::Refused);
        }
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(|_| ShareError::Refused)?;
        self.shares.revoke(&owner, id, std::time::Instant::now())?;
        self.share_audit.record(owner, ShareAction::Revoked, id);
        Ok(())
    }

    pub fn share_audit(&mut self, bearer: &[u8]) -> Result<Vec<ShareAuditEvent>, ShareError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(|_| ShareError::Refused)?;
        Ok(self.share_audit.for_owner(&owner))
    }
    pub fn logout(&mut self, bearer: &[u8]) -> Result<(), StorageError> {
        Ok(self.local.logout(bearer)?)
    }

    /// Return a separate expected digest from the committed version metadata.
    /// No bytes, destination, privilege or reservation are created by this call.
    pub fn download_proof(
        &mut self,
        bearer: &[u8],
        file: &FileId,
    ) -> Result<DownloadProof, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let observed = self
            .local
            .metadata
            .observe_file(&owner, file)
            .map_err(|_| StorageError::Refused)?;
        let (label, id, bytes, hash) = self.local.metadata.download_info(&owner, file)?;
        if observed.label != label
            || self
                .local
                .sessions
                .resolve(bearer)
                .map_err(LocalError::from)?
                != owner
            || self
                .local
                .metadata
                .observe_file(&owner, file)
                .map_err(|_| StorageError::Refused)?
                != observed
            || self.local.metadata.download_info(&owner, file)?
                != (label.clone(), id, bytes, hash.clone())
        {
            return Err(StorageError::Refused);
        }
        Ok(DownloadProof {
            file: file.clone(),
            label,
            revision: observed.revision,
            size_bytes: bytes,
            digest: hash,
        })
    }

    /// The observed revision is not authorization; never emit bytes for a
    /// changed, missing, foreign, or no longer authorized current object.
    pub fn download_at_revision(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        output: &mut impl Write,
    ) -> Result<DownloadResult, StorageError> {
        self.download_inner(bearer, file, Some(revision), output)
    }

    /// Local download to an explicitly supplied writer (not a path). A bounded
    /// verified buffer is delivered only after all checks; no streaming of
    /// unauthenticated or corrupt blob data and no output on refusal.
    pub fn download(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        output: &mut impl Write,
    ) -> Result<DownloadResult, StorageError> {
        self.download_inner(bearer, file, None, output)
    }

    fn download_inner(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        expected_revision: Option<u64>,
        output: &mut impl Write,
    ) -> Result<DownloadResult, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let observed = self
            .local
            .metadata
            .observe_file(&owner, file)
            .map_err(|_| StorageError::Refused)?;
        if expected_revision.is_some_and(|revision| revision != observed.revision) {
            return Err(StorageError::Refused);
        }
        let (label, id, bytes, hash) = self.local.metadata.download_info(&owner, file)?;
        if label != observed.label {
            return Err(StorageError::Refused);
        }
        let data = self.blobs.read_verified(&id, bytes, &hash)?;
        if self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?
            != owner
        {
            return Err(StorageError::Refused);
        }
        // Reconfirm the exact committed metadata and revision before releasing any bytes.
        if self
            .local
            .metadata
            .observe_file(&owner, file)
            .map_err(|_| StorageError::Refused)?
            != observed
            || self.local.metadata.download_info(&owner, file)? != (label.clone(), id, bytes, hash)
        {
            return Err(StorageError::Refused);
        }
        for chunk in data.chunks(64 * 1024) {
            output
                .write_all(chunk)
                .map_err(|_| StorageError::Interrupted)?;
        }
        Ok(DownloadResult {
            label,
            size_bytes: bytes,
        })
    }

    /// Authorize the exact destination before receiving transport bytes into
    /// an anonymous, temporary verification spool. This is not a reservation,
    /// publication or grant; `upload` still revalidates the live session and
    /// folder and reserves quota atomically before creating the named stage.
    #[cfg(feature = "loopback-server")]
    pub(crate) fn open_upload_spool(
        &mut self,
        bearer: &[u8],
        folder: &FolderId,
        size: u64,
    ) -> Result<std::fs::File, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        // Read-only owner and quota preflight prevents receiving into an
        // anonymous spool for already refused requests. It grants no ability
        // to publish; the final reservation repeats this atomically.
        self.local.metadata.preflight_upload(&owner, folder, size)?;
        Ok(self.blobs.anonymous_upload_spool()?)
    }

    /// Begin an isolated upload. Reserve quota before stage creation.
    pub fn begin_upload(
        &mut self,
        bearer: &[u8],
        folder: &FolderId,
        raw_label: &str,
        size: u64,
        expected_hash: &str,
    ) -> Result<UploadProgress, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let label = DisplayName::new(raw_label).map_err(|_| StorageError::Refused)?;
        let hash = Digest::new(expected_hash).map_err(|_| StorageError::Refused)?;
        let id = BlobStore::fresh_id()?;
        self.local
            .metadata
            .reserve_upload(&owner, folder, &id, size)?;
        let mut stage = self.blobs.stage(id.clone(), size)?;
        let prefix_sha256 = self.blobs.prefix_proof(&mut stage)?;
        let progress = UploadProgress {
            reference: UploadRef(id.clone()),
            received: 0,
            expected: size,
            prefix_sha256,
        };
        self.pending.insert(
            id,
            PendingTransfer {
                owner,
                folder: folder.clone(),
                label,
                expected_hash: hash,
                version_target: None,
                stage,
            },
        );
        Ok(progress)
    }

    /// Resume/append only an exact owner reservation and matching offset/hash.
    /// A valid short EOF is paused; an I/O failure poisons the stage.
    pub fn append_upload(
        &mut self,
        bearer: &[u8],
        reference: &UploadRef,
        offset: u64,
        prefix_sha256: &str,
        input: &mut impl Read,
    ) -> Result<UploadProgress, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let (folder, size) = self.local.metadata.reserved_upload(&owner, &reference.0)?;
        let pending = self
            .pending
            .get_mut(&reference.0)
            .ok_or(StorageError::Refused)?;
        if pending.owner != owner
            || pending.folder != folder
            || pending.stage.expected != size
            || pending.stage.written != offset
        {
            return Err(StorageError::Refused);
        }
        let proof = Digest::new(prefix_sha256).map_err(|_| StorageError::Refused)?;
        if self.blobs.prefix_proof(&mut pending.stage)? != proof.as_str() {
            return Err(StorageError::Integrity);
        }
        self.blobs.append_stream(&mut pending.stage, input)?;
        let next = self.blobs.prefix_proof(&mut pending.stage)?;
        Ok(UploadProgress {
            reference: reference.clone(),
            received: pending.stage.written,
            expected: size,
            prefix_sha256: next,
        })
    }

    /// Incomplete stages never publish. A successful commit consumes the
    /// process-local staging state; SQL collision leaves a charged orphan,
    /// not accessible metadata. Reconciliation after restart is future work.
    pub fn finish_upload(
        &mut self,
        bearer: &[u8],
        reference: &UploadRef,
    ) -> Result<UploadResult, StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let (folder, size) = self.local.metadata.reserved_upload(&owner, &reference.0)?;
        let pending = self
            .pending
            .get(&reference.0)
            .ok_or(StorageError::Refused)?;
        if pending.owner != owner || pending.folder != folder || pending.stage.expected != size {
            return Err(StorageError::Refused);
        }
        if pending.stage.poisoned || pending.stage.written != size {
            return Err(StorageError::Interrupted);
        }
        let pending = self
            .pending
            .remove(&reference.0)
            .ok_or(StorageError::Refused)?;
        let verified = self
            .blobs
            .verify_publish(pending.stage, &pending.expected_hash)?;
        // The verification may take time. If the session expired during
        // hash/rename, keep the charged blob orphaned and never expose metadata.
        if self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?
            != owner
        {
            return Err(StorageError::Refused);
        }

        let version = VersionId::new(BlobStore::fresh_id()?.as_str())
            .map_err(|_| StorageError::Unavailable)?;
        let file = if let Some((file, revision)) = pending.version_target {
            self.local
                .metadata
                .commit_new_version(&owner, &file, revision, &version, verified)
                .map_err(|error| match error {
                    OrganizationError::Limit => StorageError::Limit,
                    OrganizationError::Unavailable => StorageError::Unavailable,
                    _ => StorageError::Refused,
                })?;
            file
        } else {
            let file = FileId::new(BlobStore::fresh_id()?.as_str())
                .map_err(|_| StorageError::Unavailable)?;
            self.local.metadata.commit_verified_upload(
                &owner,
                &folder,
                &pending.label,
                &file,
                &version,
                verified,
            )?;
            file
        };
        Ok(UploadResult {
            file,
            size_bytes: size,
        })
    }

    /// Abandon in-process state explicitly; do not delete the file or
    /// refund capacity without a separate verified reconciliation.
    pub fn abandon_upload(
        &mut self,
        bearer: &[u8],
        reference: &UploadRef,
    ) -> Result<(), StorageError> {
        let owner = self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?;
        let (folder, size) = self.local.metadata.reserved_upload(&owner, &reference.0)?;
        let pending = self
            .pending
            .get(&reference.0)
            .ok_or(StorageError::Refused)?;
        if pending.owner != owner || pending.folder != folder || pending.stage.expected != size {
            return Err(StorageError::Refused);
        }
        self.pending.remove(&reference.0);
        Ok(())
    }

    /// One-shot adapter delegates the exact same state machine.
    pub fn upload(
        &mut self,
        bearer: &[u8],
        folder: &FolderId,
        raw_label: &str,
        size: u64,
        expected_hash: &str,
        input: &mut impl Read,
    ) -> Result<UploadResult, StorageError> {
        let started = self.begin_upload(bearer, folder, raw_label, size, expected_hash)?;
        let next =
            self.append_upload(bearer, &started.reference, 0, &started.prefix_sha256, input)?;
        self.finish_upload(bearer, &next.reference)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::blob_store::tests::{proof, RootFixture};
    pub(crate) const PASSWORD_A: &[u8] = b"fixture-storage-password-a";
    pub(crate) const PASSWORD_B: &[u8] = b"fixture-storage-password-b";
    pub(crate) fn setup(
        root: &RootFixture,
    ) -> (StorageService, AccountId, AccountId, FolderId, FolderId) {
        let a = AccountId::new("fixture-a").unwrap();
        let b = AccountId::new("fixture-b").unwrap();
        let fa = FolderId::new("fixture-folder-a").unwrap();
        let fb = FolderId::new("fixture-folder-b").unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b.clone(), PASSWORD_B).unwrap();
        let mut service = StorageService::isolated(accounts, root.dir()).unwrap();
        for (owner, folder) in [(&a, &fa), (&b, &fb)] {
            service.local.metadata.seed_account(owner).unwrap();
            service
                .local
                .metadata
                .seed_folder(
                    owner,
                    folder,
                    None,
                    &DisplayName::new("fixture-root").unwrap(),
                )
                .unwrap();
            service.local.metadata.seed_quota(owner, 64).unwrap();
        }
        (service, a, b, fa, fb)
    }

    #[test]
    fn backup_journal_persists_actual_capture_restore_and_capacity_refusal() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        use crate::backup_journal::BackupObservationJournal;
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let target = RootFixture::new();
        let insufficient = RootFixture::new();
        let journal_root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "private-snapshot.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let mut journal = BackupObservationJournal::open(journal_root.dir(), vec![]).unwrap();
        let mut monitor = BackupMonitor::default();
        assert!(matches!(
            service.capture_backup_journaled(
                archive.dir(),
                false,
                false,
                &mut monitor,
                &mut journal
            ),
            Err(crate::backup_journal::JournalError::Refused)
        ));
        assert_eq!(monitor.report().phase, BackupPhase::Idle);
        assert!(archive.store().empty_root().unwrap());
        assert!(journal_root.store().empty_root().unwrap());
        let captured = service
            .capture_backup_journaled(archive.dir(), false, true, &mut monitor, &mut journal)
            .unwrap();
        let receipt = captured.operation.unwrap();
        let report = captured.observation.unwrap().report();
        assert_eq!(report.phase, BackupPhase::Complete);
        assert!(report.observations > 0);
        assert_eq!(report.accepted_bytes, receipt.size);
        assert_eq!(report.published_objects, 1);

        let mut refused_accounts = AccountStore::new().unwrap();
        refused_accounts.provision(a.clone(), PASSWORD_A).unwrap();
        refused_accounts.provision(b.clone(), PASSWORD_B).unwrap();
        assert!(matches!(
            StorageService::restore_backup_journaled(
                refused_accounts,
                archive.dir(),
                target.dir(),
                &receipt,
                false,
                false,
                &mut monitor,
                &mut journal
            ),
            Err(crate::backup_journal::JournalError::Refused)
        ));
        assert!(target.store().empty_root().unwrap());
        assert_eq!(journal.receipts().unwrap().len(), 1);
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b, PASSWORD_B).unwrap();
        let restored = StorageService::restore_backup_journaled(
            accounts,
            archive.dir(),
            target.dir(),
            &receipt,
            false,
            true,
            &mut monitor,
            &mut journal,
        )
        .unwrap();
        let report = restored.observation.unwrap().report();
        assert_eq!(report.phase, BackupPhase::Complete);
        assert_eq!(report.accepted_bytes, 3);
        let mut restored = restored.operation.unwrap();
        let restored_token = restored.login(&a, PASSWORD_A).unwrap();
        let mut output = Vec::new();
        restored
            .download(restored_token.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");

        // Inject only the existing test-only capacity observation; the
        // actual capture preflight refuses and writes no archive bytes.
        let mut low = BackupMonitor::with_capacity_fixture(|_| Ok((64 << 20, 1)));
        let refused = service
            .capture_backup_journaled(insufficient.dir(), false, true, &mut low, &mut journal)
            .unwrap();
        assert_eq!(refused.operation, Err(BackupError::Limit));
        let report = refused.observation.unwrap().report();
        assert_eq!(report.error, Some(BackupError::Limit));
        assert_eq!(report.phase, BackupPhase::Preflight);
        assert!(!report.latest_space.unwrap().sufficient);
        assert!(!report.destination_started);
        assert!(insufficient.store().empty_root().unwrap());

        let receipts = journal.receipts().unwrap();
        assert_eq!(receipts.len(), 3);
        drop(journal);
        assert!(matches!(
            BackupObservationJournal::open(journal_root.dir(), vec![]),
            Err(crate::backup_journal::JournalError::Integrity)
        ));
        assert!(matches!(
            BackupObservationJournal::open(journal_root.dir(), vec![receipts[0].clone(); 129]),
            Err(crate::backup_journal::JournalError::Full)
        ));
        assert!(matches!(
            BackupObservationJournal::open(journal_root.dir(), vec![receipts[0].clone(); 2]),
            Err(crate::backup_journal::JournalError::Integrity)
        ));
        let reopened =
            BackupObservationJournal::open(journal_root.dir(), receipts.clone()).unwrap();
        assert_eq!(reopened.receipts().unwrap(), receipts);
        for file in std::fs::read_dir(&journal_root.0).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(text.starts_with("DFHC-OBS1"));
            assert!(!text.contains("private-snapshot.txt"));
            assert!(!text.contains("fixture-a"));
            assert!(!text.contains(std::str::from_utf8(PASSWORD_A).unwrap()));
            assert!(!text.contains(proof(b"abc").as_str()));
        }
    }

    #[test]
    fn backup_journal_refuses_alias_tamper_and_unknown_artifacts_without_effect() {
        use crate::backup::BackupMonitor;
        use crate::backup_journal::{BackupObservationJournal, JournalError};
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let journal_root = RootFixture::new();
        let (mut service, _, _, _, _) = setup(&root);
        let mut journal = BackupObservationJournal::open(journal_root.dir(), vec![]).unwrap();
        let mut monitor = BackupMonitor::default();
        assert!(matches!(
            service.capture_backup_journaled(
                journal_root.dir(),
                false,
                true,
                &mut monitor,
                &mut journal
            ),
            Err(JournalError::Refused)
        ));
        assert!(journal_root.store().empty_root().unwrap());

        // A genuine descendant capability must also refuse before either
        // the journal or archive is created. The child is only a fixture.
        let nested = journal_root.0.join("nested-target");
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&nested)
                .unwrap();
        }
        let nested_dir =
            cap_std::fs::Dir::open_ambient_dir(&nested, cap_std::ambient_authority()).unwrap();
        assert!(matches!(
            service.capture_backup_journaled(nested_dir, false, true, &mut monitor, &mut journal),
            Err(JournalError::Refused)
        ));
        assert!(std::fs::read_dir(&nested).unwrap().next().is_none());
        std::fs::remove_dir(&nested).unwrap();
        assert!(journal_root.store().empty_root().unwrap());
        let captured = service
            .capture_backup_journaled(archive.dir(), false, true, &mut monitor, &mut journal)
            .unwrap();
        assert!(captured.operation.is_ok());
        let receipt = captured.observation.unwrap();
        let path = std::fs::read_dir(&journal_root.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[0] ^= 1;
        std::fs::write(&path, &bytes).unwrap();
        let clean = RootFixture::new();
        assert!(matches!(
            service.capture_backup_journaled(clean.dir(), false, true, &mut monitor, &mut journal),
            Err(JournalError::Integrity)
        ));
        assert!(clean.store().empty_root().unwrap());
        drop(journal);
        assert!(matches!(
            BackupObservationJournal::open(journal_root.dir(), vec![receipt]),
            Err(JournalError::Integrity)
        ));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn backup_success_is_not_fabricated_rollback_when_observation_cannot_publish() {
        use crate::backup::BackupMonitor;
        use crate::backup_journal::{BackupObservationJournal, JournalError};
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let journal_root = RootFixture::new();
        let (mut service, _, _, _, _) = setup(&root);
        let mut journal = BackupObservationJournal::open(journal_root.dir(), vec![]).unwrap();
        let marker = journal_root.0.join("unexpected-fixture-marker");
        let injection_path = marker.clone();
        let mut injected = false;
        let mut monitor = BackupMonitor::with_capacity_fixture(move |_| {
            if !injected {
                std::fs::write(&injection_path, b"keep").unwrap();
                injected = true;
            }
            Ok((64 << 20, 32 << 20))
        });
        let result = service
            .capture_backup_journaled(archive.dir(), false, true, &mut monitor, &mut journal)
            .unwrap();
        let receipt = result.operation.unwrap();
        assert_eq!(result.observation, Err(JournalError::Integrity));
        assert_eq!(std::fs::read(&marker).unwrap(), b"keep");
        assert!(archive
            .store()
            .read_verified(&receipt.id, receipt.size, &receipt.hash)
            .is_ok());
        let clean = RootFixture::new();
        assert!(matches!(
            service.capture_backup_journaled(clean.dir(), false, true, &mut monitor, &mut journal),
            Err(JournalError::Integrity)
        ));
        assert!(clean.store().empty_root().unwrap());
    }

    #[test]
    fn backup_monitor_reports_real_capacity_receipt_and_restore() {
        use crate::backup::{BackupMonitor, BackupPhase};
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let target = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "snapshot.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let mut monitor = BackupMonitor::default();
        let receipt = service
            .capture_backup_monitored(archive.dir(), true, &mut monitor)
            .unwrap();
        let report = monitor.report();
        assert_eq!(report.phase, BackupPhase::Complete);
        assert!(report.destination_started);
        assert_eq!(report.error, None);
        assert!(report.observations >= 5);
        assert_eq!(report.observations, report.checks_attempted);
        assert_eq!(report.accepted_bytes, receipt.size);
        assert_eq!(report.published_objects, 1);
        let space = report.latest_space.unwrap();
        assert!(space.sufficient);
        assert!(space.total_bytes >= space.available_bytes);
        assert!(report.min_available_bytes.unwrap() <= space.available_bytes);

        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b, PASSWORD_B).unwrap();
        let mut restored = StorageService::restore_backup_monitored(
            accounts,
            archive.dir(),
            target.dir(),
            &receipt,
            true,
            &mut monitor,
        )
        .unwrap();
        let report = monitor.report();
        assert_eq!(report.phase, BackupPhase::Complete);
        assert_eq!(report.error, None);
        assert!(report.observations >= 5);
        assert_eq!(report.accepted_bytes, 3);
        assert_eq!(report.published_objects, 1);
        let bearer = restored.login(&a, PASSWORD_A).unwrap();
        let mut output = Vec::new();
        restored
            .download(bearer.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");
    }

    #[test]
    fn backup_monitor_consent_and_integrity_errors_are_not_success() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        let root = RootFixture::new();
        let dest = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        service
            .upload(
                token.bearer(),
                &fa,
                "source.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let mut monitor = BackupMonitor::with_capacity_fixture(|_| {
            panic!("must not observe space without a valid explicit operation")
        });
        assert_eq!(
            service.capture_backup_monitored(dest.dir(), false, &mut monitor),
            Err(BackupError::Refused)
        );
        assert_eq!(monitor.report().phase, BackupPhase::Validate);
        assert_eq!(monitor.report().error, Some(BackupError::Refused));
        assert_eq!(monitor.report().checks_attempted, 0);
        // Deliberately tamper with a synthetic source, then verify the
        // failed capture does not mutate it or the empty destination.
        let path = std::fs::read_dir(&root.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        std::fs::write(&path, b"tam").unwrap();
        assert_eq!(
            service.capture_backup_monitored(dest.dir(), true, &mut monitor),
            Err(BackupError::Integrity)
        );
        assert_eq!(monitor.report().phase, BackupPhase::Validate);
        assert_eq!(monitor.report().error, Some(BackupError::Integrity));
        assert_eq!(
            monitor.report().storage_error,
            Some(crate::blob_store::BlobError::Integrity)
        );
        assert_eq!(monitor.report().checks_attempted, 0);
        assert!(!monitor.report().destination_started);
        assert!(dest.store().empty_root().unwrap());
        assert_eq!(std::fs::read(path).unwrap(), b"tam");
    }

    #[test]
    fn backup_monitor_reports_actual_archive_read_fault_in_journal_without_restore() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        use crate::backup_journal::BackupObservationJournal;
        use crate::blob_store::BlobError;
        let source_root = RootFixture::new();
        let archive_root = RootFixture::new();
        let target_root = RootFixture::new();
        let journal_root = RootFixture::new();
        let (mut original, a, b, fa, _fb) = setup(&source_root);
        let token = original.login(&a, PASSWORD_A).unwrap();
        let uploaded = original
            .upload(
                token.bearer(),
                &fa,
                "fixture.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let receipt = original.capture_backup(archive_root.dir(), true).unwrap();
        // Tamper only a private synthetic archive file, preserving length.
        // The real BlobStore verifies the independent receipt and rejects it.
        let path = std::fs::read_dir(&archive_root.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut tampered = std::fs::read(&path).unwrap();
        tampered[0] ^= 0x01;
        std::fs::write(&path, &tampered).unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b.clone(), PASSWORD_B).unwrap();
        let mut monitor = BackupMonitor::default();
        let mut journal = BackupObservationJournal::open(journal_root.dir(), vec![]).unwrap();
        let outcome = StorageService::restore_backup_journaled(
            accounts,
            archive_root.dir(),
            target_root.dir(),
            &receipt,
            false,
            true,
            &mut monitor,
            &mut journal,
        )
        .unwrap();
        assert!(matches!(outcome.operation, Err(BackupError::Integrity)));
        let report = outcome.observation.unwrap().report();
        assert_eq!(report.phase, BackupPhase::Validate);
        assert_eq!(report.error, Some(BackupError::Integrity));
        assert_eq!(report.storage_error, Some(BlobError::Integrity));
        assert_eq!(report.checks_attempted, 0);
        assert!(!report.destination_started);
        assert_eq!(report.published_objects, 0);
        assert!(target_root.store().empty_root().unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), tampered);
        let receipts = journal.receipts().unwrap();
        drop(journal);
        let mut journal = BackupObservationJournal::open(journal_root.dir(), receipts).unwrap();
        assert_eq!(journal.receipts().unwrap()[0].report(), report);
        // Missing the expected internal name is a different storage fault
        // from the changed digest. Rename the synthetic archive only; the
        // original bytes and independent receipt are preserved.
        let isolated_name = archive_root.0.join("isolated-fixture-archive");
        std::fs::rename(&path, &isolated_name).unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b, PASSWORD_B).unwrap();
        let missing = StorageService::restore_backup_journaled(
            accounts,
            archive_root.dir(),
            target_root.dir(),
            &receipt,
            false,
            true,
            &mut monitor,
            &mut journal,
        )
        .unwrap();
        assert!(matches!(missing.operation, Err(BackupError::Integrity)));
        let missing_report = missing.observation.unwrap().report();
        assert_eq!(missing_report.error, Some(BackupError::Integrity));
        assert_eq!(missing_report.storage_error, Some(BlobError::Refused));
        assert_eq!(missing_report.checks_attempted, 0);
        assert!(!missing_report.destination_started);
        assert!(target_root.store().empty_root().unwrap());
        assert_eq!(std::fs::read(&isolated_name).unwrap(), tampered);
        let receipts = journal.receipts().unwrap();
        assert_eq!(receipts.len(), 2);
        drop(journal);
        let reopened = BackupObservationJournal::open(journal_root.dir(), receipts).unwrap();
        let reports = reopened.receipts().unwrap();
        assert_eq!(reports[0].report(), report);
        assert_eq!(reports[1].report(), missing_report);
        let mut output = Vec::new();
        original
            .download(token.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");
    }

    #[test]
    fn backup_monitor_refuses_unknown_and_low_capacity_before_any_destination_write() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        let root = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "source.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        for (capacity, error) in [
            (Ok((64 * 1024 * 1024, 1)), BackupError::Limit),
            (Err(BackupError::Unavailable), BackupError::Unavailable),
            (Ok((1, 2)), BackupError::Unavailable),
        ] {
            let dest = RootFixture::new();
            let mut monitor = BackupMonitor::with_capacity_fixture(move |_| capacity);
            assert_eq!(
                service.capture_backup_monitored(dest.dir(), true, &mut monitor),
                Err(error)
            );
            let report = monitor.report();
            assert_eq!(report.phase, BackupPhase::Preflight);
            assert_eq!(report.error, Some(error));
            assert_eq!(report.checks_attempted, 1);
            assert_eq!(report.observations, u64::from(error == BackupError::Limit));
            assert_eq!(report.latest_space.is_some(), error == BackupError::Limit);
            assert!(!report.destination_started);
            assert_eq!(report.accepted_bytes, 0);
            assert_eq!(report.published_objects, 0);
            assert!(dest.store().empty_root().unwrap());
        }
        let mut output = Vec::new();
        service
            .download(token.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");
    }

    #[test]
    fn backup_monitor_detects_capacity_loss_during_write_and_refuses_publication_or_retry() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        let root = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "source.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();

        // Simulate an actual capacity loss on the second bounded read,
        // then unknown space immediately before publication.
        for fail_phase in [BackupPhase::Streaming, BackupPhase::BeforePublish] {
            let dest = RootFixture::new();
            let mut reads = 0;
            let mut monitor = BackupMonitor::with_capacity_fixture(move |phase| {
                if phase == BackupPhase::Streaming {
                    reads += 1;
                }
                if phase == fail_phase && phase == BackupPhase::Streaming && reads == 2 {
                    Ok((64 * 1024 * 1024, 1))
                } else if phase == fail_phase && phase == BackupPhase::BeforePublish {
                    Err(BackupError::Unavailable)
                } else {
                    Ok((64 * 1024 * 1024, 64 * 1024 * 1024))
                }
            });
            let expected = if fail_phase == BackupPhase::Streaming {
                BackupError::Limit
            } else {
                BackupError::Unavailable
            };
            assert_eq!(
                service.capture_backup_monitored(dest.dir(), true, &mut monitor),
                Err(expected)
            );
            let report = monitor.report();
            assert_eq!(report.phase, fail_phase);
            assert_eq!(report.error, Some(expected));
            assert!(report.destination_started);
            assert!(report.accepted_bytes > 0);
            assert_eq!(report.published_objects, 0);
            if expected == BackupError::Unavailable {
                assert_eq!(report.latest_space, None);
                assert!(report.min_available_bytes.is_some()); // historical only
            } else {
                assert!(!report.latest_space.unwrap().sufficient);
            }
            let items: Vec<_> = std::fs::read_dir(&dest.0)
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].path().extension().unwrap(), "part");
            assert!(items[0].metadata().unwrap().len() >= report.accepted_bytes);
            assert_eq!(
                service.capture_backup_monitored(dest.dir(), true, &mut monitor),
                Err(BackupError::Refused)
            );
            assert_eq!(monitor.report().phase, BackupPhase::Validate);
            assert_eq!(monitor.report().checks_attempted, 0);
            assert!(!monitor.report().destination_started);
            assert_eq!(monitor.report().published_objects, 0);
        }
        let mut output = Vec::new();
        service
            .download(token.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");
    }

    /// Linux kernel enforces the file size limit in an isolated child.
    /// No filesystem permission changes, volume saturation or mock capacity.
    #[test]
    fn backup_monitor_reports_actual_kernel_write_failure() {
        let output = std::process::Command::new("/bin/sh")
            .args([
                "-c",
                // Ignore SIGXFSZ so the kernel's EFBIG is returned to the
                // write syscall. The inherited 512-byte POSIX block limit
                // applies only to the fixture child, never the test runner.
                "trap '' XFSZ && ulimit -f 1 && exec \"$@\"",
                "diskforge-backup-write-error-fixture",
            ])
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage_service::tests::backup_write_failure_child",
                "--ignored",
                "--nocapture",
            ])
            .env("DISKFORGE_BACKUP_WRITE_LIMIT_FIXTURE", "child")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "file-size-limited fixture failed: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        // A mistaken selector executing zero tests is not a pass.
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }

    #[test]
    #[ignore = "invoked only by the isolated file-size-limited parent"]
    fn backup_write_failure_child() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        use crate::backup_journal::BackupObservationJournal;
        use crate::blob_store::BlobError;
        use std::io::Write;
        if std::env::var("DISKFORGE_BACKUP_WRITE_LIMIT_FIXTURE").as_deref() != Ok("child") {
            panic!("file-size-limited parent required");
        }
        // Verify the real kernel error on a separate synthetic file first;
        // an unsupported shell/limit must fail, not produce a false pass.
        let probe = RootFixture::new();
        let mut file = std::fs::File::create(probe.0.join("limit-probe")).unwrap();
        let error = file.write_all(&[0; 8192]).unwrap_err();
        assert_eq!(
            error.raw_os_error(),
            Some(rustix::io::Errno::FBIG.raw_os_error())
        );
        let limit = file.metadata().unwrap().len();
        assert!(limit > 0 && limit <= 1024);
        drop(file);

        let source = RootFixture::new();
        let destination = RootFixture::new();
        let journal_root = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&source);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "source.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let mut monitor = BackupMonitor::default();
        let mut journal = BackupObservationJournal::open(journal_root.dir(), vec![]).unwrap();
        let result = service
            .capture_backup_journaled(destination.dir(), false, true, &mut monitor, &mut journal)
            .unwrap();
        assert_eq!(result.operation, Err(BackupError::Unavailable));
        let report = result.observation.unwrap().report();
        assert_eq!(report.phase, BackupPhase::Streaming);
        assert_eq!(report.error, Some(BackupError::Unavailable));
        assert_eq!(report.storage_error, Some(BlobError::Interrupted));
        assert!(report.destination_started);
        assert!(report.latest_space.unwrap().sufficient);
        assert_eq!(report.published_objects, 0);
        let items: Vec<_> = std::fs::read_dir(&destination.0)
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path().extension().unwrap(), "part");
        assert_eq!(items[0].metadata().unwrap().len(), limit);
        assert!(report.accepted_bytes <= limit);
        let receipts = journal.receipts().unwrap();
        drop(journal);
        let journal = BackupObservationJournal::open(journal_root.dir(), receipts).unwrap();
        assert_eq!(journal.receipts().unwrap()[0].report(), report);
        assert_eq!(
            service.capture_backup_monitored(destination.dir(), true, &mut monitor),
            Err(BackupError::Refused)
        );
        assert_eq!(items[0].metadata().unwrap().len(), limit);
        let mut output = Vec::new();
        service
            .download(token.bearer(), &uploaded.file, &mut output)
            .unwrap();
        assert_eq!(output, b"abc");
    }

    #[test]
    fn restore_monitor_preserves_archive_and_verified_partial_outputs_when_capacity_falls() {
        use crate::backup::{BackupError, BackupMonitor, BackupPhase};
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let target = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        for (label, bytes) in [("first.txt", b"abc"), ("second.txt", b"def")] {
            service
                .upload(
                    token.bearer(),
                    &fa,
                    label,
                    3,
                    proof(bytes).as_str(),
                    &mut &bytes[..],
                )
                .unwrap();
        }
        let receipt = service.capture_backup(archive.dir(), true).unwrap();
        let before = archive
            .store()
            .read_verified(&receipt.id, receipt.size, &receipt.hash)
            .unwrap();
        let fresh = || {
            let mut accounts = AccountStore::new().unwrap();
            accounts.provision(a.clone(), PASSWORD_A).unwrap();
            accounts.provision(b.clone(), PASSWORD_B).unwrap();
            accounts
        };
        let mut stages = 0;
        let mut monitor = BackupMonitor::with_capacity_fixture(move |phase| {
            if phase == BackupPhase::BeforeStage {
                stages += 1;
                if stages == 2 {
                    return Ok((64 * 1024 * 1024, 0));
                }
            }
            Ok((64 * 1024 * 1024, 64 * 1024 * 1024))
        });
        assert!(matches!(
            StorageService::restore_backup_monitored(
                fresh(),
                archive.dir(),
                target.dir(),
                &receipt,
                true,
                &mut monitor
            ),
            Err(BackupError::Limit)
        ));
        let report = monitor.report();
        assert_eq!(report.phase, BackupPhase::BeforeStage);
        assert_eq!(report.error, Some(BackupError::Limit));
        assert!(report.destination_started);
        assert_eq!(report.accepted_bytes, 3);
        assert_eq!(report.published_objects, 1);
        assert!(!report.latest_space.unwrap().sufficient);

        let items: Vec<_> = std::fs::read_dir(&target.0)
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path().extension().unwrap(), "blob");
        let retained = std::fs::read(items[0].path()).unwrap();
        assert!(retained == b"abc" || retained == b"def");
        assert_eq!(
            archive
                .store()
                .read_verified(&receipt.id, receipt.size, &receipt.hash)
                .unwrap(),
            before
        );
        assert!(matches!(
            StorageService::restore_backup(fresh(), archive.dir(), target.dir(), &receipt, true,),
            Err(BackupError::Refused)
        ));
        assert_eq!(std::fs::read(items[0].path()).unwrap(), retained);
    }

    #[test]
    fn valid_upload_commits_metadata_bad_hash_and_traversal_do_not() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let data = b"fixture";
        let expected = proof(data);
        assert_eq!(
            service.upload(
                ta.bearer(),
                &fa,
                "../escape.txt",
                data.len() as u64,
                expected.as_str(),
                &mut &data[..]
            ),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.upload(
                ta.bearer(),
                &fb,
                "foreign.txt",
                data.len() as u64,
                expected.as_str(),
                &mut &data[..]
            ),
            Err(StorageError::Refused)
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 0);
        assert_eq!(
            service.upload(
                ta.bearer(),
                &fa,
                "bad.txt",
                data.len() as u64,
                proof(b"wrong").as_str(),
                &mut &data[..]
            ),
            Err(StorageError::Integrity)
        );
        assert_eq!(service.files(ta.bearer(), &fa), Ok(FolderView::Empty));
        let result = service
            .upload(
                ta.bearer(),
                &fa,
                "safe.txt",
                data.len() as u64,
                expected.as_str(),
                &mut &data[..],
            )
            .unwrap();
        assert!(
            matches!(service.files(ta.bearer(),&fa),Ok(FolderView::Ready(rows)) if rows.len()==1 && rows[0].id==result.file)
        );
        assert_eq!(service.files(tb.bearer(), &fb), Ok(FolderView::Empty));
        assert_eq!(service.files(tb.bearer(), &fa), Err(StorageError::Refused));
        let blobs: Vec<_> = std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "blob"))
            .collect();
        assert_eq!(blobs.len(), 1);
        assert_eq!(std::fs::read(blobs[0].path()).unwrap(), data);
        assert_eq!(
            service.upload(
                ta.bearer(),
                &fa,
                "SAFE.txt",
                data.len() as u64,
                expected.as_str(),
                &mut &data[..]
            ),
            Err(StorageError::Refused)
        );
        assert!(
            matches!(service.files(ta.bearer(),&fa),Ok(FolderView::Ready(rows)) if rows.len()==1 && rows[0].id==result.file)
        );
    }
    #[test]
    fn download_owner_safe_label_and_foreign_or_revoked_tokens_never_write() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let data = b"fixture-download";
        let result = service
            .upload(
                ta.bearer(),
                &fa,
                "safe.txt",
                data.len() as u64,
                proof(data).as_str(),
                &mut &data[..],
            )
            .unwrap();
        let mut out = Vec::new();
        let downloaded = service
            .download(ta.bearer(), &result.file, &mut out)
            .unwrap();
        assert_eq!(downloaded.label.as_str(), "safe.txt");
        assert_eq!(downloaded.size_bytes, data.len() as u64);
        assert_eq!(out, data);
        let mut rejected = Vec::new();
        assert_eq!(
            service.download(tb.bearer(), &result.file, &mut rejected),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.download(ta.bearer(), &FileId::new("absent").unwrap(), &mut rejected),
            Err(StorageError::Refused)
        );
        service.logout(ta.bearer()).unwrap();
        assert_eq!(
            service.download(ta.bearer(), &result.file, &mut rejected),
            Err(StorageError::Refused)
        );
        assert!(rejected.is_empty());
    }
    #[test]
    fn download_proof_refuses_same_size_new_revision_and_foreign_session() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let uploaded = service
            .upload(
                ta.bearer(),
                &fa,
                "safe.txt",
                3,
                proof(b"old").as_str(),
                &mut &b"old"[..],
            )
            .unwrap();
        let file = &uploaded.file;
        let old = service.download_proof(ta.bearer(), file).unwrap();
        assert_eq!(old.digest, proof(b"old"));
        assert_eq!(old.label.as_str(), "safe.txt");
        assert_eq!(old.size_bytes, 3);
        assert_eq!(
            service.download_proof(tb.bearer(), file),
            Err(StorageError::Refused)
        );
        let mut out = Vec::new();
        assert_eq!(
            service.download_at_revision(tb.bearer(), file, old.revision, &mut out),
            Err(StorageError::Refused)
        );
        assert!(out.is_empty());
        let next = service
            .begin_version_upload(ta.bearer(), file, old.revision, 3, proof(b"new").as_str())
            .unwrap();
        service
            .append_upload(
                ta.bearer(),
                &next.reference,
                0,
                &next.prefix_sha256,
                &mut &b"new"[..],
            )
            .unwrap();
        service.finish_upload(ta.bearer(), &next.reference).unwrap();
        assert_eq!(
            service.download_at_revision(ta.bearer(), file, old.revision, &mut out),
            Err(StorageError::Refused)
        );
        assert!(out.is_empty());
        let fresh = service.download_proof(ta.bearer(), file).unwrap();
        assert_ne!(fresh.revision, old.revision);
        assert_eq!(fresh.size_bytes, old.size_bytes);
        assert_eq!(fresh.digest, proof(b"new"));
        service
            .download_at_revision(ta.bearer(), file, fresh.revision, &mut out)
            .unwrap();
        assert_eq!(out, b"new");
        service.logout(ta.bearer()).unwrap();
        assert_eq!(
            service.download_proof(ta.bearer(), file),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.download_at_revision(ta.bearer(), file, fresh.revision, &mut Vec::new()),
            Err(StorageError::Refused)
        );
    }

    #[test]
    fn tampered_blob_or_hardlink_refused_before_any_output() {
        let root = RootFixture::new();
        let (mut service, a, _, fa, _) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let result = service
            .upload(
                ta.bearer(),
                &fa,
                "safe.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let path = std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|x| x == "blob"))
            .unwrap()
            .path();
        std::fs::hard_link(&path, root.0.join("alias")).unwrap();
        let mut out = Vec::new();
        assert_eq!(
            service.download(ta.bearer(), &result.file, &mut out),
            Err(StorageError::Refused)
        );
        std::fs::remove_file(root.0.join("alias")).unwrap();
        std::fs::write(&path, b"abd").unwrap();
        assert_eq!(
            service.download(ta.bearer(), &result.file, &mut out),
            Err(StorageError::Integrity)
        );
        assert!(out.is_empty());
    }
    #[test]
    fn paused_upload_resumes_only_with_same_owner_offset_and_prefix_proof() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let start = service
            .begin_upload(
                ta.bearer(),
                &fa,
                "resumed.txt",
                6,
                proof(b"abcdef").as_str(),
            )
            .unwrap();
        let partial = service
            .append_upload(
                ta.bearer(),
                &start.reference,
                0,
                &start.prefix_sha256,
                &mut &b"abc"[..],
            )
            .unwrap();
        assert_eq!(partial.received, 3);
        assert_eq!(partial.prefix_sha256, proof(b"abc").as_str());
        assert_eq!(
            service.finish_upload(ta.bearer(), &start.reference),
            Err(StorageError::Interrupted)
        );
        assert_eq!(service.files(ta.bearer(), &fa), Ok(FolderView::Empty));
        assert!(std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .all(|e| e.path().extension().is_some_and(|x| x == "part")));
        assert_eq!(
            service.append_upload(
                tb.bearer(),
                &start.reference,
                3,
                &partial.prefix_sha256,
                &mut &b"def"[..]
            ),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.append_upload(
                ta.bearer(),
                &start.reference,
                2,
                &partial.prefix_sha256,
                &mut &b"def"[..]
            ),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.append_upload(
                ta.bearer(),
                &start.reference,
                3,
                proof(b"wrong").as_str(),
                &mut &b"def"[..]
            ),
            Err(StorageError::Integrity)
        );
        service.logout(ta.bearer()).unwrap();
        assert_eq!(
            service.append_upload(
                ta.bearer(),
                &start.reference,
                3,
                &partial.prefix_sha256,
                &mut &b"def"[..]
            ),
            Err(StorageError::Refused)
        );
        let new_token = service.login(&a, PASSWORD_A).unwrap();
        let complete = service
            .append_upload(
                new_token.bearer(),
                &start.reference,
                3,
                &partial.prefix_sha256,
                &mut &b"def"[..],
            )
            .unwrap();
        assert_eq!(complete.received, 6);
        let uploaded = service
            .finish_upload(new_token.bearer(), &start.reference)
            .unwrap();
        let mut out = Vec::new();
        service
            .download(new_token.bearer(), &uploaded.file, &mut out)
            .unwrap();
        assert_eq!(out, b"abcdef");
        assert_eq!(service.files(tb.bearer(), &fb), Ok(FolderView::Empty));
    }

    #[test]
    fn tampered_prefix_and_abandon_or_io_failure_stay_unpublished() {
        let root = RootFixture::new();
        let (mut service, a, _, fa, _) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let start = service
            .begin_upload(
                token.bearer(),
                &fa,
                "partial.txt",
                6,
                proof(b"abcdef").as_str(),
            )
            .unwrap();
        let partial = service
            .append_upload(
                token.bearer(),
                &start.reference,
                0,
                &start.prefix_sha256,
                &mut &b"abc"[..],
            )
            .unwrap();
        let path = root
            .0
            .join(format!("blob-{}.part", start.reference.as_str()));
        std::fs::write(&path, b"abd").unwrap();
        assert_eq!(
            service.append_upload(
                token.bearer(),
                &start.reference,
                3,
                &partial.prefix_sha256,
                &mut &b"def"[..]
            ),
            Err(StorageError::Integrity)
        );
        assert_eq!(
            service.finish_upload(token.bearer(), &start.reference),
            Err(StorageError::Interrupted)
        );
        service
            .abandon_upload(token.bearer(), &start.reference)
            .unwrap();
        assert_eq!(
            service.finish_upload(token.bearer(), &start.reference),
            Err(StorageError::Refused)
        );
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("fixture interrupted"))
            }
        }
        let start = service
            .begin_upload(token.bearer(), &fa, "broken.txt", 3, proof(b"abc").as_str())
            .unwrap();
        assert_eq!(
            service.append_upload(
                token.bearer(),
                &start.reference,
                0,
                &start.prefix_sha256,
                &mut Broken
            ),
            Err(StorageError::Interrupted)
        );
        assert_eq!(
            service.finish_upload(token.bearer(), &start.reference),
            Err(StorageError::Interrupted)
        );
        assert_eq!(service.files(token.bearer(), &fa), Ok(FolderView::Empty));
        assert!(std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .all(|e| e.path().extension().is_some_and(|x| x == "part")));
    }
    #[test]
    fn v02_gate_traversal_and_symlink_outside_synthetic_root_never_accessed() {
        let root = RootFixture::new();
        let outside = RootFixture::new();
        let marker = outside.0.join("sentinel.txt");
        std::fs::write(&marker, b"synthetic-outside").unwrap();
        let (mut service, a, _, fa, _) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let hash = proof(b"fixture");
        let relative = format!(
            "../{}/sentinel.txt",
            outside.0.file_name().unwrap().to_string_lossy()
        );
        let absolute = marker.to_string_lossy().to_string();
        for bad in [
            relative.as_str(),
            absolute.as_str(),
            "../",
            "a/b",
            r"a\b",
            "C:private",
            "%2e%2e",
            "NUL",
            "\u{202e}evil",
        ] {
            assert_eq!(
                service.begin_upload(token.bearer(), &fa, bad, 7, hash.as_str()),
                Err(StorageError::Refused)
            );
        }
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 0);
        assert_eq!(std::fs::read(&marker).unwrap(), b"synthetic-outside");
        assert_eq!(service.files(token.bearer(), &fa), Ok(FolderView::Empty));
        // All 64 quota bytes remain available after rejected names. No
        // user-supplied path entered staging.
        let data = vec![b'x'; 64];
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "safe.txt",
                64,
                proof(&data).as_str(),
                &mut &data[..],
            )
            .unwrap();
        let blob = std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|x| x == "blob"))
            .unwrap()
            .path();
        std::fs::rename(&blob, root.0.join("saved-fixture")).unwrap();
        std::os::unix::fs::symlink(&marker, &blob).unwrap();
        let mut out = Vec::new();
        assert_eq!(
            service.download(token.bearer(), &uploaded.file, &mut out),
            Err(StorageError::Refused)
        );
        assert!(out.is_empty());
        assert_eq!(std::fs::read(&marker).unwrap(), b"synthetic-outside");
        assert_eq!(std::fs::read(root.0.join("saved-fixture")).unwrap(), data);
    }
    #[test]
    fn organization_rename_move_preserve_blob_and_owner() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let child = service
            .create_folder(ta.bearer(), Some(&fa), "child")
            .unwrap();
        let nested = service
            .create_folder(ta.bearer(), Some(&child.id), "nested")
            .unwrap();
        assert_eq!(
            service.create_folder(ta.bearer(), Some(&fa), "CHILD"),
            Err(OrganizationError::Collision)
        );
        assert_eq!(
            service.create_folder(ta.bearer(), Some(&fb), "foreign"),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.create_folder(ta.bearer(), Some(&fa), "../escape"),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.organize_folder(
                ta.bearer(),
                &child.id,
                child.revision,
                Some(&nested.id),
                "cycle"
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.organize_folder(tb.bearer(), &child.id, child.revision, Some(&fb), "stolen"),
            Err(OrganizationError::Refused)
        );
        let changed = service
            .organize_folder(ta.bearer(), &nested.id, nested.revision, Some(&fa), "moved")
            .unwrap();
        assert_eq!(changed.revision, nested.revision + 1);
        assert_eq!(
            service.organize_folder(ta.bearer(), &nested.id, nested.revision, Some(&fa), "stale"),
            Err(OrganizationError::Stale)
        );
        let bytes = b"fixture";
        let file = service
            .upload(
                ta.bearer(),
                &fa,
                "file.txt",
                bytes.len() as u64,
                proof(bytes).as_str(),
                &mut &bytes[..],
            )
            .unwrap();
        let observed = service.observe_file(ta.bearer(), &file.file).unwrap();
        assert_eq!(
            service.organize_file(
                ta.bearer(),
                &file.file,
                observed.revision,
                &fb,
                "foreign.txt"
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.organize_file(ta.bearer(), &file.file, observed.revision, &fa, "child"),
            Err(OrganizationError::Collision)
        );
        assert_eq!(
            service.create_folder(ta.bearer(), Some(&fa), "FILE.txt"),
            Err(OrganizationError::Collision)
        );
        let moved = service
            .organize_file(
                ta.bearer(),
                &file.file,
                observed.revision,
                &child.id,
                "renamed.txt",
            )
            .unwrap();
        assert_eq!(moved.folder, child.id);
        assert_eq!(service.files(ta.bearer(), &fa), Ok(FolderView::Empty));
        let mut out = Vec::new();
        assert_eq!(
            service
                .download(ta.bearer(), &file.file, &mut out)
                .unwrap()
                .label
                .as_str(),
            "renamed.txt"
        );
        assert_eq!(out, bytes);
        assert_eq!(
            service.observe_file(tb.bearer(), &file.file),
            Err(OrganizationError::Refused)
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 1);
    }
    #[test]
    fn catalog_pages_literal_search_and_revision_stay_owner_scoped() {
        use crate::metadata::{CatalogRef, CatalogRequest};
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        service
            .create_folder(ta.bearer(), Some(&fa), "Alpha")
            .unwrap();
        service
            .create_folder(ta.bearer(), Some(&fa), "Beta")
            .unwrap();
        service
            .create_folder(tb.bearer(), Some(&fb), "Alpha-foreign")
            .unwrap();
        let file = service
            .upload(
                ta.bearer(),
                &fa,
                "alpha-file.txt",
                1,
                proof(b"x").as_str(),
                &mut &b"x"[..],
            )
            .unwrap();
        let mut req = CatalogRequest {
            parent: Some(fa.clone()),
            query: String::new(),
            offset: 0,
            limit: 2,
            expected_revision: None,
        };
        let first = service.browse_catalog(ta.bearer(), &req).unwrap();
        assert_eq!(first.total, 3);
        assert_eq!(first.items[0].label.as_str(), "Alpha");
        assert_eq!(first.items[1].reference, CatalogRef::File(file.file));
        req.offset = 2;
        req.expected_revision = Some(first.revision);
        let second = service.browse_catalog(ta.bearer(), &req).unwrap();
        assert_eq!(second.items[0].label.as_str(), "Beta");
        service
            .create_folder(ta.bearer(), Some(&fa), "Gamma")
            .unwrap();
        assert_eq!(
            service.browse_catalog(ta.bearer(), &req),
            Err(OrganizationError::Stale)
        );
        req.offset = 0;
        req.expected_revision = None;
        req.query = "ALPHA".into();
        assert_eq!(service.browse_catalog(ta.bearer(), &req).unwrap().total, 2);
        assert_eq!(
            service.browse_catalog(tb.bearer(), &req),
            Err(OrganizationError::Refused)
        );
        req.query = "%".into();
        assert_eq!(
            service.browse_catalog(ta.bearer(), &req),
            Err(OrganizationError::Refused)
        );
        req.query = "missing".into();
        assert!(service
            .browse_catalog(ta.bearer(), &req)
            .unwrap()
            .items
            .is_empty());
    }
    #[test]
    fn version_upload_and_confirmed_trash_preserve_all_blobs_and_quota() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let initial = service
            .upload(
                ta.bearer(),
                &fa,
                "history.txt",
                3,
                proof(b"old").as_str(),
                &mut &b"old"[..],
            )
            .unwrap();
        let observed = service.observe_file(ta.bearer(), &initial.file).unwrap();
        assert_eq!(
            service.begin_version_upload(
                tb.bearer(),
                &initial.file,
                observed.revision,
                3,
                proof(b"new").as_str()
            ),
            Err(StorageError::Refused)
        );
        let next = service
            .begin_version_upload(
                ta.bearer(),
                &initial.file,
                observed.revision,
                3,
                proof(b"new").as_str(),
            )
            .unwrap();
        service
            .append_upload(
                ta.bearer(),
                &next.reference,
                0,
                &next.prefix_sha256,
                &mut &b"new"[..],
            )
            .unwrap();
        assert_eq!(
            service
                .finish_upload(ta.bearer(), &next.reference)
                .unwrap()
                .file,
            initial.file
        );
        let versions = service.list_versions(ta.bearer(), &initial.file).unwrap();
        assert_eq!(versions.len(), 2);
        assert!(!versions[0].current);
        assert!(versions[1].current);
        let mut out = Vec::new();
        service
            .download(ta.bearer(), &initial.file, &mut out)
            .unwrap();
        assert_eq!(out, b"new");
        let obs = service.observe_file(ta.bearer(), &initial.file).unwrap();
        assert_eq!(
            service.trash_file(tb.bearer(), &initial.file, obs.revision, true),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.trash_file(ta.bearer(), &initial.file, obs.revision, false),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.trash_file(ta.bearer(), &initial.file, observed.revision, true),
            Err(OrganizationError::Stale)
        );
        let trash = service
            .trash_file(ta.bearer(), &initial.file, obs.revision, true)
            .unwrap();
        assert_eq!(trash.file.id, initial.file);
        assert_eq!(service.files(ta.bearer(), &fa), Ok(FolderView::Empty));
        assert_eq!(service.list_trash(ta.bearer()).unwrap().len(), 1);
        assert!(service.list_trash(tb.bearer()).unwrap().is_empty());
        assert_eq!(
            service.list_versions(ta.bearer(), &initial.file).unwrap(),
            versions
        );
        assert_eq!(
            service.list_versions(tb.bearer(), &initial.file),
            Err(OrganizationError::Refused)
        );
        let mut rejected = Vec::new();
        assert_eq!(
            service.download(ta.bearer(), &initial.file, &mut rejected),
            Err(StorageError::Refused)
        );
        assert!(rejected.is_empty());
        let mut blobs: Vec<_> = std::fs::read_dir(&root.0)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| std::fs::read(e.path()).unwrap())
            .collect();
        blobs.sort();
        assert_eq!(blobs, vec![b"new".to_vec(), b"old".to_vec()]);
        assert_eq!(
            service.begin_upload(ta.bearer(), &fa, "quota.txt", 59, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
        let occupied = service
            .upload(
                ta.bearer(),
                &fa,
                "history.txt",
                1,
                proof(b"x").as_str(),
                &mut &b"x"[..],
            )
            .unwrap();
        let version = &versions[0].id;
        let rev = trash.file.revision;
        assert_eq!(
            service.restore_trash(
                ta.bearer(),
                &initial.file,
                rev,
                version,
                &fa,
                "history.txt",
                true
            ),
            Err(OrganizationError::Collision)
        );
        assert_eq!(
            service.restore_trash(
                tb.bearer(),
                &initial.file,
                rev,
                version,
                &fa,
                "restore.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.restore_trash(
                ta.bearer(),
                &initial.file,
                rev,
                version,
                &fa,
                "restore.txt",
                false
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.restore_trash(
                ta.bearer(),
                &initial.file,
                rev - 1,
                version,
                &fa,
                "restore.txt",
                true
            ),
            Err(OrganizationError::Stale)
        );
        let other_version = service.list_versions(ta.bearer(), &occupied.file).unwrap()[0]
            .id
            .clone();
        assert_eq!(
            service.restore_trash(
                ta.bearer(),
                &initial.file,
                rev,
                &other_version,
                &fa,
                "restore.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        let child = service
            .create_folder(ta.bearer(), Some(&fa), "Recovered")
            .unwrap();
        let restored = service
            .restore_trash(
                ta.bearer(),
                &initial.file,
                rev,
                version,
                &child.id,
                "restore.txt",
                true,
            )
            .unwrap();
        assert_eq!(restored.folder, child.id);
        let mut output = Vec::new();
        service
            .download(ta.bearer(), &initial.file, &mut output)
            .unwrap();
        assert_eq!(output, b"old");
        let mut incumbent = Vec::new();
        service
            .download(ta.bearer(), &occupied.file, &mut incumbent)
            .unwrap();
        assert_eq!(incumbent, b"x");
        let after = service.list_versions(ta.bearer(), &initial.file).unwrap();
        assert!(after[0].current);
        assert!(!after[1].current);
        assert!(service.list_trash(ta.bearer()).unwrap().is_empty());
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 3);
        assert_eq!(
            service.begin_upload(ta.bearer(), &fa, "quota2.txt", 58, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
    }
    #[test]
    fn v03_gate_corrupted_trash_version_fails_closed_and_recovery_keeps_bytes() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        let foreign = service.login(&b, PASSWORD_B).unwrap();
        let uploaded = service
            .upload(
                token.bearer(),
                &fa,
                "recover.txt",
                6,
                proof(b"sample").as_str(),
                &mut &b"sample"[..],
            )
            .unwrap();
        let before = service
            .observe_file(token.bearer(), &uploaded.file)
            .unwrap();
        let version = service
            .list_versions(token.bearer(), &uploaded.file)
            .unwrap()[0]
            .id
            .clone();
        let trashed = service
            .trash_file(token.bearer(), &uploaded.file, before.revision, true)
            .unwrap();
        let rev = trashed.file.revision;
        let path = std::fs::read_dir(&root.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(std::fs::read(&path).unwrap(), b"sample");
        assert_eq!(
            service.restore_trash(
                token.bearer(),
                &uploaded.file,
                rev,
                &version,
                &fb,
                "recover.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.restore_trash(
                foreign.bearer(),
                &uploaded.file,
                rev,
                &version,
                &fa,
                "recover.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        std::fs::write(&path, b"broken").unwrap();
        assert_eq!(
            service.restore_trash(
                token.bearer(),
                &uploaded.file,
                rev,
                &version,
                &fa,
                "recover.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.list_trash(token.bearer()).unwrap(),
            vec![trashed.clone()]
        );
        let mut denied = Vec::new();
        assert_eq!(
            service.download(token.bearer(), &uploaded.file, &mut denied),
            Err(StorageError::Refused)
        );
        assert!(denied.is_empty());
        // Restore only the synthetic fixture's original bytes, not a user file.
        std::fs::write(&path, b"sample").unwrap();
        service
            .restore_trash(
                token.bearer(),
                &uploaded.file,
                rev,
                &version,
                &fa,
                "recover.txt",
                true,
            )
            .unwrap();
        let mut payload = Vec::new();
        service
            .download(token.bearer(), &uploaded.file, &mut payload)
            .unwrap();
        assert_eq!(payload, b"sample");
        assert_eq!(std::fs::read(&path).unwrap(), payload);
        assert!(service.list_trash(token.bearer()).unwrap().is_empty());
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 1);
    }
    #[test]
    fn share_creation_owner_confirmed_current_revision_only() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let file = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &file).unwrap().revision;
        let ttl = std::time::Duration::from_secs(60);
        assert!(matches!(
            service.create_share(tb.bearer(), &file, rev, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(ta.bearer(), &file, rev + 1, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(ta.bearer(), &file, rev, ttl, false),
            Err(ShareError::Refused)
        ));
        let grant = service
            .create_share(ta.bearer(), &file, rev, ttl, true)
            .unwrap();
        let observed = service
            .shares
            .resolve(grant.token.bearer(), std::time::Instant::now())
            .unwrap();
        assert_eq!(observed.file, file);
        assert_eq!(observed.revision, rev);
        assert_eq!(observed.owner, a);
    }
    #[test]
    fn shared_download_only_exact_current_file_read_permission() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let f = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                3,
                proof(b"yes").as_str(),
                &mut &b"yes"[..],
            )
            .unwrap()
            .file;
        let g = service
            .upload(
                tb.bearer(),
                &fb,
                "other.txt",
                2,
                proof(b"no").as_str(),
                &mut &b"no"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &f).unwrap().revision;
        let grant = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let mut out = Vec::new();
        let token = grant.token.bearer();
        assert_eq!(
            service.shared_download(token, &f, SharePermission::Write, &mut out),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.shared_download(token, &g, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.shared_download(&[0; 32], &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
        assert_eq!(
            service
                .shared_download(token, &f, SharePermission::Read, &mut out)
                .unwrap()
                .size_bytes,
            3
        );
        assert_eq!(out, b"yes");
        service.trash_file(ta.bearer(), &f, rev, true).unwrap();
        out.clear();
        assert_eq!(
            service.shared_download(token, &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
    }
    #[test]
    fn three_state_fixture_1_explicit_authority_exact_read_only() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let owner = service.login(&a, PASSWORD_A).unwrap();
        let foreign = service.login(&b, PASSWORD_B).unwrap();
        let file = service
            .upload(
                owner.bearer(),
                &fa,
                "fixture-one.txt",
                3,
                proof(b"one").as_str(),
                &mut &b"one"[..],
            )
            .unwrap()
            .file;
        let revision = service
            .observe_file(owner.bearer(), &file)
            .unwrap()
            .revision;
        let grant = service
            .create_share(
                owner.bearer(),
                &file,
                revision,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let mut output = Vec::new();
        assert_eq!(
            service.download(foreign.bearer(), &file, &mut output),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.shared_download(
                grant.token.bearer(),
                &file,
                SharePermission::Write,
                &mut output
            ),
            Err(ShareError::Refused)
        );
        assert!(output.is_empty());
        let result = service
            .shared_download(
                grant.token.bearer(),
                &file,
                SharePermission::Read,
                &mut output,
            )
            .unwrap();
        assert_eq!(result.size_bytes, 3);
        assert_eq!(output, b"one");
        assert_eq!(proof(&output), proof(b"one"));
        assert_eq!(
            service.roots(grant.token.bearer()),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.files(grant.token.bearer(), &fa),
            Err(StorageError::Refused)
        );
        assert!(service.share_audit(foreign.bearer()).unwrap().is_empty());
        assert_eq!(
            service
                .observe_file(owner.bearer(), &file)
                .unwrap()
                .revision,
            revision
        );
    }

    #[test]
    fn three_state_fixture_2_revocation_requires_fresh_authority_and_revision() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let owner = service.login(&a, PASSWORD_A).unwrap();
        let foreign = service.login(&b, PASSWORD_B).unwrap();
        let file = service
            .upload(
                owner.bearer(),
                &fa,
                "fixture-two.txt",
                3,
                proof(b"two").as_str(),
                &mut &b"two"[..],
            )
            .unwrap()
            .file;
        let revision = service
            .observe_file(owner.bearer(), &file)
            .unwrap()
            .revision;
        let ttl = std::time::Duration::from_secs(60);
        let first = service
            .create_share(owner.bearer(), &file, revision, ttl, true)
            .unwrap();
        let mut prior = Vec::new();
        service
            .shared_download(
                first.token.bearer(),
                &file,
                SharePermission::Read,
                &mut prior,
            )
            .unwrap();
        assert_eq!(prior, b"two");
        service
            .revoke_share(owner.bearer(), first.id, true)
            .unwrap();
        let mut blocked = Vec::new();
        assert_eq!(
            service.shared_download(
                first.token.bearer(),
                &file,
                SharePermission::Read,
                &mut blocked
            ),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.download(first.token.bearer(), &file, &mut blocked),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.roots(first.token.bearer()),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.files(first.token.bearer(), &fa),
            Err(StorageError::Refused)
        );
        let before = std::fs::read_dir(&root.0).unwrap().count();
        assert_eq!(
            service.upload(
                first.token.bearer(),
                &fa,
                "refused-copy.txt",
                3,
                proof(b"two").as_str(),
                &mut &b"two"[..]
            ),
            Err(StorageError::Refused)
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), before);
        assert!(blocked.is_empty());
        // A revocation does not erase a copy previously read legitimately.
        assert_eq!(prior, b"two");
        // Re-observe the actual object after an authorized rename. Neither a
        // stale revision nor a new token request without fresh confirmation
        // constitutes authority for that observed object.
        let changed = service
            .organize_file(owner.bearer(), &file, revision, &fa, "fixture-two-new.txt")
            .unwrap();
        assert!(changed.revision > revision);
        assert!(matches!(
            service.create_share(owner.bearer(), &file, revision, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(owner.bearer(), &file, changed.revision, ttl, false),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(foreign.bearer(), &file, changed.revision, ttl, true),
            Err(ShareError::Refused)
        ));
        let second = service
            .create_share(owner.bearer(), &file, changed.revision, ttl, true)
            .unwrap();
        assert_ne!(first.id, second.id);
        assert!(first.token.bearer() != second.token.bearer());
        let mut fresh = Vec::new();
        let result = service
            .shared_download(
                second.token.bearer(),
                &file,
                SharePermission::Read,
                &mut fresh,
            )
            .unwrap();
        assert_eq!(result.label.as_str(), "fixture-two-new.txt");
        assert_eq!(fresh, prior);
        assert_eq!(
            service.shared_download(
                first.token.bearer(),
                &file,
                SharePermission::Read,
                &mut blocked
            ),
            Err(ShareError::Refused)
        );
        assert!(blocked.is_empty());
        assert_eq!(
            service
                .observe_file(owner.bearer(), &file)
                .unwrap()
                .revision,
            changed.revision
        );
        use crate::share_audit::ShareAction;
        let history = service.share_audit(owner.bearer()).unwrap();
        assert_eq!(history.len(), 5);
        assert_eq!(
            history
                .iter()
                .map(|event| (event.action, event.grant))
                .collect::<Vec<_>>(),
            vec![
                (ShareAction::Created, first.id),
                (ShareAction::Downloaded, first.id),
                (ShareAction::Revoked, first.id),
                (ShareAction::Created, second.id),
                (ShareAction::Downloaded, second.id)
            ]
        );
        assert!(service.share_audit(foreign.bearer()).unwrap().is_empty());
    }

    #[test]
    fn three_state_fixture_3_strict_refusal_without_complete_proof() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let owner = service.login(&a, PASSWORD_A).unwrap();
        let foreign = service.login(&b, PASSWORD_B).unwrap();
        let file = service
            .upload(
                owner.bearer(),
                &fa,
                "fixture-three.txt",
                5,
                proof(b"three").as_str(),
                &mut &b"three"[..],
            )
            .unwrap()
            .file;
        let observed = service.observe_file(owner.bearer(), &file).unwrap();
        let ttl = std::time::Duration::from_secs(60);
        let prior_blobs = std::fs::read_dir(&root.0).unwrap().count();
        assert!(matches!(
            service.create_share(owner.bearer(), &file, observed.revision, ttl, false),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(owner.bearer(), &file, 0, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(owner.bearer(), &file, observed.revision + 1, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(
                owner.bearer(),
                &file,
                observed.revision,
                std::time::Duration::ZERO,
                true
            ),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(foreign.bearer(), &file, observed.revision, ttl, true),
            Err(ShareError::Refused)
        ));
        assert!(matches!(
            service.create_share(&[], &file, observed.revision, ttl, true),
            Err(ShareError::Refused)
        ));
        let mut denied = Vec::new();
        for token in [&[][..], &[0; 31][..], &[0; 32][..]] {
            assert_eq!(
                service.shared_download(token, &file, SharePermission::Read, &mut denied),
                Err(ShareError::Refused)
            );
            assert_eq!(
                service.download(token, &file, &mut denied),
                Err(StorageError::Refused)
            );
            assert_eq!(
                service.upload(
                    token,
                    &fa,
                    "refused-copy.txt",
                    5,
                    proof(b"three").as_str(),
                    &mut &b"three"[..]
                ),
                Err(StorageError::Refused)
            );
        }
        assert!(denied.is_empty());
        assert!(service.share_audit(owner.bearer()).unwrap().is_empty());
        assert!(service.share_audit(foreign.bearer()).unwrap().is_empty());
        assert_eq!(
            service.observe_file(owner.bearer(), &file).unwrap(),
            observed
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), prior_blobs);
        let mut own = Vec::new();
        service.download(owner.bearer(), &file, &mut own).unwrap();
        assert_eq!(own, b"three");
    }

    #[test]
    fn share_revocation_owner_only_and_immediate() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let f = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &f).unwrap().revision;
        let grant = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let fresh = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        assert_eq!(
            service.revoke_share(tb.bearer(), grant.id, true),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.revoke_share(ta.bearer(), grant.id, false),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.revoke_share(grant.token.bearer(), grant.id, true),
            Err(ShareError::Refused)
        );
        service.revoke_share(ta.bearer(), grant.id, true).unwrap();
        assert_eq!(
            service.revoke_share(ta.bearer(), grant.id, true),
            Err(ShareError::Refused)
        );
        let mut out = Vec::new();
        assert_eq!(
            service.shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
        service
            .shared_download(fresh.token.bearer(), &f, SharePermission::Read, &mut out)
            .unwrap();
        assert_eq!(out, b"s");
    }
    #[test]
    fn share_audit_owner_only_minimized_events() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, _fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let f = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &f).unwrap().revision;
        let grant = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let mut out = Vec::new();
        service
            .shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out)
            .unwrap();
        service.revoke_share(ta.bearer(), grant.id, true).unwrap();
        assert_eq!(
            service.shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert_eq!(
            service.share_audit(ta.bearer()).unwrap(),
            vec![
                ShareAuditEvent {
                    action: ShareAction::Created,
                    grant: grant.id
                },
                ShareAuditEvent {
                    action: ShareAction::Downloaded,
                    grant: grant.id
                },
                ShareAuditEvent {
                    action: ShareAction::Revoked,
                    grant: grant.id
                },
            ]
        );
        assert!(service.share_audit(tb.bearer()).unwrap().is_empty());
        assert_eq!(
            service.share_audit(grant.token.bearer()),
            Err(ShareError::Refused)
        );
    }
    #[test]
    fn share_idor_matrix_never_leaks_global_or_same_owner_siblings() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let f = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let sibling = service
            .upload(
                ta.bearer(),
                &fa,
                "sibling.txt",
                1,
                proof(b"x").as_str(),
                &mut &b"x"[..],
            )
            .unwrap()
            .file;
        let foreign = service
            .upload(
                tb.bearer(),
                &fb,
                "foreign.txt",
                1,
                proof(b"y").as_str(),
                &mut &b"y"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &f).unwrap().revision;
        let grant = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let token = grant.token.bearer();
        let missing = FileId::new("nonexistent-fixture").unwrap();
        let mut out = Vec::new();
        for other in [&sibling, &foreign, &missing] {
            assert_eq!(
                service.shared_download(token, other, SharePermission::Read, &mut out),
                Err(ShareError::Refused)
            );
        }
        for raw in [
            "../secret",
            "/etc/passwd",
            "C:\\path",
            "..%2fsecret",
            "a/b",
            "a\\b",
        ] {
            assert!(FileId::new(raw).is_err());
        }
        assert_eq!(service.roots(token), Err(StorageError::Refused));
        assert_eq!(service.files(token, &fa), Err(StorageError::Refused));
        assert_eq!(service.files(token, &fb), Err(StorageError::Refused));
        assert_eq!(
            service.observe_file(token, &f),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            service.list_versions(token, &f),
            Err(OrganizationError::Refused)
        );
        assert_eq!(service.list_trash(token), Err(OrganizationError::Refused));
        assert_eq!(
            service.download(token, &f, &mut out),
            Err(StorageError::Refused)
        );
        assert_eq!(
            service.trash_file(token, &f, rev, true),
            Err(OrganizationError::Refused)
        );
        assert!(out.is_empty());
        service
            .shared_download(token, &f, SharePermission::Read, &mut out)
            .unwrap();
        assert_eq!(out, b"s");
        let updated = service
            .organize_file(ta.bearer(), &f, rev, &fa, "renamed.txt")
            .unwrap();
        assert!(updated.revision > rev);
        out.clear();
        assert_eq!(
            service.shared_download(token, &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
        assert_eq!(service.share_audit(tb.bearer()).unwrap(), Vec::new());
    }
    #[test]
    fn v04_gate_expired_and_revoked_grants_fail_closed_no_global_listing() {
        let root = RootFixture::new();
        let (mut service, a, b, fa, fb) = setup(&root);
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let f = service
            .upload(
                ta.bearer(),
                &fa,
                "share.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let rev = service.observe_file(ta.bearer(), &f).unwrap().revision;
        let expired = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_millis(1),
                true,
            )
            .unwrap();
        let revoked = service
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        service.revoke_share(ta.bearer(), revoked.id, true).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(10));
        for token in [expired.token.bearer(), revoked.token.bearer()] {
            let mut out = Vec::new();
            assert_eq!(
                service.shared_download(token, &f, SharePermission::Read, &mut out),
                Err(ShareError::Refused)
            );
            assert_eq!(service.roots(token), Err(StorageError::Refused));
            assert_eq!(service.files(token, &fa), Err(StorageError::Refused));
            assert_eq!(service.files(token, &fb), Err(StorageError::Refused));
            assert_eq!(service.share_audit(token), Err(ShareError::Refused));
            assert!(out.is_empty());
        }
        assert!(service.share_audit(tb.bearer()).unwrap().is_empty());
        let mut own = Vec::new();
        service.download(ta.bearer(), &f, &mut own).unwrap();
        assert_eq!(own, b"s");
    }
    #[test]
    fn durable_v5_projection_excludes_credentials_and_preserves_logical_rows() {
        use crate::durable::DurableService;
        let root = RootFixture::new();
        let mut durable = DurableService::initialize(&root.0).unwrap();
        let a = AccountId::new("projection-a").unwrap();
        let b = AccountId::new("projection-b").unwrap();
        let fa = durable
            .provision_account(&a, PASSWORD_A, &DisplayName::new("Root-A").unwrap(), 64)
            .unwrap();
        let fb = durable
            .provision_account(&b, PASSWORD_B, &DisplayName::new("Root-B").unwrap(), 64)
            .unwrap();
        let service = durable.service();
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        let file = service
            .upload(
                ta.bearer(),
                &fa,
                "projected.txt",
                3,
                proof(b"old").as_str(),
                &mut &b"old"[..],
            )
            .unwrap()
            .file;
        let foreign_file = service
            .upload(
                tb.bearer(),
                &fb,
                "other.txt",
                3,
                proof(b"xyz").as_str(),
                &mut &b"xyz"[..],
            )
            .unwrap()
            .file;
        let observed = service.observe_file(ta.bearer(), &file).unwrap();
        let stage = service
            .begin_version_upload(
                ta.bearer(),
                &file,
                observed.revision,
                3,
                proof(b"new").as_str(),
            )
            .unwrap();
        service
            .append_upload(
                ta.bearer(),
                &stage.reference,
                0,
                &stage.prefix_sha256,
                &mut &b"new"[..],
            )
            .unwrap();
        service
            .finish_upload(ta.bearer(), &stage.reference)
            .unwrap();
        let observed = service.observe_file(ta.bearer(), &file).unwrap();
        service
            .trash_file(ta.bearer(), &file, observed.revision, true)
            .unwrap();
        let before = service.local.metadata.backup_inventory().unwrap();
        let versions = service.list_versions(ta.bearer(), &file).unwrap();
        let credential = service.local.metadata.credential(&a).unwrap().unwrap();
        // Direct old method remains refused. Only a fresh allowlist projection
        // may serialize; no credential column or password appears in it.
        assert!(service.local.metadata.backup_db_bytes().is_err());
        let data = service
            .local
            .metadata
            .credential_free_backup_projection()
            .unwrap();
        assert_eq!(
            service
                .local
                .metadata
                .credential_free_backup_projection()
                .unwrap(),
            data
        );
        for forbidden in [
            b"account_credentials".as_slice(),
            b"password_hash".as_slice(),
            b"$argon2id$".as_slice(),
            PASSWORD_A,
            PASSWORD_B,
            credential.as_bytes(),
        ] {
            assert!(!data.windows(forbidden.len()).any(|part| part == forbidden));
        }
        let projected = crate::metadata::MetadataStore::from_backup_bytes(&data).unwrap();
        assert_eq!(
            projected.backup_accounts().unwrap(),
            vec![a.clone(), b.clone()]
        );
        assert_eq!(projected.backup_inventory().unwrap(), before);
        assert!(projected.files_owned(&a, &fa).unwrap().is_empty()); // logical trash preserved
        assert_eq!(projected.files_owned(&b, &fb).unwrap()[0].id, foreign_file);
        assert!(projected.files_owned(&b, &fa).is_err());
        assert_eq!(projected.list_versions(&a, &file).unwrap(), versions);
        assert!(projected.list_versions(&b, &file).is_err());
        // A pending reservation prevents projection and does not mutate the source.
        service
            .begin_upload(ta.bearer(), &fa, "pending.txt", 1, proof(b"x").as_str())
            .unwrap();
        assert!(service
            .local
            .metadata
            .credential_free_backup_projection()
            .is_err());
        assert!(service.local.metadata.credential(&a).unwrap().is_some());
        let mut isolated = crate::metadata::MetadataStore::isolated().unwrap();
        assert!(isolated.credential_free_backup_projection().is_err());
    }

    #[test]
    fn v5_credential_free_manifest_is_versioned_exact_and_refuses_tampering() {
        use crate::backup::{BackupError, BackupReceipt};
        use crate::durable::DurableService;
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let mut durable = DurableService::initialize(&root.0).unwrap();
        let a = AccountId::new("manifest-a").unwrap();
        let folder = durable
            .provision_account(&a, PASSWORD_A, &DisplayName::new("Root-A").unwrap(), 64)
            .unwrap();
        let service = durable.service();
        let token = service.login(&a, PASSWORD_A).unwrap();
        service
            .upload(
                token.bearer(),
                &folder,
                "snapshot.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        assert_eq!(
            service.capture_credential_free_backup(backup.dir(), false),
            Err(BackupError::Refused)
        );
        assert_eq!(
            service.capture_backup(backup.dir(), true),
            Err(BackupError::Refused)
        );
        let mut monitor = crate::backup::BackupMonitor::default();
        let receipt = service
            .capture_credential_free_backup_monitored(backup.dir(), true, &mut monitor)
            .unwrap();
        let report = monitor.report();
        assert_eq!(report.phase, crate::backup::BackupPhase::Complete);
        assert_eq!(report.error, None);
        assert_eq!(report.accepted_bytes, receipt.size);
        assert_eq!(report.published_objects, 1);
        assert!(report.observations >= 5);
        let archive_store = backup.store();
        let bytes = archive_store
            .read_verified(&receipt.id, receipt.size, &receipt.hash)
            .unwrap();
        assert!(bytes.starts_with(b"DFHCBK02"));
        assert!(!bytes
            .windows(b"account_credentials".len())
            .any(|w| w == b"account_credentials"));
        assert!(!bytes
            .windows(b"$argon2id$".len())
            .any(|w| w == b"$argon2id$"));
        let checked = crate::backup::verify_projection(&archive_store, &receipt, true).unwrap();
        assert_eq!(checked.blobs.len(), 1);
        assert_eq!(checked.blobs[0].1, b"abc");
        assert!(matches!(
            crate::backup::verify(&archive_store, &receipt, true),
            Err(BackupError::Integrity)
        ));
        assert!(matches!(
            crate::backup::verify_projection(&archive_store, &receipt, false),
            Err(BackupError::Refused)
        ));
        assert_eq!(
            service.capture_credential_free_backup(backup.dir(), true),
            Err(BackupError::Refused)
        );
        let path = std::fs::read_dir(&backup.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut corrupted = bytes.clone();
        *corrupted.last_mut().unwrap() = b'Z';
        std::fs::write(&path, &corrupted).unwrap();
        assert!(matches!(
            crate::backup::verify_projection(&archive_store, &receipt, true),
            Err(BackupError::Integrity)
        ));
        let forged = BackupReceipt {
            id: receipt.id.clone(),
            size: receipt.size,
            hash: crate::backup::digest(&corrupted).unwrap(),
        };
        assert!(matches!(
            crate::backup::verify_projection(&archive_store, &forged, true),
            Err(BackupError::Integrity)
        ));
        // A supplied digest cannot transform a truncated/foreign version into
        // a valid credential-free manifest either.
        corrupted = bytes.clone();
        corrupted[7] = b'1';
        std::fs::write(&path, &corrupted).unwrap();
        let forged = BackupReceipt {
            id: receipt.id.clone(),
            size: receipt.size,
            hash: crate::backup::digest(&corrupted).unwrap(),
        };
        assert!(matches!(
            crate::backup::verify_projection(&archive_store, &forged, true),
            Err(BackupError::Integrity)
        ));
        let truncated = &bytes[..bytes.len() - 1];
        std::fs::write(&path, truncated).unwrap();
        let forged = BackupReceipt {
            id: receipt.id.clone(),
            size: truncated.len() as u64,
            hash: crate::backup::digest(truncated).unwrap(),
        };
        assert!(matches!(
            crate::backup::verify_projection(&archive_store, &forged, true),
            Err(BackupError::Integrity)
        ));
        let mut original = Vec::new();
        let row = service.files(token.bearer(), &folder).unwrap();
        let FolderView::Ready(files) = row else {
            panic!("source missing")
        };
        service
            .download(token.bearer(), &files[0].id, &mut original)
            .unwrap();
        assert_eq!(original, b"abc");
    }

    #[test]
    fn v5_projected_archive_restores_isolated_acl_with_reset_and_interruption_refusal() {
        use crate::backup::{BackupError, BackupReceipt};
        use crate::durable::DurableService;
        const RESET_A: &[u8] = b"fixture-recovery-new-password-a";
        const RESET_B: &[u8] = b"fixture-recovery-new-password-b";
        let root = RootFixture::new();
        let archive = RootFixture::new();
        let target = RootFixture::new();
        let partial = RootFixture::new();
        let occupied = RootFixture::new();
        let journal_root = RootFixture::new();
        let mut journal =
            crate::backup_journal::BackupObservationJournal::open(journal_root.dir(), vec![])
                .unwrap();
        let mut monitor = crate::backup::BackupMonitor::default();
        let mut durable = DurableService::initialize(&root.0).unwrap();
        let a = AccountId::new("recover-a").unwrap();
        let b = AccountId::new("recover-b").unwrap();
        let fa = durable
            .provision_account(&a, PASSWORD_A, &DisplayName::new("Source-A").unwrap(), 64)
            .unwrap();
        let fb = durable
            .provision_account(&b, PASSWORD_B, &DisplayName::new("Source-B").unwrap(), 64)
            .unwrap();
        let original = durable.service();
        let ta = original.login(&a, PASSWORD_A).unwrap();
        let tb = original.login(&b, PASSWORD_B).unwrap();
        let f = original
            .upload(
                ta.bearer(),
                &fa,
                "history.txt",
                3,
                proof(b"old").as_str(),
                &mut &b"old"[..],
            )
            .unwrap()
            .file;
        let g = original
            .upload(
                tb.bearer(),
                &fb,
                "other.txt",
                3,
                proof(b"xyz").as_str(),
                &mut &b"xyz"[..],
            )
            .unwrap()
            .file;
        let observed = original.observe_file(ta.bearer(), &f).unwrap();
        let version = original
            .begin_version_upload(
                ta.bearer(),
                &f,
                observed.revision,
                3,
                proof(b"new").as_str(),
            )
            .unwrap();
        original
            .append_upload(
                ta.bearer(),
                &version.reference,
                0,
                &version.prefix_sha256,
                &mut &b"new"[..],
            )
            .unwrap();
        original
            .finish_upload(ta.bearer(), &version.reference)
            .unwrap();
        let versions = original.list_versions(ta.bearer(), &f).unwrap();
        let observed = original.observe_file(ta.bearer(), &f).unwrap();
        let trashed = original
            .trash_file(ta.bearer(), &f, observed.revision, true)
            .unwrap();
        let observed_g = original.observe_file(tb.bearer(), &g).unwrap();
        let grant = original
            .create_share(
                tb.bearer(),
                &g,
                observed_g.revision,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let captured = original
            .capture_backup_journaled(archive.dir(), true, true, &mut monitor, &mut journal)
            .unwrap();
        let receipt = captured.operation.unwrap();
        assert_eq!(
            captured.observation.unwrap().report().accepted_bytes,
            receipt.size
        );
        let inventory = original.local.metadata.backup_inventory().unwrap();
        let new_accounts = || {
            let mut accounts = AccountStore::new().unwrap();
            accounts.provision(a.clone(), RESET_A).unwrap();
            accounts.provision(b.clone(), RESET_B).unwrap();
            accounts
        };
        let mut missing = AccountStore::new().unwrap();
        missing.provision(a.clone(), RESET_A).unwrap();
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                missing,
                archive.dir(),
                target.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Refused)
        ));
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                archive.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Refused)
        ));
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                target.dir(),
                &receipt,
                false
            ),
            Err(BackupError::Refused)
        ));
        // A v2 archive cannot use the legacy v4 fixture importer.
        assert!(matches!(
            StorageService::restore_backup(
                new_accounts(),
                archive.dir(),
                target.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Integrity)
        ));
        let wrong = BackupReceipt {
            id: receipt.id.clone(),
            size: receipt.size,
            hash: proof(b"wrong"),
        };
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                target.dir(),
                &wrong,
                true
            ),
            Err(BackupError::Integrity)
        ));
        assert!(target.store().empty_root().unwrap());
        std::fs::write(occupied.0.join("sentinel"), b"keep").unwrap();
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                occupied.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Refused)
        ));
        assert_eq!(std::fs::read(occupied.0.join("sentinel")).unwrap(), b"keep");
        // Inject a failure after one real verified blob publication. No DB
        // or service becomes visible; preserve evidence and refuse reuse.
        assert!(matches!(
            crate::backup::restore_projection_fault_fixture(
                &archive.store(),
                &partial.store(),
                &receipt,
                &new_accounts()
            ),
            Err(BackupError::Unavailable)
        ));
        assert_eq!(std::fs::read_dir(&partial.0).unwrap().count(), 1);
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                partial.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Refused)
        ));
        assert_eq!(std::fs::read_dir(&partial.0).unwrap().count(), 1);

        let restored = StorageService::restore_backup_journaled(
            new_accounts(),
            archive.dir(),
            target.dir(),
            &receipt,
            true,
            true,
            &mut monitor,
            &mut journal,
        )
        .unwrap();
        assert_eq!(
            restored.observation.unwrap().report().phase,
            crate::backup::BackupPhase::Complete
        );
        let mut restored = restored.operation.unwrap();
        assert_eq!(journal.receipts().unwrap().len(), 2);
        assert!(!restored.local.is_durable());
        assert_eq!(
            restored.local.metadata.backup_inventory().unwrap(),
            inventory
        );
        assert!(matches!(
            restored.login(&a, PASSWORD_A),
            Err(StorageError::Refused)
        ));
        assert!(matches!(
            restored.login(&b, PASSWORD_B),
            Err(StorageError::Refused)
        ));
        let mut denied = Vec::new();
        assert_eq!(
            restored.download(tb.bearer(), &g, &mut denied),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.shared_download(grant.token.bearer(), &g, SharePermission::Read, &mut denied),
            Err(ShareError::Refused)
        );
        assert!(denied.is_empty());
        let new_a = restored.login(&a, RESET_A).unwrap();
        let new_b = restored.login(&b, RESET_B).unwrap();
        assert_eq!(
            restored.download(new_a.bearer(), &g, &mut denied),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.list_versions(new_b.bearer(), &f),
            Err(OrganizationError::Refused)
        );
        assert_eq!(
            restored.list_versions(new_a.bearer(), &f).unwrap(),
            versions
        );
        assert!(restored.list_trash(new_b.bearer()).unwrap().is_empty());
        assert_eq!(restored.list_trash(new_a.bearer()).unwrap()[0], trashed);
        let recovered = restored
            .create_folder(new_a.bearer(), None, "Recovered")
            .unwrap()
            .id;
        assert_ne!(recovered, fa);
        restored
            .restore_trash(
                new_a.bearer(),
                &f,
                trashed.file.revision,
                &versions[0].id,
                &recovered,
                "restored.txt",
                true,
            )
            .unwrap();
        let mut output = Vec::new();
        restored.download(new_a.bearer(), &f, &mut output).unwrap();
        assert_eq!(output, b"old");
        let mut other = Vec::new();
        restored.download(new_b.bearer(), &g, &mut other).unwrap();
        assert_eq!(other, b"xyz");
        assert_eq!(
            restored.begin_upload(new_a.bearer(), &fa, "too-big.txt", 59, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
        assert_eq!(
            original.local.metadata.backup_inventory().unwrap(),
            inventory
        );
        assert_eq!(original.list_trash(ta.bearer()).unwrap()[0], trashed);
        assert_eq!(std::fs::read_dir(root.0.join("blobs")).unwrap().count(), 3);
        assert_eq!(std::fs::read_dir(&target.0).unwrap().count(), 3);
        assert_eq!(std::fs::read_dir(&archive.0).unwrap().count(), 1);
        assert!(matches!(
            StorageService::restore_credential_free_backup(
                new_accounts(),
                archive.dir(),
                target.dir(),
                &receipt,
                true
            ),
            Err(BackupError::Refused)
        ));
    }

    #[test]
    fn backup_fixture_coherent_database_and_blobs_refuses_unconfirmed_or_pending() {
        use crate::backup::BackupError;
        let root = RootFixture::new();
        let dest = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        service
            .upload(
                token.bearer(),
                &fa,
                "snap.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        assert_eq!(
            service.capture_backup(dest.dir(), false),
            Err(BackupError::Refused)
        );
        assert_eq!(
            service.capture_backup(root.dir(), true),
            Err(BackupError::Refused)
        );
        let receipt = service.capture_backup(dest.dir(), true).unwrap();
        let archive = dest
            .store()
            .read_verified(&receipt.id, receipt.size, &receipt.hash)
            .unwrap();
        assert!(archive.starts_with(b"DFHCBK01"));
        assert!(archive.ends_with(b"abc"));
        assert_eq!(
            service.capture_backup(dest.dir(), true),
            Err(BackupError::Refused)
        );
        let unfinished = RootFixture::new();
        service
            .begin_upload(token.bearer(), &fa, "pending.txt", 1, proof(b"x").as_str())
            .unwrap();
        assert_eq!(
            service.capture_backup(unfinished.dir(), true),
            Err(BackupError::Refused)
        );
        assert_eq!(std::fs::read_dir(&unfinished.0).unwrap().count(), 0);
    }
    #[test]
    fn backup_manifest_verified_reimport_and_tamper_refusal() {
        use crate::backup::{BackupError, BackupReceipt};
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let (mut service, a, _b, fa, _fb) = setup(&root);
        let token = service.login(&a, PASSWORD_A).unwrap();
        service
            .upload(
                token.bearer(),
                &fa,
                "snap.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap();
        let receipt = service.capture_backup(backup.dir(), true).unwrap();
        let reopened = backup.store();
        assert!(matches!(
            crate::backup::verify(&reopened, &receipt, false),
            Err(BackupError::Refused)
        ));
        let checked = crate::backup::verify(&reopened, &receipt, true).unwrap();
        assert_eq!(checked.blobs.len(), 1);
        assert_eq!(checked.blobs[0].1, b"abc");
        assert_eq!(checked.metadata.files_owned(&a, &fa).unwrap().len(), 1);
        let path = std::fs::read_dir(&backup.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut data = std::fs::read(&path).unwrap();
        *data.last_mut().unwrap() = b'Z';
        std::fs::write(&path, &data).unwrap();
        assert!(matches!(
            crate::backup::verify(&reopened, &receipt, true),
            Err(BackupError::Integrity)
        ));
        let forged = BackupReceipt {
            id: receipt.id.clone(),
            size: receipt.size,
            hash: crate::backup::digest(&data).unwrap(),
        };
        // Even a new outer hash cannot make the mismatched inner blob valid.
        assert!(matches!(
            crate::backup::verify(&reopened, &forged, true),
            Err(BackupError::Integrity)
        ));
        let dest = RootFixture::new();
        std::fs::write(root.0.join("unexpected.fixture"), b"x").unwrap();
        assert_eq!(
            service.capture_backup(dest.dir(), true),
            Err(BackupError::Refused)
        );
        assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 0);
    }
    #[test]
    fn backup_restore_new_instance_preserves_acl_and_immutable_data() {
        use crate::backup::BackupError;
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let dest = RootFixture::new();
        let (mut original, a, b, fa, fb) = setup(&root);
        let token = original.login(&a, PASSWORD_A).unwrap();
        let foreign = original.login(&b, PASSWORD_B).unwrap();
        let f = original
            .upload(
                token.bearer(),
                &fa,
                "snap.txt",
                3,
                proof(b"abc").as_str(),
                &mut &b"abc"[..],
            )
            .unwrap()
            .file;
        let g = original
            .upload(
                foreign.bearer(),
                &fb,
                "other.txt",
                3,
                proof(b"xyz").as_str(),
                &mut &b"xyz"[..],
            )
            .unwrap()
            .file;
        let rev = original.observe_file(token.bearer(), &f).unwrap().revision;
        let grant = original
            .create_share(
                token.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let receipt = original.capture_backup(backup.dir(), true).unwrap();
        let accounts = || {
            let mut store = AccountStore::new().unwrap();
            store.provision(a.clone(), PASSWORD_A).unwrap();
            store.provision(b.clone(), PASSWORD_B).unwrap();
            store
        };
        let missing = AccountStore::new().unwrap();
        assert!(matches!(
            StorageService::restore_backup(missing, backup.dir(), dest.dir(), &receipt, true),
            Err(BackupError::Refused)
        ));
        assert!(matches!(
            StorageService::restore_backup(accounts(), backup.dir(), dest.dir(), &receipt, false),
            Err(BackupError::Refused)
        ));
        assert!(matches!(
            StorageService::restore_backup(accounts(), backup.dir(), backup.dir(), &receipt, true),
            Err(BackupError::Refused)
        ));
        assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 0);
        let mut restored =
            StorageService::restore_backup(accounts(), backup.dir(), dest.dir(), &receipt, true)
                .unwrap();
        assert!(matches!(
            StorageService::restore_backup(accounts(), backup.dir(), dest.dir(), &receipt, true),
            Err(BackupError::Refused)
        ));
        let mut denied = Vec::new();
        assert_eq!(
            restored.download(token.bearer(), &f, &mut denied),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut denied),
            Err(ShareError::Refused)
        );
        let new_a = restored.login(&a, PASSWORD_A).unwrap();
        let new_b = restored.login(&b, PASSWORD_B).unwrap();
        assert_eq!(
            restored.download(new_b.bearer(), &f, &mut denied),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.download(new_a.bearer(), &g, &mut denied),
            Err(StorageError::Refused)
        );
        assert!(denied.is_empty());
        restored.download(new_a.bearer(), &f, &mut denied).unwrap();
        assert_eq!(denied, b"abc");
        let mut other = Vec::new();
        restored.download(new_b.bearer(), &g, &mut other).unwrap();
        assert_eq!(other, b"xyz");
        assert_eq!(
            restored.list_versions(new_a.bearer(), &f).unwrap(),
            original.list_versions(token.bearer(), &f).unwrap()
        );
        assert_eq!(
            restored.begin_upload(new_a.bearer(), &fa, "too-big.txt", 62, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 2);
        assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 2);
    }
    #[test]
    fn v05_gate_restored_trash_versions_and_acl_on_fresh_fixture() {
        use crate::backup::BackupError;
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let dest = RootFixture::new();
        let (mut original, a, b, fa, fb) = setup(&root);
        let token = original.login(&a, PASSWORD_A).unwrap();
        let foreign = original.login(&b, PASSWORD_B).unwrap();
        let f = original
            .upload(
                token.bearer(),
                &fa,
                "snap.txt",
                3,
                proof(b"old").as_str(),
                &mut &b"old"[..],
            )
            .unwrap()
            .file;
        let g = original
            .upload(
                foreign.bearer(),
                &fb,
                "other.txt",
                3,
                proof(b"xyz").as_str(),
                &mut &b"xyz"[..],
            )
            .unwrap()
            .file;
        let rev = original.observe_file(token.bearer(), &f).unwrap().revision;
        let next = original
            .begin_version_upload(token.bearer(), &f, rev, 3, proof(b"new").as_str())
            .unwrap();
        original
            .append_upload(
                token.bearer(),
                &next.reference,
                0,
                &next.prefix_sha256,
                &mut &b"new"[..],
            )
            .unwrap();
        original
            .finish_upload(token.bearer(), &next.reference)
            .unwrap();
        let before = original.observe_file(token.bearer(), &f).unwrap();
        let trash = original
            .trash_file(token.bearer(), &f, before.revision, true)
            .unwrap();
        let vers = original.list_versions(token.bearer(), &f).unwrap();
        let receipt = original.capture_backup(backup.dir(), true).unwrap();
        let accounts = || {
            let mut store = AccountStore::new().unwrap();
            store.provision(a.clone(), PASSWORD_A).unwrap();
            store.provision(b.clone(), PASSWORD_B).unwrap();
            store
        };
        // Bad trusted receipt must refuse before any destination stage.
        let mut bad = receipt.clone();
        bad.hash = proof(b"wrong");
        assert!(matches!(
            StorageService::restore_backup(accounts(), backup.dir(), dest.dir(), &bad, true),
            Err(BackupError::Integrity)
        ));
        assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 0);
        let mut restored =
            StorageService::restore_backup(accounts(), backup.dir(), dest.dir(), &receipt, true)
                .unwrap();
        let ta = restored.login(&a, PASSWORD_A).unwrap();
        let tb = restored.login(&b, PASSWORD_B).unwrap();
        assert_eq!(
            restored.list_trash(ta.bearer()).unwrap(),
            vec![trash.clone()]
        );
        assert!(restored.list_trash(tb.bearer()).unwrap().is_empty());
        assert_eq!(restored.list_versions(ta.bearer(), &f).unwrap(), vers);
        assert_eq!(
            restored.list_versions(tb.bearer(), &f),
            Err(OrganizationError::Refused)
        );
        let mut out = Vec::new();
        assert_eq!(
            restored.download(tb.bearer(), &f, &mut out),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.download(ta.bearer(), &g, &mut out),
            Err(StorageError::Refused)
        );
        assert!(out.is_empty());
        assert_eq!(
            restored.restore_trash(
                tb.bearer(),
                &f,
                trash.file.revision,
                &vers[0].id,
                &fb,
                "recover.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        restored
            .restore_trash(
                ta.bearer(),
                &f,
                trash.file.revision,
                &vers[0].id,
                &fa,
                "recover.txt",
                true,
            )
            .unwrap();
        restored.download(ta.bearer(), &f, &mut out).unwrap();
        assert_eq!(out, b"old");
        let mut other = Vec::new();
        restored.download(tb.bearer(), &g, &mut other).unwrap();
        assert_eq!(other, b"xyz");
        assert_eq!(restored.list_versions(ta.bearer(), &f).unwrap().len(), 2);
        assert_eq!(
            restored.begin_upload(ta.bearer(), &fa, "quota.txt", 59, proof(b"x").as_str()),
            Err(StorageError::Limit)
        );
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 3);
        assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 3);
        assert_eq!(original.list_trash(token.bearer()).unwrap(), vec![trash]);
    }
    #[test]
    fn backup_access_boundary_old_grant_session_and_wrong_password_refused() {
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let dest = RootFixture::new();
        let (mut original, a, b, fa, fb) = setup(&root);
        let token = original.login(&a, PASSWORD_A).unwrap();
        let tb = original.login(&b, PASSWORD_B).unwrap();
        let f = original
            .upload(
                token.bearer(),
                &fa,
                "private.txt",
                1,
                proof(b"a").as_str(),
                &mut &b"a"[..],
            )
            .unwrap()
            .file;
        let g = original
            .upload(
                tb.bearer(),
                &fb,
                "other.txt",
                1,
                proof(b"b").as_str(),
                &mut &b"b"[..],
            )
            .unwrap()
            .file;
        let rev = original.observe_file(token.bearer(), &f).unwrap().revision;
        let grant = original
            .create_share(
                token.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let receipt = original.capture_backup(backup.dir(), true).unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b.clone(), PASSWORD_B).unwrap();
        let mut restored =
            StorageService::restore_backup(accounts, backup.dir(), dest.dir(), &receipt, true)
                .unwrap();
        assert!(matches!(
            restored.login(&a, PASSWORD_B),
            Err(StorageError::Refused)
        ));
        assert!(matches!(
            restored.login(&b, PASSWORD_A),
            Err(StorageError::Refused)
        ));
        assert_eq!(restored.roots(token.bearer()), Err(StorageError::Refused));
        assert_eq!(
            restored.roots(grant.token.bearer()),
            Err(StorageError::Refused)
        );
        let mut out = Vec::new();
        assert_eq!(
            restored.shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        let new_a = restored.login(&a, PASSWORD_A).unwrap();
        let new_b = restored.login(&b, PASSWORD_B).unwrap();
        assert_eq!(
            restored.files(new_a.bearer(), &fb),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.files(new_b.bearer(), &fa),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.download(new_a.bearer(), &g, &mut out),
            Err(StorageError::Refused)
        );
        assert_eq!(
            restored.download(new_b.bearer(), &f, &mut out),
            Err(StorageError::Refused)
        );
        assert!(out.is_empty());
        restored.download(new_a.bearer(), &f, &mut out).unwrap();
        assert_eq!(out, b"a");
        let mut other = Vec::new();
        restored.download(new_b.bearer(), &g, &mut other).unwrap();
        assert_eq!(other, b"b");
        assert!(restored.share_audit(new_a.bearer()).unwrap().is_empty());
    }
    #[test]
    fn v09_fixture_user_upload_version_share_revoke_restore() {
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let dest = RootFixture::new();
        let (mut original, a, b, fa, fb) = setup(&root);
        let ta = original.login(&a, PASSWORD_A).unwrap();
        let f = original
            .upload(
                ta.bearer(),
                &fa,
                "journey.txt",
                3,
                proof(b"one").as_str(),
                &mut &b"one"[..],
            )
            .unwrap()
            .file;
        let observed = original.observe_file(ta.bearer(), &f).unwrap();
        let next = original
            .begin_version_upload(
                ta.bearer(),
                &f,
                observed.revision,
                3,
                proof(b"two").as_str(),
            )
            .unwrap();
        original
            .append_upload(
                ta.bearer(),
                &next.reference,
                0,
                &next.prefix_sha256,
                &mut &b"two"[..],
            )
            .unwrap();
        original
            .finish_upload(ta.bearer(), &next.reference)
            .unwrap();
        let rev = original.observe_file(ta.bearer(), &f).unwrap().revision;
        let grant = original
            .create_share(
                ta.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let mut out = Vec::new();
        original
            .shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out)
            .unwrap();
        assert_eq!(out, b"two");
        original.revoke_share(ta.bearer(), grant.id, true).unwrap();
        out.clear();
        assert_eq!(
            original.shared_download(grant.token.bearer(), &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
        let trash = original.trash_file(ta.bearer(), &f, rev, true).unwrap();
        let history = original.list_versions(ta.bearer(), &f).unwrap();
        let receipt = original.capture_backup(backup.dir(), true).unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b.clone(), PASSWORD_B).unwrap();
        let mut restored =
            StorageService::restore_backup(accounts, backup.dir(), dest.dir(), &receipt, true)
                .unwrap();
        let new_a = restored.login(&a, PASSWORD_A).unwrap();
        let new_b = restored.login(&b, PASSWORD_B).unwrap();
        assert_eq!(
            restored.restore_trash(
                new_b.bearer(),
                &f,
                trash.file.revision,
                &history[0].id,
                &fb,
                "restored.txt",
                true
            ),
            Err(OrganizationError::Refused)
        );
        restored
            .restore_trash(
                new_a.bearer(),
                &f,
                trash.file.revision,
                &history[0].id,
                &fa,
                "restored.txt",
                true,
            )
            .unwrap();
        restored.download(new_a.bearer(), &f, &mut out).unwrap();
        assert_eq!(out, b"one");
        assert_eq!(restored.list_versions(new_a.bearer(), &f).unwrap().len(), 2);
        assert!(restored.list_trash(new_a.bearer()).unwrap().is_empty());
        assert_eq!(original.list_trash(ta.bearer()).unwrap(), vec![trash]);
    }
    #[test]
    fn backup_archive_excludes_fixture_passwords_session_share_tokens_and_hashes() {
        let root = RootFixture::new();
        let backup = RootFixture::new();
        let (mut original, a, b, fa, _fb) = setup(&root);
        let token = original.login(&a, PASSWORD_A).unwrap();
        let other = original.login(&b, PASSWORD_B).unwrap();
        let f = original
            .upload(
                token.bearer(),
                &fa,
                "private.txt",
                1,
                proof(b"s").as_str(),
                &mut &b"s"[..],
            )
            .unwrap()
            .file;
        let rev = original.observe_file(token.bearer(), &f).unwrap().revision;
        let grant = original
            .create_share(
                token.bearer(),
                &f,
                rev,
                std::time::Duration::from_secs(60),
                true,
            )
            .unwrap();
        let receipt = original.capture_backup(backup.dir(), true).unwrap();
        let data = backup
            .store()
            .read_verified(&receipt.id, receipt.size, &receipt.hash)
            .unwrap();
        let includes = |needle: &[u8]| {
            !needle.is_empty() && data.windows(needle.len()).any(|part| part == needle)
        };
        // No assertion prints the secret values.
        for secret in [
            PASSWORD_A,
            PASSWORD_B,
            token.bearer(),
            other.bearer(),
            grant.token.bearer(),
            b"$argon2id$",
        ] {
            assert!(!includes(secret));
        }
        use sha2::{Digest as _, Sha256};
        for bearer in [token.bearer(), other.bearer(), grant.token.bearer()] {
            let hash = Sha256::digest(bearer);
            assert!(!includes(&hash));
            let hex = crate::backup::digest(bearer).unwrap();
            assert!(!includes(hex.as_str().as_bytes()));
        }
        // Secret non-inclusion is not archive encryption; private content remains.
        assert!(includes(b"private.txt"));
        let mut out = Vec::new();
        assert_eq!(
            original.shared_download(other.bearer(), &f, SharePermission::Read, &mut out),
            Err(ShareError::Refused)
        );
        assert!(out.is_empty());
    }
}
