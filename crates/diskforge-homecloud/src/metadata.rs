//! SQLite local metadata test adapter. PostgreSQL production migration pending.
//! Not an authorized filesystem, upload API or public network DB.
use crate::storage_limits::{MAX_ACCOUNT_BYTES, MAX_BLOB_BYTES, MAX_GLOBAL_BYTES, MAX_UPLOAD_ROWS};
#[cfg(test)]
use diskforge_domain::{homecloud::contract::VersionId, syncforge::sync_contract::Digest};
use diskforge_domain::{
    homecloud::contract::{AccountId, BlobId, DisplayName, FileId, FolderId},
    syncforge::sync_contract::MAX_SAFE_INTEGER,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

const MIGRATION: &str = include_str!("../migrations/001_metadata_sqlite.sql");
const QUOTA_MIGRATION: &str = include_str!("../migrations/002_upload_quota_sqlite.sql");
const ORG_MIGRATION: &str = include_str!("../migrations/003_organization_sqlite.sql");
mod catalog;
mod lifecycle;
pub use lifecycle::{TrashObservation, VersionObservation};
const LIFECYCLE_MIGRATION: &str = include_str!("../migrations/004_versions_trash_sqlite.sql");
mod organization;
pub use catalog::{CatalogItem, CatalogPage, CatalogRef, CatalogRequest};
pub use organization::{FileObservation, FolderObservation, OrganizationError};
const MAX_ROWS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataError {
    Refused,
    Quota,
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
        } else if !(1..=4).contains(&version) {
            return Err(MetadataError::Refused);
        }
        if version <= 1 {
            let tx = db.transaction().map_err(|_| MetadataError::Unavailable)?;
            tx.execute_batch(QUOTA_MIGRATION)
                .map_err(|_| MetadataError::Unavailable)?;
            tx.commit().map_err(|_| MetadataError::Unavailable)?;
        }
        if version <= 2 {
            let tx = db.transaction().map_err(|_| MetadataError::Unavailable)?;
            tx.execute_batch(ORG_MIGRATION)
                .map_err(|_| MetadataError::Unavailable)?;
            tx.commit().map_err(|_| MetadataError::Unavailable)?;
        }
        if version <= 3 {
            let tx = db.transaction().map_err(|_| MetadataError::Unavailable)?;
            tx.execute_batch(LIFECYCLE_MIGRATION)
                .map_err(|_| MetadataError::Unavailable)?;
            tx.commit().map_err(|_| MetadataError::Unavailable)?;
        }
        let fk: i64 = db
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if fk != 1 {
            return Err(MetadataError::Unavailable);
        }
        Ok(Self { db })
    }

    /// Private server database only. Existing fixture schemas are not credentials.
    #[cfg(target_os = "linux")]
    pub(crate) fn from_durable_connection(
        mut db: Connection,
        initialize: bool,
    ) -> Result<Self, MetadataError> {
        const CREDENTIALS: &str = include_str!("../migrations/005_durable_credentials_sqlite.sql");
        fn signature(
            db: &Connection,
        ) -> Result<Vec<(String, String, String, Option<String>)>, MetadataError> {
            let mut query = db
                .prepare("SELECT type,name,tbl_name,sql FROM sqlite_master ORDER BY type,name")
                .map_err(|_| MetadataError::Unavailable)?;
            let rows = query
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|_| MetadataError::Unavailable)?;
            let mut result = Vec::new();
            for row in rows {
                if result.len() >= 128 {
                    return Err(MetadataError::Refused);
                }
                result.push(row.map_err(|_| MetadataError::Refused)?);
            }
            Ok(result)
        }
        let apply = |conn: &mut Connection, fresh: bool| -> Result<(), MetadataError> {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| MetadataError::Unavailable)?;
            if fresh {
                for migration in [
                    MIGRATION,
                    QUOTA_MIGRATION,
                    ORG_MIGRATION,
                    LIFECYCLE_MIGRATION,
                ] {
                    tx.execute_batch(migration)
                        .map_err(|_| MetadataError::Refused)?;
                }
            }
            tx.execute_batch(CREDENTIALS)
                .map_err(|_| MetadataError::Refused)?;
            tx.commit().map_err(|_| MetadataError::Unavailable)
        };
        db.pragma_update(None, "trusted_schema", "OFF")
            .map_err(|_| MetadataError::Unavailable)?;
        db.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| MetadataError::Unavailable)?;
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(|_| MetadataError::Unavailable)?;
        db.busy_timeout(std::time::Duration::from_secs(2))
            .map_err(|_| MetadataError::Unavailable)?;
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        let v4 = Self::isolated()?;
        let mut v5 = Connection::open_in_memory().map_err(|_| MetadataError::Unavailable)?;
        apply(&mut v5, true)?;
        match (initialize, version) {
            (true, 0) if signature(&db)?.is_empty() => apply(&mut db, true)?,
            (false, 4) if signature(&db)? == signature(&v4.db)? => {
                let integrity: String = db
                    .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
                    .map_err(|_| MetadataError::Refused)?;
                let invalid_fk: Option<i64> = db
                    .query_row("SELECT 1 FROM pragma_foreign_key_check LIMIT 1", [], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(|_| MetadataError::Refused)?;
                if integrity != "ok" || invalid_fk.is_some() {
                    return Err(MetadataError::Refused);
                }

                let accounts: i64 = db
                    .query_row("SELECT count(*) FROM metadata_accounts", [], |r| r.get(0))
                    .map_err(|_| MetadataError::Unavailable)?;
                if accounts != 0 {
                    return Err(MetadataError::Refused);
                }
                apply(&mut db, false)?;
            }
            (false, 5) => (),
            _ => return Err(MetadataError::Refused),
        }
        if signature(&db)? != signature(&v5)? {
            return Err(MetadataError::Refused);
        }
        let check: String = db
            .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        let fk: Option<i64> = db
            .query_row("SELECT 1 FROM pragma_foreign_key_check LIMIT 1", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|_| MetadataError::Unavailable)?;
        let fk_enabled: i64 = db
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if check != "ok" || fk.is_some() || fk_enabled != 1 {
            return Err(MetadataError::Refused);
        }
        let mismatched:i64 = db.query_row(
            "SELECT count(*) FROM metadata_accounts a LEFT JOIN account_credentials c ON c.owner=a.id LEFT JOIN account_quotas q ON q.owner=a.id WHERE c.owner IS NULL OR q.owner IS NULL OR NOT EXISTS(SELECT 1 FROM folders f WHERE f.owner=a.id AND f.parent IS NULL)",
            [],|r|r.get(0)).map_err(|_| MetadataError::Unavailable)?;
        let accounts: i64 = db
            .query_row("SELECT count(*) FROM account_credentials", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if mismatched != 0 || !(0..=64).contains(&accounts) {
            return Err(MetadataError::Refused);
        }
        {
            let mut stmt = db
                .prepare("SELECT owner,password_hash FROM account_credentials LIMIT 65")
                .map_err(|_| MetadataError::Unavailable)?;
            let mut rows = stmt.query([]).map_err(|_| MetadataError::Unavailable)?;
            while let Some(row) = rows.next().map_err(|_| MetadataError::Unavailable)? {
                let owner: String = row.get(0).map_err(|_| MetadataError::Refused)?;
                let phc = zeroize::Zeroizing::new(
                    row.get::<_, String>(1)
                        .map_err(|_| MetadataError::Refused)?,
                );
                AccountId::new(&owner).map_err(|_| MetadataError::Refused)?;
                crate::accounts::validate_persisted_hash(&phc)
                    .map_err(|_| MetadataError::Refused)?;
            }
        }
        // Do not change journal mode until the schema and credentials have passed validation.
        let journal: String = db
            .query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if journal.to_ascii_lowercase() != "delete" {
            return Err(MetadataError::Unavailable);
        }
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(|_| MetadataError::Unavailable)?;
        Ok(Self { db })
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn credential(
        &self,
        owner: &AccountId,
    ) -> Result<Option<zeroize::Zeroizing<String>>, MetadataError> {
        let hash: Option<String> = self
            .db
            .query_row(
                "SELECT password_hash FROM account_credentials WHERE owner=?1",
                [owner.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| MetadataError::Unavailable)?;
        Ok(hash.map(zeroize::Zeroizing::new))
    }

    // Only the trusted durable maintenance boundary invokes this transaction.
    #[cfg(target_os = "linux")]
    pub(crate) fn provision_durable_account(
        &mut self,
        owner: &AccountId,
        root: &FolderId,
        label: &DisplayName,
        phc: &str,
        quota: u64,
    ) -> Result<(), MetadataError> {
        if quota > MAX_ACCOUNT_BYTES || quota == 0 {
            return Err(MetadataError::Quota);
        }
        crate::accounts::validate_persisted_hash(phc).map_err(|_| MetadataError::Refused)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| MetadataError::Unavailable)?;
        let n: i64 = tx
            .query_row("SELECT count(*) FROM account_credentials", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if !(0..64).contains(&n) {
            return Err(MetadataError::Refused);
        }
        tx.execute(
            "INSERT INTO metadata_accounts(id) VALUES (?1)",
            [owner.as_str()],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "INSERT INTO account_credentials(owner,password_hash) VALUES(?1,?2)",
            params![owner.as_str(), phc],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "INSERT INTO account_quotas(owner,limit_bytes) VALUES(?1,?2)",
            params![owner.as_str(), quota as i64],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "INSERT INTO folders(id,owner,parent,label,label_key) VALUES(?1,?2,NULL,?3,?4)",
            params![
                root.as_str(),
                owner.as_str(),
                label.as_str(),
                label.as_str().to_ascii_lowercase()
            ],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.commit().map_err(|_| MetadataError::Unavailable)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn reservation_count(&self) -> Result<u64, MetadataError> {
        let n: i64 = self
            .db
            .query_row(
                "SELECT count(*) FROM uploads WHERE state='reserved'",
                [],
                |r| r.get(0),
            )
            .map_err(|_| MetadataError::Unavailable)?;
        u64::try_from(n).map_err(|_| MetadataError::Refused)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn backup_accounts(&self) -> Result<Vec<AccountId>, MetadataError> {
        let mut stmt = self
            .db
            .prepare("SELECT id FROM metadata_accounts ORDER BY id LIMIT 65")
            .map_err(|_| MetadataError::Refused)?;
        let mut rows = stmt.query([]).map_err(|_| MetadataError::Refused)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
            if result.len() >= 64 {
                return Err(MetadataError::Refused);
            }
            let raw: String = row.get(0).map_err(|_| MetadataError::Refused)?;
            result.push(AccountId::new(&raw).map_err(|_| MetadataError::Refused)?);
        }
        Ok(result)
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn backup_inventory(&self) -> Result<Vec<crate::backup::BlobRecord>, MetadataError> {
        use diskforge_domain::syncforge::sync_contract::Digest;
        let integrity: String = self
            .db
            .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if integrity != "ok" {
            return Err(MetadataError::Refused);
        }
        let fk: Option<i64> = self
            .db
            .query_row("SELECT 1 FROM pragma_foreign_key_check LIMIT 1", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|_| MetadataError::Unavailable)?;
        if fk.is_some() {
            return Err(MetadataError::Refused);
        }
        let bad:i64=self.db.query_row("SELECT count(*) FROM files f LEFT JOIN versions v ON v.id=f.current_version AND v.file_id=f.id WHERE v.id IS NULL OR v.size_bytes IS NULL OR v.size_bytes<>f.size_bytes OR f.size_bytes IS NULL",[],|r|r.get(0)).map_err(|_|MetadataError::Unavailable)?;
        if bad != 0 {
            return Err(MetadataError::Refused);
        }
        let count: i64 = self
            .db
            .query_row("SELECT count(*) FROM uploads", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if !(0..=MAX_UPLOAD_ROWS).contains(&count) {
            return Err(MetadataError::Refused);
        }
        let versions: i64 = self
            .db
            .query_row("SELECT count(*) FROM versions", [], |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if count != versions {
            return Err(MetadataError::Refused);
        }
        let mut stmt=self.db.prepare("SELECT u.blob_id,u.expected_bytes,v.hash_label FROM uploads u JOIN versions v ON v.blob_id=u.blob_id JOIN files f ON f.id=v.file_id JOIN folders d ON d.id=f.folder WHERE u.state='committed' AND u.owner=d.owner AND u.folder=f.folder AND u.expected_bytes=v.size_bytes ORDER BY u.blob_id").map_err(|_|MetadataError::Unavailable)?;
        let mut rows = stmt.query([]).map_err(|_| MetadataError::Unavailable)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| MetadataError::Unavailable)? {
            let raw: String = row.get(0).map_err(|_| MetadataError::Unavailable)?;
            let bytes: i64 = row.get(1).map_err(|_| MetadataError::Unavailable)?;
            let hash: String = row.get(2).map_err(|_| MetadataError::Unavailable)?;
            let size = u64::try_from(bytes).map_err(|_| MetadataError::Refused)?;
            if size > MAX_BLOB_BYTES
                || raw.len() != 32
                || !raw
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                return Err(MetadataError::Refused);
            }
            result.push(crate::backup::BlobRecord {
                id: BlobId::new(&raw).map_err(|_| MetadataError::Refused)?,
                size,
                hash: Digest::new(&hash).map_err(|_| MetadataError::Refused)?,
            });
        }
        if result.len() != count as usize {
            return Err(MetadataError::Refused);
        }
        let over:i64=self.db.query_row("SELECT count(*) FROM account_quotas q WHERE q.limit_bytes < (SELECT coalesce(sum(expected_bytes),0) FROM uploads u WHERE u.owner=q.owner)",[],|r|r.get(0)).map_err(|_|MetadataError::Unavailable)?;
        if over != 0 || result.iter().map(|r| r.size).sum::<u64>() > MAX_GLOBAL_BYTES {
            return Err(MetadataError::Refused);
        }
        Ok(result)
    }

    /// Logical projection of a validated v5 server database into a *new*
    /// in-memory v4 metadata schema. Do not copy, serialize, VACUUM, attach or
    /// redact the server database: even deleted pages may hold credentials.
    /// The fixed column allowlist excludes the credential table entirely.
    #[cfg(target_os = "linux")]
    pub(crate) fn credential_free_backup_projection(&mut self) -> Result<Vec<u8>, MetadataError> {
        use rusqlite::{params_from_iter, types::Value};
        const MAX_FOLDERS: usize = 4096;
        const MAX_FIELD_BYTES: usize = 512;

        fn copy_rows(
            source: &Connection,
            target: &Connection,
            select: &str,
            insert: &str,
            maximum: usize,
        ) -> Result<usize, MetadataError> {
            // Call sites below are fixed SQL literals, never supplied by a
            // client, table contents or archive.
            let mut query = source.prepare(select).map_err(|_| MetadataError::Refused)?;
            let columns = query.column_count();
            let mut rows = query.query([]).map_err(|_| MetadataError::Refused)?;
            let mut count = 0usize;
            while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
                count = count.checked_add(1).ok_or(MetadataError::Refused)?;
                if count > maximum {
                    return Err(MetadataError::Refused);
                }
                let mut values = Vec::with_capacity(columns);
                for index in 0..columns {
                    let value: Value = row.get(index).map_err(|_| MetadataError::Refused)?;
                    match &value {
                        Value::Text(text) if text.len() <= MAX_FIELD_BYTES => (),
                        Value::Integer(_) | Value::Null => (),
                        _ => return Err(MetadataError::Refused),
                    }
                    values.push(value);
                }
                if target
                    .execute(insert, params_from_iter(values))
                    .map_err(|_| MetadataError::Refused)?
                    != 1
                {
                    return Err(MetadataError::Refused);
                }
            }
            Ok(count)
        }

        let version: i64 = self
            .db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| MetadataError::Refused)?;
        if version != 5 {
            return Err(MetadataError::Refused);
        }
        let pages: i64 = self
            .db
            .pragma_query_value(None, "page_count", |r| r.get(0))
            .map_err(|_| MetadataError::Refused)?;
        let size: i64 = self
            .db
            .pragma_query_value(None, "page_size", |r| r.get(0))
            .map_err(|_| MetadataError::Refused)?;
        if pages <= 0
            || size <= 0
            || pages
                .checked_mul(size)
                .is_none_or(|n| n > crate::backup::MAX_DATABASE_BYTES as i64)
        {
            return Err(MetadataError::Refused);
        }
        // The direct service holds its exclusive durable lease; nevertheless
        // read all selected rows from one SQLite transaction. Refuse any
        // pending reservation or inconsistent committed version inventory.
        let expected = self.backup_inventory()?;
        let accounts = self.backup_accounts()?;
        let source = self
            .db
            .transaction()
            .map_err(|_| MetadataError::Unavailable)?;
        let mut projected = Self::isolated()?;
        {
            let tx = projected
                .db
                .transaction()
                .map_err(|_| MetadataError::Unavailable)?;
            // Folders may have children lexically before parents; files and
            // versions refer to one another. Keep foreign_keys ON and require
            // deferred constraints to pass at commit.
            tx.pragma_update(None, "defer_foreign_keys", "ON")
                .map_err(|_| MetadataError::Refused)?;
            let account_count = copy_rows(
                &source,
                &tx,
                "SELECT id FROM metadata_accounts ORDER BY id",
                "INSERT INTO metadata_accounts(id) VALUES(?1)",
                64,
            )?;
            // The account INSERT trigger creates catalog revision rows.
            if copy_rows(
                &source,
                &tx,
                "SELECT owner,limit_bytes FROM account_quotas ORDER BY owner",
                "INSERT INTO account_quotas(owner,limit_bytes) VALUES(?1,?2)",
                64,
            )? != account_count
            {
                return Err(MetadataError::Refused);
            }
            copy_rows(&source, &tx,
                "SELECT id,owner,parent,label,label_key,revision FROM folders ORDER BY id",
                "INSERT INTO folders(id,owner,parent,label,label_key,revision) VALUES(?1,?2,?3,?4,?5,?6)", MAX_FOLDERS)?;
            copy_rows(&source, &tx,
                "SELECT id,folder,label,label_key,size_bytes,revision,trashed,current_version FROM files ORDER BY id",
                "INSERT INTO files(id,folder,label,label_key,size_bytes,revision,trashed,current_version) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)", MAX_UPLOAD_ROWS as usize)?;
            copy_rows(&source, &tx,
                "SELECT id,file_id,blob_id,hash_label,size_bytes,ordinal FROM versions ORDER BY id",
                "INSERT INTO versions(id,file_id,blob_id,hash_label,size_bytes,ordinal) VALUES(?1,?2,?3,?4,?5,?6)", MAX_UPLOAD_ROWS as usize)?;
            copy_rows(&source, &tx,
                "SELECT blob_id,owner,folder,expected_bytes,state FROM uploads ORDER BY blob_id",
                "INSERT INTO uploads(blob_id,owner,folder,expected_bytes,state) VALUES(?1,?2,?3,?4,?5)", MAX_UPLOAD_ROWS as usize)?;
            if copy_rows(
                &source,
                &tx,
                "SELECT owner,revision FROM catalog_revisions ORDER BY owner",
                "UPDATE catalog_revisions SET revision=?2 WHERE owner=?1",
                64,
            )? != account_count
            {
                return Err(MetadataError::Refused);
            }
            tx.commit().map_err(|_| MetadataError::Refused)?;
        }
        // Check the fresh database according to the same backup constraints,
        // and reconfirm that the source inventory/account set did not change.
        if projected.backup_accounts()? != accounts || projected.backup_inventory()? != expected {
            return Err(MetadataError::Refused);
        }
        source.commit().map_err(|_| MetadataError::Unavailable)?;
        if self.backup_accounts()? != accounts || self.backup_inventory()? != expected {
            return Err(MetadataError::Refused);
        }
        projected.backup_db_bytes()
    }

    /// Additional semantic checks for a v5-derived recovery projection.
    /// Invoked only after reconstruction in the trusted v4 schema; never
    /// execute DDL, paths or instructions from a supplied archive.
    #[cfg(target_os = "linux")]
    pub(crate) fn validate_credential_free_projection(&self) -> Result<(), MetadataError> {
        use diskforge_domain::homecloud::contract::VersionId;
        self.backup_inventory()?;
        let accounts = self.backup_accounts()?;
        let mismatched: i64 = self.db.query_row(
            "SELECT count(*) FROM metadata_accounts a LEFT JOIN account_quotas q ON q.owner=a.id LEFT JOIN catalog_revisions c ON c.owner=a.id WHERE q.owner IS NULL OR q.limit_bytes<=0 OR c.owner IS NULL OR NOT EXISTS(SELECT 1 FROM folders f WHERE f.owner=a.id AND f.parent IS NULL)",
            [], |r|r.get(0)
        ).map_err(|_| MetadataError::Refused)?;
        if mismatched != 0 || accounts.len() > 64 {
            return Err(MetadataError::Refused);
        }
        let mut query = self.db.prepare("SELECT id,owner,parent,label,label_key,revision FROM folders ORDER BY id LIMIT 4097")
            .map_err(|_| MetadataError::Refused)?;
        let mut rows = query.query([]).map_err(|_| MetadataError::Refused)?;
        let mut folders = 0usize;
        while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
            folders += 1;
            if folders > 4096 {
                return Err(MetadataError::Refused);
            }
            let id = FolderId::new(
                &row.get::<_, String>(0)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
            let owner = AccountId::new(
                &row.get::<_, String>(1)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
            let parent = row
                .get::<_, Option<String>>(2)
                .map_err(|_| MetadataError::Refused)?
                .map(|s| FolderId::new(&s))
                .transpose()
                .map_err(|_| MetadataError::Refused)?;
            let label = DisplayName::new(
                &row.get::<_, String>(3)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
            let key: String = row.get(4).map_err(|_| MetadataError::Refused)?;
            if key != label.as_str().to_ascii_lowercase() {
                return Err(MetadataError::Refused);
            }
            organization::revision(row.get(5).map_err(|_| MetadataError::Refused)?)
                .map_err(|_| MetadataError::Refused)?;
            organization::confirm_parent(&self.db, &owner, parent.as_ref(), Some(&id))
                .map_err(|_| MetadataError::Refused)?;
        }
        let mut query = self
            .db
            .prepare("SELECT id,label,label_key,revision,trashed FROM files ORDER BY id")
            .map_err(|_| MetadataError::Refused)?;
        let mut rows = query.query([]).map_err(|_| MetadataError::Refused)?;
        while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
            let id = FileId::new(
                &row.get::<_, String>(0)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
            let label = DisplayName::new(
                &row.get::<_, String>(1)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
            let key: String = row.get(2).map_err(|_| MetadataError::Refused)?;
            let trashed: i64 = row.get(4).map_err(|_| MetadataError::Refused)?;
            let expected_key = match trashed {
                0 => label.as_str().to_ascii_lowercase(),
                // Logical trash uses a distinct tombstone outside DisplayName
                // alphabet; require the exact canonical key for this file ID.
                1 => format!("@trash-{}", id.as_str()),
                _ => return Err(MetadataError::Refused),
            };
            if key != expected_key {
                return Err(MetadataError::Refused);
            }
            organization::revision(row.get(3).map_err(|_| MetadataError::Refused)?)
                .map_err(|_| MetadataError::Refused)?;
        }
        let mut query = self
            .db
            .prepare("SELECT id FROM versions ORDER BY id")
            .map_err(|_| MetadataError::Refused)?;
        let mut rows = query.query([]).map_err(|_| MetadataError::Refused)?;
        while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
            VersionId::new(
                &row.get::<_, String>(0)
                    .map_err(|_| MetadataError::Refused)?,
            )
            .map_err(|_| MetadataError::Refused)?;
        }
        let invalid_ordinals: i64 = self.db.query_row(
            "SELECT count(*) FROM (SELECT file_id FROM versions GROUP BY file_id HAVING min(ordinal)<>1 OR max(ordinal)<>count(*))",
            [], |r|r.get(0)
        ).map_err(|_| MetadataError::Refused)?;
        if invalid_ordinals != 0 {
            return Err(MetadataError::Refused);
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn backup_db_bytes(&mut self) -> Result<Vec<u8>, MetadataError> {
        // This legacy fixture format cannot carry private credential material.
        let version: i64 = self
            .db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if version != 4 {
            return Err(MetadataError::Refused);
        }
        let pages: i64 = self
            .db
            .pragma_query_value(None, "page_count", |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        let size: i64 = self
            .db
            .pragma_query_value(None, "page_size", |r| r.get(0))
            .map_err(|_| MetadataError::Unavailable)?;
        if pages <= 0
            || size <= 0
            || pages
                .checked_mul(size)
                .is_none_or(|n| n > crate::backup::MAX_DATABASE_BYTES as i64)
        {
            return Err(MetadataError::Refused);
        }
        let data = self
            .db
            .serialize(rusqlite::MAIN_DB)
            .map_err(|_| MetadataError::Unavailable)?;
        if data.len() > crate::backup::MAX_DATABASE_BYTES {
            return Err(MetadataError::Refused);
        }
        Ok(data.to_vec())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn from_backup_bytes(bytes: &[u8]) -> Result<Self, MetadataError> {
        if bytes.is_empty() || bytes.len() > crate::backup::MAX_DATABASE_BYTES {
            return Err(MetadataError::Refused);
        }
        let mut db = Connection::open_in_memory().map_err(|_| MetadataError::Unavailable)?;
        db.deserialize_read_exact(rusqlite::MAIN_DB, bytes, bytes.len(), false)
            .map_err(|_| MetadataError::Refused)?;
        db.pragma_update(None, "trusted_schema", "OFF")
            .map_err(|_| MetadataError::Refused)?;
        db.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| MetadataError::Refused)?;
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| MetadataError::Refused)?;
        if version != 4 {
            return Err(MetadataError::Refused);
        }
        // Exact schema including all triggers/indexes compared before business SQL.
        // Never run migration or DDL from the snapshot.
        fn signature(
            db: &Connection,
        ) -> Result<Vec<(String, String, String, Option<String>)>, MetadataError> {
            let mut stmt = db
                .prepare("SELECT type,name,tbl_name,sql FROM sqlite_master ORDER BY type,name")
                .map_err(|_| MetadataError::Refused)?;
            let mut rows = stmt.query([]).map_err(|_| MetadataError::Refused)?;
            let mut result = Vec::new();
            while let Some(row) = rows.next().map_err(|_| MetadataError::Refused)? {
                if result.len() > 64 {
                    return Err(MetadataError::Refused);
                }
                result.push((
                    row.get(0).map_err(|_| MetadataError::Refused)?,
                    row.get(1).map_err(|_| MetadataError::Refused)?,
                    row.get(2).map_err(|_| MetadataError::Refused)?,
                    row.get(3).map_err(|_| MetadataError::Refused)?,
                ));
            }
            Ok(result)
        }
        let expected = Self::isolated()?;
        if signature(&db)? != signature(&expected.db)? {
            return Err(MetadataError::Refused);
        }
        let result = Self { db };
        result.backup_inventory()?;
        Ok(result)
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
            "INSERT INTO versions(id, file_id, blob_id, hash_label, size_bytes) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                version.as_str(),
                id.as_str(),
                blob.as_str(),
                hash_label.map(Digest::as_str),
                size_bytes.map(|n|n as i64)
            ],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "UPDATE files SET current_version=?1 WHERE id=?2",
            params![version.as_str(), id.as_str()],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.commit().map_err(|_| MetadataError::Unavailable)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_quota(
        &mut self,
        owner: &AccountId,
        limit: u64,
    ) -> Result<(), MetadataError> {
        if limit > MAX_ACCOUNT_BYTES {
            return Err(MetadataError::Quota);
        }
        self.db
            .execute(
                "INSERT INTO account_quotas(owner,limit_bytes) VALUES (?1,?2)",
                params![owner.as_str(), limit as i64],
            )
            .map_err(|_| MetadataError::Refused)?;
        Ok(())
    }

    /// Common owner-scoped quota calculation. A read-only preflight can only
    /// refuse reception early; it is not a reservation or grant. The existing
    /// authoritative call executes this again inside an immediate transaction.
    fn check_upload_capacity(
        db: &Connection,
        owner: &AccountId,
        folder: &FolderId,
        bytes: u64,
    ) -> Result<(), MetadataError> {
        if bytes > MAX_BLOB_BYTES {
            return Err(MetadataError::Quota);
        }
        let limit: Option<i64> = db.query_row("SELECT q.limit_bytes FROM account_quotas q INNER JOIN folders f ON f.owner=q.owner WHERE q.owner=?1 AND f.id=?2", params![owner.as_str(),folder.as_str()], |row| row.get(0)).optional().map_err(|_| MetadataError::Unavailable)?;
        let limit = limit.ok_or(MetadataError::Refused)?;
        let (count, global): (i64, i64) = db
            .query_row(
                "SELECT count(*), coalesce(sum(expected_bytes),0) FROM uploads",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| MetadataError::Unavailable)?;
        let used: i64 = db
            .query_row(
                "SELECT coalesce(sum(expected_bytes),0) FROM uploads WHERE owner=?1",
                [owner.as_str()],
                |row| row.get(0),
            )
            .map_err(|_| MetadataError::Unavailable)?;
        let bytes = bytes as i64;
        if count >= MAX_UPLOAD_ROWS
            || limit < 0
            || limit as u64 > MAX_ACCOUNT_BYTES
            || used < 0
            || global < 0
            || used.checked_add(bytes).is_none_or(|next| next > limit)
            || global
                .checked_add(bytes)
                .is_none_or(|next| next > MAX_GLOBAL_BYTES as i64)
        {
            return Err(MetadataError::Quota);
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", feature = "loopback-server"))]
    pub(crate) fn preflight_upload(
        &self,
        owner: &AccountId,
        folder: &FolderId,
        bytes: u64,
    ) -> Result<(), MetadataError> {
        Self::check_upload_capacity(&self.db, owner, folder, bytes)
    }

    /// Atomic quota admission inside one reserved SQLite transaction. Committed
    /// and pending allocations both remain charged, including interrupted uploads.
    pub(crate) fn reserve_upload(
        &mut self,
        owner: &AccountId,
        folder: &FolderId,
        id: &BlobId,
        bytes: u64,
    ) -> Result<(), MetadataError> {
        if bytes > MAX_BLOB_BYTES {
            return Err(MetadataError::Quota);
        }
        let text = id.as_str();
        if text.len() != 32
            || !text
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(MetadataError::Refused);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| MetadataError::Unavailable)?;
        Self::check_upload_capacity(&tx, owner, folder, bytes)?;
        let bytes = bytes as i64;
        tx.execute("INSERT INTO uploads(blob_id,owner,folder,expected_bytes,state) VALUES (?1,?2,?3,?4,'reserved')",params![id.as_str(),owner.as_str(),folder.as_str(),bytes]).map_err(|_| MetadataError::Refused)?;
        tx.commit().map_err(|_| MetadataError::Unavailable)?;
        Ok(())
    }

    pub(crate) fn reserved_upload(
        &self,
        owner: &AccountId,
        id: &BlobId,
    ) -> Result<(FolderId, u64), MetadataError> {
        let row: Option<(String, i64)> = self.db.query_row("SELECT folder, expected_bytes FROM uploads WHERE owner=?1 AND blob_id=?2 AND state='reserved'",params![owner.as_str(),id.as_str()],|r|Ok((r.get(0)?, r.get(1)?))).optional().map_err(|_|MetadataError::Unavailable)?;
        let (folder, bytes) = row.ok_or(MetadataError::Refused)?;
        let bytes = u64::try_from(bytes).map_err(|_| MetadataError::Unavailable)?;
        if bytes > MAX_BLOB_BYTES {
            return Err(MetadataError::Unavailable);
        }
        Ok((
            FolderId::new(&folder).map_err(|_| MetadataError::Unavailable)?,
            bytes,
        ))
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn commit_verified_upload(
        &mut self,
        owner: &AccountId,
        folder: &FolderId,
        label: &DisplayName,
        file_id: &FileId,
        version: &diskforge_domain::homecloud::contract::VersionId,
        verified: crate::blob_store::VerifiedBlob,
    ) -> Result<(), MetadataError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| MetadataError::Unavailable)?;
        let expected:Option<i64>=tx.query_row("SELECT expected_bytes FROM uploads WHERE blob_id=?1 AND owner=?2 AND folder=?3 AND state='reserved'",params![verified.id().as_str(),owner.as_str(),folder.as_str()],|r|r.get(0)).optional().map_err(|_|MetadataError::Unavailable)?;
        if expected != Some(verified.bytes() as i64) || verified.bytes() > MAX_BLOB_BYTES {
            return Err(MetadataError::Refused);
        }
        let alias: Option<u8> = tx
            .query_row(
                "SELECT 1 FROM folders WHERE owner=?1 AND parent=?2 AND label_key=?3",
                params![
                    owner.as_str(),
                    folder.as_str(),
                    label.as_str().to_ascii_lowercase()
                ],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| MetadataError::Unavailable)?;
        if alias.is_some() {
            return Err(MetadataError::Refused);
        }
        tx.execute(
            "INSERT INTO files(id,folder,label,label_key,size_bytes) VALUES (?1,?2,?3,?4,?5)",
            params![
                file_id.as_str(),
                folder.as_str(),
                label.as_str(),
                label.as_str().to_ascii_lowercase(),
                verified.bytes() as i64
            ],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "INSERT INTO versions(id,file_id,blob_id,hash_label,size_bytes) VALUES (?1,?2,?3,?4,?5)",
            params![
                version.as_str(),
                file_id.as_str(),
                verified.id().as_str(),
                verified.hash().as_str(),
                i64::try_from(verified.bytes()).map_err(|_|MetadataError::Unavailable)?
            ],
        )
        .map_err(|_| MetadataError::Refused)?;
        tx.execute(
            "UPDATE files SET current_version=?1 WHERE id=?2",
            params![version.as_str(), file_id.as_str()],
        )
        .map_err(|_| MetadataError::Refused)?;
        let changed=tx.execute("UPDATE uploads SET state='committed' WHERE blob_id=?1 AND owner=?2 AND state='reserved'",params![verified.id().as_str(),owner.as_str()]).map_err(|_|MetadataError::Unavailable)?;
        if changed != 1 {
            return Err(MetadataError::Unavailable);
        }
        tx.commit().map_err(|_| MetadataError::Unavailable)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn download_info(
        &self,
        owner: &AccountId,
        id: &FileId,
    ) -> Result<
        (
            DisplayName,
            BlobId,
            u64,
            diskforge_domain::syncforge::sync_contract::Digest,
        ),
        MetadataError,
    > {
        // Only a published, committed object of the exact owner. Missing,
        // foreign, uncommitted and ambiguous versions all refuse.
        let mut stmt=self.db.prepare("SELECT f.label, v.blob_id, f.size_bytes, v.hash_label FROM files f INNER JOIN folders d ON d.id=f.folder INNER JOIN versions v ON v.file_id=f.id INNER JOIN uploads u ON u.blob_id=v.blob_id AND u.owner=d.owner AND u.folder=d.id AND u.expected_bytes=v.size_bytes WHERE f.id=?1 AND d.owner=?2 AND f.trashed=0 AND f.current_version=v.id AND f.size_bytes=v.size_bytes AND u.state='committed' LIMIT 2").map_err(|_|MetadataError::Unavailable)?;
        let mut rows = stmt
            .query(params![id.as_str(), owner.as_str()])
            .map_err(|_| MetadataError::Unavailable)?;
        let row = rows
            .next()
            .map_err(|_| MetadataError::Unavailable)?
            .ok_or(MetadataError::Refused)?;
        let label: String = row.get(0).map_err(|_| MetadataError::Unavailable)?;
        let blob: String = row.get(1).map_err(|_| MetadataError::Unavailable)?;
        let bytes: i64 = row.get(2).map_err(|_| MetadataError::Unavailable)?;
        let hash: String = row.get(3).map_err(|_| MetadataError::Unavailable)?;
        if rows
            .next()
            .map_err(|_| MetadataError::Unavailable)?
            .is_some()
        {
            return Err(MetadataError::Refused);
        }
        let bytes = u64::try_from(bytes).map_err(|_| MetadataError::Unavailable)?;
        if bytes > MAX_BLOB_BYTES {
            return Err(MetadataError::Unavailable);
        }
        Ok((
            DisplayName::new(&label).map_err(|_| MetadataError::Unavailable)?,
            BlobId::new(&blob).map_err(|_| MetadataError::Unavailable)?,
            bytes,
            diskforge_domain::syncforge::sync_contract::Digest::new(&hash)
                .map_err(|_| MetadataError::Unavailable)?,
        ))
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
            "SELECT f.id, f.label, f.size_bytes FROM files f INNER JOIN folders d ON d.id=f.folder WHERE f.folder=?1 AND d.owner=?2 AND f.trashed=0 ORDER BY f.id LIMIT 129"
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

    #[cfg(target_os = "linux")]
    #[test]
    fn v5_projection_semantic_validation_rejects_reimported_folder_cycle_and_key() {
        let mut store = MetadataStore::isolated().unwrap();
        let (a, b, fa, _fb) = seed(&mut store);
        for owner in [&a, &b] {
            store
                .db
                .execute(
                    "INSERT INTO account_quotas(owner,limit_bytes) VALUES(?1,64)",
                    [owner.as_str()],
                )
                .unwrap();
        }
        let c1 = FolderId::new("fixture-child1").unwrap();
        let c2 = FolderId::new("fixture-child2").unwrap();
        store
            .seed_folder(&a, &c1, Some(&fa), &DisplayName::new("child1").unwrap())
            .unwrap();
        store
            .seed_folder(&a, &c2, Some(&c1), &DisplayName::new("child2").unwrap())
            .unwrap();
        assert!(store.validate_credential_free_projection().is_ok());
        // Correct schema/FKs, no blob mismatch, but an invalid logical key
        // or a disconnected ownership cycle can be crafted in DB bytes.
        store
            .db
            .execute(
                "UPDATE folders SET label_key='wrong' WHERE id=?1",
                [c1.as_str()],
            )
            .unwrap();
        let bytes = store.backup_db_bytes().unwrap();
        assert!(MetadataStore::from_backup_bytes(&bytes)
            .unwrap()
            .validate_credential_free_projection()
            .is_err());
        store
            .db
            .execute(
                "UPDATE folders SET label_key='child1',parent=?2 WHERE id=?1",
                params![c1.as_str(), c2.as_str()],
            )
            .unwrap();
        let bytes = store.backup_db_bytes().unwrap();
        assert!(MetadataStore::from_backup_bytes(&bytes)
            .unwrap()
            .validate_credential_free_projection()
            .is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn v5_projection_semantic_validation_accepts_only_exact_trash_tombstone() {
        let mut store = MetadataStore::isolated().unwrap();
        let (a, b, fa, _fb) = seed(&mut store);
        for owner in [&a, &b] {
            store
                .db
                .execute(
                    "INSERT INTO account_quotas(owner,limit_bytes) VALUES(?1,64)",
                    [owner.as_str()],
                )
                .unwrap();
        }
        let file = FileId::new("fixture-file").unwrap();
        let blob = BlobId::new("0123456789abcdef0123456789abcdef").unwrap();
        store
            .seed_file(
                &fa,
                &file,
                &DisplayName::new("test.txt").unwrap(),
                Some(1),
                &VersionId::new("fixture-v1").unwrap(),
                &blob,
                Some(&Digest::new(&"a".repeat(64)).unwrap()),
            )
            .unwrap();
        store.db.execute("INSERT INTO uploads(blob_id,owner,folder,expected_bytes,state) VALUES(?1,?2,?3,1,'committed')", params![blob.as_str(), a.as_str(), fa.as_str()]).unwrap();
        assert!(store.validate_credential_free_projection().is_ok());
        let revision = store.observe_file(&a, &file).unwrap().revision;
        store.trash_file(&a, &file, revision, true).unwrap();
        let bytes = store.backup_db_bytes().unwrap();
        assert!(MetadataStore::from_backup_bytes(&bytes)
            .unwrap()
            .validate_credential_free_projection()
            .is_ok());
        store
            .db
            .execute(
                "UPDATE files SET label_key='@trash-foreign' WHERE id=?1",
                [file.as_str()],
            )
            .unwrap();
        let bytes = store.backup_db_bytes().unwrap();
        assert!(MetadataStore::from_backup_bytes(&bytes)
            .unwrap()
            .validate_credential_free_projection()
            .is_err());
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
    #[test]
    fn quota_atomic_across_two_connections_and_other_owner_refused() {
        let fixture = TempFixture::new();
        let a = AccountId::new("fixture-a").unwrap();
        let b = AccountId::new("fixture-b").unwrap();
        let fa = FolderId::new("fixture-folder-a").unwrap();
        let fb = FolderId::new("fixture-folder-b").unwrap();
        {
            let mut store = MetadataStore::from_connection(fixture.connect()).unwrap();
            seed(&mut store);
            store.seed_quota(&a, 5).unwrap();
            store.seed_quota(&b, 5).unwrap();
            assert_eq!(
                store.reserve_upload(
                    &a,
                    &fb,
                    &BlobId::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap(),
                    1
                ),
                Err(MetadataError::Refused)
            );
        }
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let path = fixture.0.join("fixture.sqlite3");
        let jobs: Vec<_> = [
            "11111111111111111111111111111111",
            "22222222222222222222222222222222",
        ]
        .into_iter()
        .map(|name| {
            let path = path.clone();
            let a = a.clone();
            let fa = fa.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let db = Connection::open(path).unwrap();
                db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
                let mut store = MetadataStore::from_connection(db).unwrap();
                barrier.wait();
                store.reserve_upload(&a, &fa, &BlobId::new(name).unwrap(), 5)
            })
        })
        .collect();
        let results: Vec<_> = jobs.into_iter().map(|job| job.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| **r == Err(MetadataError::Quota))
                .count(),
            1
        );
        let mut store = MetadataStore::from_connection(fixture.connect()).unwrap();
        assert_eq!(
            store.reserve_upload(
                &a,
                &fa,
                &BlobId::new("33333333333333333333333333333333").unwrap(),
                1
            ),
            Err(MetadataError::Quota)
        );
        assert!(store
            .reserve_upload(
                &b,
                &fb,
                &BlobId::new("44444444444444444444444444444444").unwrap(),
                5
            )
            .is_ok());
    }
    #[cfg(all(target_os = "linux", feature = "loopback-server"))]
    #[test]
    fn upload_preflight_does_not_reserve_and_atomic_recheck_has_authority() {
        let mut store = MetadataStore::isolated().unwrap();
        let (a, _, fa, fb) = seed(&mut store);
        assert_eq!(
            store.preflight_upload(&a, &fa, 5),
            Err(MetadataError::Refused)
        );
        store.seed_quota(&a, 5).unwrap();
        assert_eq!(
            store.preflight_upload(&a, &fb, 1),
            Err(MetadataError::Refused)
        );
        assert_eq!(
            store.preflight_upload(&a, &fa, 6),
            Err(MetadataError::Quota)
        );
        assert_eq!(store.preflight_upload(&a, &fa, 5), Ok(()));
        assert_eq!(store.preflight_upload(&a, &fa, 5), Ok(()));
        assert_eq!(store.reservation_count().unwrap(), 0);
        store
            .reserve_upload(
                &a,
                &fa,
                &BlobId::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap(),
                5,
            )
            .unwrap();
        assert_eq!(
            store.preflight_upload(&a, &fa, 1),
            Err(MetadataError::Quota)
        );
        // A previously successful preflight supplies no reservation or grant.
        assert_eq!(
            store.reserve_upload(
                &a,
                &fa,
                &BlobId::new("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap(),
                1
            ),
            Err(MetadataError::Quota)
        );
        assert_eq!(store.reservation_count().unwrap(), 1);
    }

    #[test]
    fn missing_quota_size_and_duplicate_reservation_fail_closed() {
        let mut store = MetadataStore::isolated().unwrap();
        let (a, b, fa, fb) = seed(&mut store);
        let id = BlobId::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
        assert_eq!(
            store.reserve_upload(&a, &fa, &id, 1),
            Err(MetadataError::Refused)
        );
        store.seed_quota(&a, MAX_ACCOUNT_BYTES).unwrap();
        assert_eq!(
            store.reserve_upload(&a, &fa, &id, MAX_BLOB_BYTES + 1),
            Err(MetadataError::Quota)
        );
        store.reserve_upload(&a, &fa, &id, 0).unwrap();
        assert_eq!(store.reserved_upload(&a, &id), Ok((fa.clone(), 0)));
        assert_eq!(store.reserved_upload(&b, &id), Err(MetadataError::Refused));
        assert_eq!(
            store.reserve_upload(&a, &fa, &id, 1),
            Err(MetadataError::Refused)
        );
        assert_eq!(
            store.reserve_upload(
                &b,
                &fb,
                &BlobId::new("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap(),
                0
            ),
            Err(MetadataError::Refused)
        );
    }
}
