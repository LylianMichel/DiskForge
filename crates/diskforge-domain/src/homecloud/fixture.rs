//! Named metadata fixture for two separate accounts. No real user or data.
use super::contract::*;

pub struct DemoFixture {
    pub volume: VolumeId,
    pub owner_a: AccountId,
    pub owner_b: AccountId,
    pub folder_a: FolderId,
    pub folder_b: FolderId,
    pub accounts: Vec<AccountId>,
    pub folders: Vec<FolderMeta>,
    pub files: Vec<FileMeta>,
    pub grants: Vec<FixtureGrant>,
}

pub fn demo_fixture() -> DemoFixture {
    let volume = VolumeId::new("fixture-volume").unwrap();
    let owner_a = AccountId::new("fixture-a").unwrap();
    let owner_b = AccountId::new("fixture-b").unwrap();
    let folder_a = FolderId::new("fixture-folder-a").unwrap();
    let folder_b = FolderId::new("fixture-folder-b").unwrap();

    let folders = [
        (&owner_a, &folder_a, "fixture-alice"),
        (&owner_b, &folder_b, "fixture-bob"),
    ]
    .into_iter()
    .map(|(owner, id, label)| FolderMeta {
        id: id.clone(),
        parent: None,
        owner: owner.clone(),
        label: DisplayName::new(label).unwrap(),
    })
    .collect();
    let files = [
        (
            &folder_a,
            "fixture-file-a",
            "fixture-blob-a",
            "fixture-version-a",
            "fixture-a.txt",
            Some(3),
        ),
        (
            &folder_b,
            "fixture-file-b",
            "fixture-blob-b",
            "fixture-version-b",
            "fixture-b.txt",
            Some(5),
        ),
    ]
    .into_iter()
    .map(|(folder, id, blob, version, label, size_bytes)| FileMeta {
        id: FileId::new(id).unwrap(),
        folder: folder.clone(),
        blob: BlobId::new(blob).unwrap(),
        current_version: VersionId::new(version).unwrap(),
        label: DisplayName::new(label).unwrap(),
        size_bytes,
        hash_label: None,
    })
    .collect();
    let grants = [(&owner_a, &folder_a), (&owner_b, &folder_b)]
        .into_iter()
        .map(|(account, folder)| FixtureGrant {
            account: account.clone(),
            folder: folder.clone(),
            revision: 1,
            expires_tick: 10,
            revoked: false,
        })
        .collect();

    DemoFixture {
        volume,
        owner_a: owner_a.clone(),
        owner_b: owner_b.clone(),
        folder_a,
        folder_b,
        accounts: vec![owner_a, owner_b],
        folders,
        files,
        grants,
    }
}

impl DemoFixture {
    pub fn catalog(&self) -> Result<FixtureCatalog, Refusal> {
        FixtureCatalog::new(
            self.volume.clone(),
            1,
            self.accounts.clone(),
            self.folders.clone(),
            self.files.clone(),
            self.grants.clone(),
        )
    }

    pub fn request_a(&self) -> MetadataRequest {
        MetadataRequest {
            account: self.owner_a.clone(),
            volume: self.volume.clone(),
            folder: self.folder_a.clone(),
            revision: 1,
        }
    }
}
