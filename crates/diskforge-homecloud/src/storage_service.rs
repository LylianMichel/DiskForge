//! Local Linux-only direct service using existing session and metadata authority.
//! No IPC, route, server or automatic filesystem discovery.
use crate::{
    accounts::AccountStore,
    blob_store::{BlobError, BlobStore},
    local_service::{FolderView, LocalError, LocalService},
    metadata::{FolderRow, MetadataError},
    sessions::SessionToken,
};
use cap_std::fs::Dir;
use diskforge_domain::{
    homecloud::contract::{AccountId, DisplayName, FileId, FolderId, VersionId},
    syncforge::sync_contract::Digest,
};
use std::io::Read;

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

pub struct StorageService {
    local: LocalService,
    blobs: BlobStore,
}

impl StorageService {
    pub fn isolated(accounts: AccountStore, directory: Dir) -> Result<Self, StorageError> {
        Ok(Self {
            local: LocalService::isolated(accounts)?,
            blobs: BlobStore::from_dir(directory)?,
        })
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
    pub fn logout(&mut self, bearer: &[u8]) -> Result<(), StorageError> {
        Ok(self.local.logout(bearer)?)
    }

    /// Verified single upload. Quota reservation is transactional within the isolated
    /// metadata transaction, even if staging or publication later fails.
    /// No client-provided path, owner or blob ID.
    pub fn upload(
        &mut self,
        bearer: &[u8],
        folder: &FolderId,
        raw_label: &str,
        size: u64,
        expected_hash: &str,
        input: &mut impl Read,
    ) -> Result<UploadResult, StorageError> {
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
        let mut stage = self.blobs.stage(id, size)?;
        self.blobs.append_stream(&mut stage, input)?;
        if self
            .local
            .sessions
            .resolve(bearer)
            .map_err(LocalError::from)?
            != owner
        {
            return Err(StorageError::Refused);
        }
        let verified = self.blobs.verify_publish(stage, &hash)?;
        // If SQL fails after rename, blob remains unreferenced and charged;
        // never visible via metadata. Explicit forensic reconciliation pending.
        let file =
            FileId::new(BlobStore::fresh_id()?.as_str()).map_err(|_| StorageError::Unavailable)?;
        let version = VersionId::new(BlobStore::fresh_id()?.as_str())
            .map_err(|_| StorageError::Unavailable)?;
        self.local
            .metadata
            .commit_verified_upload(&owner, folder, &label, &file, &version, verified)?;
        Ok(UploadResult {
            file,
            size_bytes: size,
        })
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
}
