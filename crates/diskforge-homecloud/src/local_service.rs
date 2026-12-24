//! Direct-call HomeCloud read authority. No RPC, socket, OS files or download.
use crate::{
    accounts::{AccountStore, AuthError},
    metadata::{
        FileObservation, FileRow, FolderObservation, FolderRow, MetadataError, MetadataStore,
        OrganizationError,
    },
    sessions::{SessionService, SessionToken},
};
use diskforge_domain::homecloud::contract::{AccountId, DisplayName, FileId, FolderId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalError {
    Refused,
    Unavailable,
}
impl From<AuthError> for LocalError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::Refused => Self::Refused,
            AuthError::Unavailable => Self::Unavailable,
        }
    }
}
impl From<MetadataError> for LocalError {
    fn from(error: MetadataError) -> Self {
        match error {
            MetadataError::Refused | MetadataError::Quota => Self::Refused,
            MetadataError::Unavailable => Self::Unavailable,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderView {
    Empty,
    Ready(Vec<FileRow>),
}

/// Local isolated test entry point, not connected to the desktop or transport.
pub struct LocalService {
    pub(crate) sessions: SessionService,
    pub(crate) metadata: MetadataStore,
    #[cfg(target_os = "linux")]
    durable: bool,
}

impl LocalService {
    pub fn isolated(accounts: AccountStore) -> Result<Self, LocalError> {
        Ok(Self {
            sessions: SessionService::new(accounts),
            metadata: MetadataStore::isolated()?,
            #[cfg(target_os = "linux")]
            durable: false,
        })
    }

    /// Reimported v4 fixture metadata only. Never creates a durable lease
    /// or reuses the v5 server password hash table.
    #[cfg(target_os = "linux")]
    pub(crate) fn restored_isolated(accounts: AccountStore, metadata: MetadataStore) -> Self {
        Self {
            sessions: SessionService::new(accounts),
            metadata,
            durable: false,
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn durable(metadata: MetadataStore) -> Result<Self, LocalError> {
        Ok(Self {
            sessions: SessionService::new(AccountStore::new()?),
            metadata,
            durable: true,
        })
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn is_durable(&self) -> bool {
        self.durable
    }

    pub fn login(
        &mut self,
        account: &AccountId,
        password: &[u8],
    ) -> Result<SessionToken, LocalError> {
        #[cfg(target_os = "linux")]
        if self.durable {
            let hash = self.metadata.credential(account)?;
            return Ok(self.sessions.login_persisted(
                account,
                password,
                hash.as_deref().map(String::as_str),
            )?);
        }
        Ok(self.sessions.login(account, password)?)
    }

    // Only bearer from client; no client-supplied owner or absolute path.
    pub fn roots(&mut self, bearer: &[u8]) -> Result<Vec<FolderRow>, LocalError> {
        let owner = self.sessions.resolve(bearer)?;
        Ok(self.metadata.roots(&owner)?)
    }

    // Empty is only returned after token and exact ownership validation.
    pub fn files(&mut self, bearer: &[u8], folder: &FolderId) -> Result<FolderView, LocalError> {
        let owner = self.sessions.resolve(bearer)?;
        let rows = self.metadata.files_owned(&owner, folder)?;
        if rows.is_empty() {
            Ok(FolderView::Empty)
        } else {
            Ok(FolderView::Ready(rows))
        }
    }

    pub(crate) fn organization_owner(
        &mut self,
        bearer: &[u8],
    ) -> Result<AccountId, OrganizationError> {
        self.sessions.resolve(bearer).map_err(|e| match e {
            AuthError::Refused => OrganizationError::Refused,
            AuthError::Unavailable => OrganizationError::Unavailable,
        })
    }
    pub fn observe_folder(
        &mut self,
        bearer: &[u8],
        id: &FolderId,
    ) -> Result<FolderObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.observe_folder(&owner, id)
    }
    pub fn observe_file(
        &mut self,
        bearer: &[u8],
        id: &FileId,
    ) -> Result<FileObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.observe_file(&owner, id)
    }
    pub fn create_folder(
        &mut self,
        bearer: &[u8],
        parent: Option<&FolderId>,
        label: &str,
    ) -> Result<FolderObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.create_folder(
            &owner,
            parent,
            &DisplayName::new(label).map_err(|_| OrganizationError::Refused)?,
        )
    }
    pub fn organize_folder(
        &mut self,
        bearer: &[u8],
        id: &FolderId,
        revision: u64,
        parent: Option<&FolderId>,
        label: &str,
    ) -> Result<FolderObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.organize_folder(
            &owner,
            id,
            revision,
            parent,
            &DisplayName::new(label).map_err(|_| OrganizationError::Refused)?,
        )
    }
    pub fn organize_file(
        &mut self,
        bearer: &[u8],
        id: &FileId,
        revision: u64,
        parent: &FolderId,
        label: &str,
    ) -> Result<FileObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.organize_file(
            &owner,
            id,
            revision,
            parent,
            &DisplayName::new(label).map_err(|_| OrganizationError::Refused)?,
        )
    }

    pub fn browse_catalog(
        &mut self,
        bearer: &[u8],
        request: &crate::metadata::CatalogRequest,
    ) -> Result<crate::metadata::CatalogPage, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.browse(&owner, request)
    }

    pub fn list_versions(
        &mut self,
        bearer: &[u8],
        file: &FileId,
    ) -> Result<Vec<crate::metadata::VersionObservation>, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.list_versions(&owner, file)
    }
    pub fn list_trash(
        &mut self,
        bearer: &[u8],
    ) -> Result<Vec<crate::metadata::TrashObservation>, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.list_trash(&owner)
    }
    pub fn trash_file(
        &mut self,
        bearer: &[u8],
        file: &FileId,
        revision: u64,
        confirmed: bool,
    ) -> Result<crate::metadata::TrashObservation, OrganizationError> {
        let owner = self.organization_owner(bearer)?;
        self.metadata.trash_file(&owner, file, revision, confirmed)
    }

    pub fn logout(&mut self, bearer: &[u8]) -> Result<(), LocalError> {
        Ok(self.sessions.logout(bearer)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diskforge_domain::homecloud::contract::{BlobId, VersionId};

    const PASSWORD_A: &[u8] = b"fixture-service-password-a";
    const PASSWORD_B: &[u8] = b"fixture-service-password-b";
    fn setup() -> (LocalService, AccountId, AccountId, FolderId, FolderId) {
        let a = AccountId::new("fixture-a").unwrap();
        let b = AccountId::new("fixture-b").unwrap();
        let fa = FolderId::new("fixture-folder-a").unwrap();
        let fb = FolderId::new("fixture-folder-b").unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts.provision(a.clone(), PASSWORD_A).unwrap();
        accounts.provision(b.clone(), PASSWORD_B).unwrap();
        let mut service = LocalService::isolated(accounts).unwrap();
        // Internal trusted synthetic seed only. No public owner-based writes.
        service.metadata.seed_account(&a).unwrap();
        service.metadata.seed_account(&b).unwrap();
        service
            .metadata
            .seed_folder(&a, &fa, None, &DisplayName::new("fixture-a").unwrap())
            .unwrap();
        service
            .metadata
            .seed_folder(&b, &fb, None, &DisplayName::new("fixture-b").unwrap())
            .unwrap();
        (service, a, b, fa, fb)
    }

    #[test]
    fn actual_local_login_acl_empty_and_idor_refusals() {
        let (mut service, a, b, fa, fb) = setup();
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        assert_eq!(service.roots(ta.bearer()).unwrap()[0].id, fa);
        assert_eq!(service.roots(tb.bearer()).unwrap()[0].id, fb);
        assert_eq!(service.files(ta.bearer(), &fa), Ok(FolderView::Empty));
        assert_eq!(service.files(tb.bearer(), &fb), Ok(FolderView::Empty));
        assert_eq!(service.files(ta.bearer(), &fb), Err(LocalError::Refused));
        assert_eq!(service.files(tb.bearer(), &fa), Err(LocalError::Refused));
        assert_eq!(
            service.files(ta.bearer(), &FolderId::new("nonexistent").unwrap()),
            Err(LocalError::Refused)
        );
        assert_eq!(service.roots(&[0u8; 32]), Err(LocalError::Refused));
    }

    #[test]
    fn real_metadata_is_visible_only_to_owner_and_revoked_token_reads_nothing() {
        let (mut service, a, b, fa, fb) = setup();
        service
            .metadata
            .seed_file(
                &fa,
                &FileId::new("file-a").unwrap(),
                &DisplayName::new("fixture-a.txt").unwrap(),
                Some(0),
                &VersionId::new("fixture-v").unwrap(),
                &BlobId::new("fixture-blob").unwrap(),
                None,
            )
            .unwrap();
        let ta = service.login(&a, PASSWORD_A).unwrap();
        let tb = service.login(&b, PASSWORD_B).unwrap();
        assert!(
            matches!(service.files(ta.bearer(), &fa), Ok(FolderView::Ready(rows)) if rows.len()==1 && rows[0].size_bytes==Some(0))
        );
        assert_eq!(service.files(tb.bearer(), &fb), Ok(FolderView::Empty));
        assert_eq!(service.files(tb.bearer(), &fa), Err(LocalError::Refused));
        service.logout(ta.bearer()).unwrap();
        assert_eq!(service.files(ta.bearer(), &fa), Err(LocalError::Refused));
        assert_eq!(service.roots(ta.bearer()), Err(LocalError::Refused));
        service.sessions.revoke_account(&b).unwrap();
        assert_eq!(service.files(tb.bearer(), &fb), Err(LocalError::Refused));
    }
}
