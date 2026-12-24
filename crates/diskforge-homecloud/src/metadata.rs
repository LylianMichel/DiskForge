//! SQLite local metadata test adapter. PostgreSQL production migration pending.
//! Not an authorized filesystem, upload API or public network DB.
use diskforge_domain::{
    homecloud::contract::{AccountId, DisplayName, FileId, FolderId},
    syncforge::sync_contract::MAX_SAFE_INTEGER,
};
#[cfg(test)]
use diskforge_domain::{
    homecloud::contract::{BlobId, VersionId},
    syncforge::sync_contract::Digest,
};
use rusqlite::{params, Connection, OptionalExtension};

const MIGRATION: &str = include_str!("../migrations/001_metadata_sqlite.sql");
const MAX_ROWS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataError {
    Refused,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderRow {
    pub id: FolderId,
    pub label: DisplayName,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileRow {
    pub id: FileId,
    pub label: DisplayName,
    pub size_bytes: Option<u64>,
}

pub struct MetadataStore {
    db: Connection,
}

// All mutations are trusted local test seeding, not an externally exposed API.
impl MetadataStore {
    pub(crate) fn isolated() -> Result<Self, MetadataError> {
        Self::from_connection(Connection::open_in_memory().map_err(|_| MetadataError::Unavailable)?)
    }

    fn from_connection(mut db: Connection) -> Result<Self, MetadataError> {
        db.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| MetadataError::Unavailable)?;
        let version: i64 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if version == 0 {
            let tables: i64 = db.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'", [], |row| row.get(0)).map_err(|_| MetadataError::Unavailable)?;
            if tables != 0 {
                return Err(MetadataError::Refused);
            }
            let tx = db.transaction().map_err(|_| MetadataError::Unavailable)?;
            tx.execute_batch(MIGRATION)
                .map_err(|_| MetadataError::Unavailable)?;
            tx.commit().map_err(|_| MetadataError::Unavailable)?;
        } else if version != 1 {
            return Err(MetadataError::Refused);
        }
        let fk: i64 = db
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if fk != 1 {
            return Err(MetadataError::Unavailable);
        }
        Ok(Self { db })
    }

    #[cfg(test)]
    pub(crate) fn seed_account(&mut self, owner: &AccountId) -> Result<(), MetadataError> {
        self.db
            .execute(
                "INSERT INTO metadata_accounts(id) VALUES (?1)",
                [owner.as_str()],
            )
            .map_err(|_| MetadataError::Refused)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_folder(
        &mut self,
        owner: &AccountId,
        id: &FolderId,
        parent: Option<&FolderId>,
        label: &DisplayName,
    ) -> Result<(), MetadataError> {
        self.db.execute(
            "INSERT INTO folders(id, owner, parent, label, label_key) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id.as_str(), owner.as_str(), parent.map(FolderId::as_str), label.as_str(), label.as_str().to_ascii_lowercase()],
        ).map_err(|_| MetadataError::Refused)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_file(
        &mut self,
        folder: &FolderId,
        id: &FileId,
        label: &DisplayName,
        size_bytes: Option<u64>,
        version: &VersionId,
        blob: &BlobId,
        hash_label: Option<&Digest>,
    ) -> Result<(), MetadataError> {
        if size_bytes.is_some_and(|size| size > MAX_SAFE_INTEGER)
            || hash_label.is_some() && size_bytes.is_none()
        {
            return Err(MetadataError::Refused);
        }
        let tx = self
            .db
            .transaction()
            .map_err(|_| MetadataError::Unavailable)?;
        tx.execute(
            "INSERT INTO files(id, folder, label, label_key, size_bytes) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id.as_str(), folder.as_str(), label.as_str(), label.as_str().to_ascii_lowercase(), size_bytes.map(|size| size as i64)],
        ).map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "INSERT INTO versions(id, file_id, blob_id, hash_label) VALUES (?1, ?2, ?3, ?4)",
            params![
                version.as_str(),
                id.as_str(),
                blob.as_str(),
                hash_label.map(Digest::as_str)
            ],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.commit().map_err(|_| MetadataError::Unavailable)?;
        Ok(())
    }

    // Private SQL boundary. Request adapter must derive owner from valid session
    // and never accept owner IDs from the frontend as authority.
    pub(crate) fn roots(&self, owner: &AccountId) -> Result<Vec<FolderRow>, MetadataError> {
        let mut stmt = self.db.prepare("SELECT id, label FROM folders WHERE owner=?1 AND parent IS NULL ORDER BY id LIMIT 129")
            .map_err(|_| MetadataError::Unavailable)?;
        let mut rows = stmt
            .query([owner.as_str()])
            .map_err(|_| MetadataError::Unavailable)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| MetadataError::Unavailable)? {
            if result.len() >= MAX_ROWS {
                return Err(MetadataError::Refused);
            }
            let raw_id: String = row.get(0).map_err(|_| MetadataError::Unavailable)?;
            let raw_name: String = row.get(1).map_err(|_| MetadataError::Unavailable)?;
            result.push(FolderRow {
                id: FolderId::new(&raw_id).map_err(|_| MetadataError::Unavailable)?,
                label: DisplayName::new(&raw_name).map_err(|_| MetadataError::Unavailable)?,
            });
        }
        Ok(result)
    }

    pub(crate) fn files_owned(
        &self,
        owner: &AccountId,
        folder: &FolderId,
    ) -> Result<Vec<FileRow>, MetadataError> {
        // An empty accessible folder is distinguishable from a refused folder.
        // Foreign and missing folder share one outward refusal.
        let allowed: Option<u8> = self
            .db
            .query_row(
                "SELECT 1 FROM folders WHERE id=?1 AND owner=?2",
                params![folder.as_str(), owner.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| MetadataError::Unavailable)?;
        if allowed.is_none() {
            return Err(MetadataError::Refused);
        }
        let mut stmt = self.db.prepare(
            "SELECT f.id, f.label, f.size_bytes FROM files f INNER JOIN folders d ON d.id=f.folder WHERE f.folder=?1 AND d.owner=?2 ORDER BY f.id LIMIT 129"
        ).map_err(|_| MetadataError::Unavailable)?;
        let mut rows = stmt
            .query(params![folder.as_str(), owner.as_str()])
            .map_err(|_| MetadataError::Unavailable)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| MetadataError::Unavailable)? {
            if result.len() >= MAX_ROWS {
                return Err(MetadataError::Refused);
            }
            let raw_id: String = row.get(0).map_err(|_| MetadataError::Unavailable)?;
            let raw_name: String = row.get(1).map_err(|_| MetadataError::Unavailable)?;
            let raw_size: Option<i64> = row.get(2).map_err(|_| MetadataError::Unavailable)?;
            let size_bytes = raw_size
                .map(u64::try_from)
                .transpose()
                .map_err(|_| MetadataError::Unavailable)?;
            if size_bytes.is_some_and(|size| size > MAX_SAFE_INTEGER) {
                return Err(MetadataError::Unavailable);
            }
            result.push(FileRow {
                id: FileId::new(&raw_id).map_err(|_| MetadataError::Unavailable)?,
                label: DisplayName::new(&raw_name).map_err(|_| MetadataError::Unavailable)?,
                size_bytes,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct TempFixture(PathBuf);
    impl TempFixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "diskforge-homecloud-meta-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn connect(&self) -> Connection {
            Connection::open(self.0.join("fixture.sqlite3")).unwrap()
        }
    }
    impl Drop for TempFixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("fixture.sqlite3"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    fn seed(store: &mut MetadataStore) -> (AccountId, AccountId, FolderId, FolderId) {
        let a = AccountId::new("fixture-a").unwrap();
        let b = AccountId::new("fixture-b").unwrap();
        let folder_a = FolderId::new("fixture-folder-a").unwrap();
        let folder_b = FolderId::new("fixture-folder-b").unwrap();
        store.seed_account(&a).unwrap();
        store.seed_account(&b).unwrap();
        store
            .seed_folder(&a, &folder_a, None, &DisplayName::new("fixture-A").unwrap())
            .unwrap();
        store
            .seed_folder(&b, &folder_b, None, &DisplayName::new("fixture-B").unwrap())
            .unwrap();
        (a, b, folder_a, folder_b)
    }

    #[test]
    fn versioned_metadata_survives_isolated_reopen_and_preserves_unknown_size() {
        let fixture = TempFixture::new();
        let (a, b, fa, fb);
        {
            let mut store = MetadataStore::from_connection(fixture.connect()).unwrap();
            (a, b, fa, fb) = seed(&mut store);
            store
                .seed_file(
                    &fa,
                    &FileId::new("fixture-file").unwrap(),
                    &DisplayName::new("test.txt").unwrap(),
                    None,
                    &VersionId::new("fixture-v1").unwrap(),
                    &BlobId::new("fixture-blob").unwrap(),
                    None,
                )
                .unwrap();
            assert_eq!(store.files_owned(&a, &fa).unwrap()[0].size_bytes, None);
        }
        let store = MetadataStore::from_connection(fixture.connect()).unwrap();
        assert_eq!(store.roots(&a).unwrap()[0].id, fa);
        assert_eq!(store.roots(&b).unwrap()[0].id, fb);
        assert_eq!(store.files_owned(&b, &fb).unwrap(), Vec::<FileRow>::new());
        assert_eq!(
            store.files_owned(&a, &fa).unwrap()[0].label.as_str(),
            "test.txt"
        );
        assert_eq!(store.files_owned(&b, &fa), Err(MetadataError::Refused));
    }

    #[test]
    fn foreign_parent_and_atomic_version_collision_are_refused() {
        let mut store = MetadataStore::isolated().unwrap();
        let (a, b, fa, fb) = seed(&mut store);
        assert_eq!(
            store.seed_folder(
                &a,
                &FolderId::new("foreign-child").unwrap(),
                Some(&fb),
                &DisplayName::new("foreign").unwrap()
            ),
            Err(MetadataError::Refused)
        );
        assert_eq!(store.roots(&b).unwrap().len(), 1);
        let version = VersionId::new("same-version").unwrap();
        let blob = BlobId::new("same-blob").unwrap();
        store
            .seed_file(
                &fa,
                &FileId::new("existing").unwrap(),
                &DisplayName::new("existing.txt").unwrap(),
                Some(0),
                &version,
                &blob,
                None,
            )
            .unwrap();
        assert_eq!(
            store.seed_file(
                &fa,
                &FileId::new("rolled-back").unwrap(),
                &DisplayName::new("new.txt").unwrap(),
                Some(1),
                &version,
                &blob,
                None
            ),
            Err(MetadataError::Refused)
        );
        let files = store.files_owned(&a, &fa).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].size_bytes, Some(0));
    }

    #[test]
    fn unknown_schema_and_unversioned_nonempty_database_are_refused() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA user_version=9").unwrap();
        assert!(matches!(
            MetadataStore::from_connection(db),
            Err(MetadataError::Refused)
        ));
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE unrelated(a INTEGER)")
            .unwrap();
        assert!(matches!(
            MetadataStore::from_connection(db),
            Err(MetadataError::Refused)
        ));
    }
}
