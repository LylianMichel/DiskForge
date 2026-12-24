//! Proposed fixture contracts, not actual authentication, filesystem authority,
//! RPC, secrets, database or production server.
use crate::syncforge::sync_contract::{Digest, Identifier, RelativeName, MAX_SAFE_INTEGER};
use std::collections::{BTreeMap, BTreeSet};

pub const CONTRACT_VERSION: u16 = 1;
pub const MAX_FIXTURE_ROWS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    InvalidId,
    InvalidName,
    Limit,
    InvalidCatalog,
    Offline,
    Scope,
    StaleRevision,
    RevokedOrExpired,
}

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
        pub struct $name(Identifier);

        impl $name {
            pub fn new(value: &str) -> Result<Self, Refusal> {
                Identifier::new(value)
                    .map(Self)
                    .map_err(|_| Refusal::InvalidId)
            }

            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }
    };
}

id_type!(AccountId);
id_type!(VolumeId);
id_type!(FolderId);
id_type!(FileId);
id_type!(BlobId);
id_type!(VersionId);

// Fixture label only, never a path for storage or OS resolution.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct DisplayName(String);
impl DisplayName {
    pub fn new(value: &str) -> Result<Self, Refusal> {
        if value.starts_with('.')
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || RelativeName::new(&[value]).is_err()
        {
            return Err(Refusal::InvalidName);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn key(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderMeta {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub owner: AccountId,
    pub label: DisplayName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileMeta {
    pub id: FileId,
    pub folder: FolderId,
    pub blob: BlobId,
    pub current_version: VersionId,
    pub label: DisplayName,
    pub size_bytes: Option<u64>,
    pub hash_label: Option<Digest>,
}

// Catalog-internal fixture grants. Request input never creates a grant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureGrant {
    pub account: AccountId,
    pub folder: FolderId,
    pub revision: u64,
    pub expires_tick: u64,
    pub revoked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetadataRequest {
    pub account: AccountId,
    pub volume: VolumeId,
    pub folder: FolderId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    Offline,
    ReadyFixture,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetadataPage {
    pub entries: Vec<FileMeta>,
    pub complete_fixture: bool,
}

pub struct FixtureCatalog {
    volume: VolumeId,
    revision: u64,
    accounts: BTreeSet<AccountId>,
    folders: BTreeMap<FolderId, FolderMeta>,
    files: BTreeMap<FileId, FileMeta>,
    grants: BTreeMap<(AccountId, FolderId), FixtureGrant>,
}

impl FixtureCatalog {
    pub fn new(
        volume: VolumeId,
        revision: u64,
        accounts: Vec<AccountId>,
        folders: Vec<FolderMeta>,
        files: Vec<FileMeta>,
        grants: Vec<FixtureGrant>,
    ) -> Result<Self, Refusal> {
        if revision == 0
            || revision > MAX_SAFE_INTEGER
            || [accounts.len(), folders.len(), files.len(), grants.len()]
                .into_iter()
                .any(|n| n > MAX_FIXTURE_ROWS)
        {
            return Err(Refusal::Limit);
        }
        let account_count = accounts.len();
        let accounts: BTreeSet<_> = accounts.into_iter().collect();
        if accounts.is_empty() || accounts.len() != account_count {
            return Err(Refusal::InvalidCatalog);
        }
        let mut folder_map = BTreeMap::new();
        let mut names = BTreeSet::new();
        for folder in folders {
            if !accounts.contains(&folder.owner)
                || !names.insert((folder.parent.clone(), folder.label.key()))
                || folder_map.insert(folder.id.clone(), folder).is_some()
            {
                return Err(Refusal::InvalidCatalog);
            }
        }
        // Every parent reference stays inside the same fixture owner tree;
        // reject cycles rather than traversing a potentially malformed graph.
        for folder in folder_map.values() {
            let mut seen = BTreeSet::new();
            seen.insert(folder.id.clone());
            let mut cursor = folder.parent.as_ref();
            while let Some(parent_id) = cursor {
                let parent = folder_map.get(parent_id).ok_or(Refusal::InvalidCatalog)?;
                if parent.owner != folder.owner || !seen.insert(parent_id.clone()) {
                    return Err(Refusal::InvalidCatalog);
                }
                cursor = parent.parent.as_ref();
            }
        }
        let mut file_map = BTreeMap::new();
        let mut versions = BTreeSet::new();
        let mut blobs = BTreeSet::new();
        for file in files {
            if !folder_map.contains_key(&file.folder)
                || file.size_bytes.is_some_and(|size| size > MAX_SAFE_INTEGER)
                || file.hash_label.is_some() && file.size_bytes.is_none()
                || !names.insert((Some(file.folder.clone()), file.label.key()))
                || !versions.insert(file.current_version.clone())
                || !blobs.insert(file.blob.clone())
                || file_map.insert(file.id.clone(), file).is_some()
            {
                return Err(Refusal::InvalidCatalog);
            }
        }
        let mut grant_map = BTreeMap::new();
        for grant in grants {
            if !accounts.contains(&grant.account)
                || !folder_map.contains_key(&grant.folder)
                || grant.revision != revision
                || grant.expires_tick == 0
                || grant.expires_tick > MAX_SAFE_INTEGER
                || grant_map
                    .insert((grant.account.clone(), grant.folder.clone()), grant)
                    .is_some()
            {
                return Err(Refusal::InvalidCatalog);
            }
        }
        Ok(Self {
            volume,
            revision,
            accounts,
            folders: folder_map,
            files: file_map,
            grants: grant_map,
        })
    }

    // Only metadata for an exact explicitly granted fixture folder.
    // Passing this method never authorizes a file read, upload or OS action.
    pub fn list_fixture(
        &self,
        request: &MetadataRequest,
        availability: Availability,
        tick: u64,
    ) -> Result<MetadataPage, Refusal> {
        if availability != Availability::ReadyFixture {
            return Err(Refusal::Offline);
        }
        if request.volume != self.volume
            || !self.accounts.contains(&request.account)
            || !self.folders.contains_key(&request.folder)
        {
            return Err(Refusal::Scope);
        }
        if request.revision != self.revision {
            return Err(Refusal::StaleRevision);
        }
        let grant = self
            .grants
            .get(&(request.account.clone(), request.folder.clone()))
            .ok_or(Refusal::Scope)?;
        if grant.revoked || tick >= grant.expires_tick {
            return Err(Refusal::RevokedOrExpired);
        }
        Ok(MetadataPage {
            entries: self
                .files
                .values()
                .filter(|file| file.folder == request.folder)
                .cloned()
                .collect(),
            complete_fixture: true,
        })
    }

    pub fn can_activate(&self) -> bool {
        false
    }
}
