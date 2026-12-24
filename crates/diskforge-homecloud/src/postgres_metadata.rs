//! Optional PostgreSQL metadata adapter for an explicitly isolated fixture.
//! No production startup, desktop DB, network user endpoint or dual write.
//! IDs/DTOs/auth verification/blob proof/limits are the existing HomeCloud ones.
use crate::{
    accounts::{AccountStore, AuthError, AuthenticatedAccount},
    blob_store::{BlobStore, VerifiedBlob},
    metadata::{FileRow, FolderRow, MetadataError},
    storage_limits::{MAX_ACCOUNT_BYTES, MAX_BLOB_BYTES, MAX_GLOBAL_BYTES, MAX_UPLOAD_ROWS},
};
use diskforge_domain::{
    homecloud::contract::{AccountId, BlobId, DisplayName, FileId, FolderId, VersionId},
    syncforge::sync_contract::{Digest, MAX_SAFE_INTEGER},
};
use postgres::{
    config::SslMode, error::SqlState, Client, Config, GenericClient, IsolationLevel, NoTls,
    Transaction,
};
use sha2::{Digest as _, Sha256};
use std::{sync::Arc, time::Duration};
use zeroize::Zeroizing;

const ROLE: &str = "df_homecloud_fixture";
const DATABASE: &str = "df_homecloud_fixture";
const MIGRATIONS: [&str; 5] = [
    include_str!("../migrations/postgresql/001_metadata.sql"),
    include_str!("../migrations/postgresql/002_quotas.sql"),
    include_str!("../migrations/postgresql/003_revisions.sql"),
    include_str!("../migrations/postgresql/004_versions_trash.sql"),
    include_str!("../migrations/postgresql/005_credentials.sql"),
];
const MAX_ROWS: i64 = 128;
const MAX_ACCOUNTS: i64 = 64;

fn hash_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn sql_error(err: postgres::Error) -> MetadataError {
    // Static error categories only. No DB errors/config/passwords in logs.
    match err.code() {
        Some(&SqlState::UNIQUE_VIOLATION)
        | Some(&SqlState::FOREIGN_KEY_VIOLATION)
        | Some(&SqlState::CHECK_VIOLATION)
        | Some(&SqlState::NOT_NULL_VIOLATION) => MetadataError::Refused,
        _ => MetadataError::Unavailable,
    }
}
fn auth_error(err: AuthError) -> MetadataError {
    match err {
        AuthError::Refused => MetadataError::Refused,
        AuthError::Unavailable => MetadataError::Unavailable,
    }
}
/// No DSN/address from renderer or environment. Fixed test-only role/database
/// and numeric loopback. A caller must explicitly supply the fixture port and
/// generated credential. PostgreSQL TLS/database roles for production remain pending.
pub(crate) struct PgMetadataStore {
    db: Client,
    verifier: AccountStore,
    scope: Arc<()>,
}
// The common password verifier creates an authenticated identity. Scope it
// additionally to this PG connection so an identity from SQLite or another
// database/connection cannot become authority merely by matching an ID.
pub(crate) struct PgAuthenticated {
    account: AuthenticatedAccount,
    scope: Arc<()>,
}
impl PgAuthenticated {
    fn id(&self) -> &AccountId {
        self.account.id()
    }
}
impl PgMetadataStore {
    pub(crate) fn connect_fixture(
        port: u16,
        password: &[u8],
        initialize: bool,
    ) -> Result<Self, MetadataError> {
        if port == 0 || port == 5432 || !(16..=128).contains(&password.len()) {
            return Err(MetadataError::Refused);
        }
        let mut cfg = Config::new();
        cfg.host("127.0.0.1").port(port).dbname(DATABASE).user(ROLE).password(password)
            .ssl_mode(SslMode::Disable).connect_timeout(Duration::from_secs(4))
            .application_name("diskforge-homecloud-fixture")
            .options("-c search_path=pg_catalog -c statement_timeout=10000 -c lock_timeout=4000 -c idle_in_transaction_session_timeout=10000");
        let mut db = cfg.connect(NoTls).map_err(sql_error)?;
        let valid:bool=db.query_one(
            "SELECT current_database()=$1 AND current_user=$2 AND inet_server_addr()='127.0.0.1'::inet AND inet_server_port()=$3 AND current_setting('server_version_num')::integer BETWEEN 170000 AND 179999 AND EXISTS(SELECT 1 FROM pg_roles WHERE rolname=current_user AND NOT rolsuper AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication AND NOT rolbypassrls)",
            &[&DATABASE,&ROLE,&i32::from(port)]
        ).map_err(sql_error)?.try_get(0).map_err(sql_error)?;
        if !valid {
            return Err(MetadataError::Refused);
        }
        if initialize {
            Self::initialize(&mut db)?;
        }
        Self::validate(&mut db)?;
        Ok(Self {
            db,
            verifier: AccountStore::new().map_err(auth_error)?,
            scope: Arc::new(()),
        })
    }

    fn initialize(db: &mut Client) -> Result<(), MetadataError> {
        let mut tx = db
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .map_err(sql_error)?;
        // Fixed database-local transaction lock prevents concurrent init.
        tx.query("SELECT pg_advisory_xact_lock($1)", &[&0x44464843_i64])
            .map_err(sql_error)?;
        let foreign:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname='homecloud') OR EXISTS(SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_%' AND c.relkind IN ('r','p','v','m','f','S'))",&[]).map_err(sql_error)?.try_get(0).map_err(sql_error)?;
        if foreign {
            return Err(MetadataError::Refused);
        }
        tx.batch_execute("CREATE SCHEMA homecloud; CREATE TABLE homecloud.schema_version(version integer PRIMARY KEY CHECK(version BETWEEN 1 AND 5),migration_sha256 text NOT NULL CHECK(migration_sha256 ~ '^[0-9a-f]{64}$')); CREATE TABLE homecloud.schema_shape(singleton boolean PRIMARY KEY CHECK(singleton),shape_sha256 text NOT NULL CHECK(shape_sha256 ~ '^[0-9a-f]{64}$'));").map_err(sql_error)?;
        for (i, sql) in MIGRATIONS.iter().enumerate() {
            tx.batch_execute(sql).map_err(sql_error)?;
            tx.execute(
                "INSERT INTO homecloud.schema_version(version,migration_sha256) VALUES($1,$2)",
                &[&((i + 1) as i32), &hash_hex(sql.as_bytes())],
            )
            .map_err(sql_error)?;
        }
        let shape = Self::shape(&mut tx)?;
        tx.execute(
            "INSERT INTO homecloud.schema_shape(singleton,shape_sha256) VALUES(true,$1)",
            &[&shape],
        )
        .map_err(sql_error)?;
        tx.commit().map_err(sql_error)
    }

    fn shape(db: &mut impl GenericClient) -> Result<String, MetadataError> {
        // Stable definitions from the PG17 catalog, not OIDs. A changed schema
        // is refused on reopen; privileged DB administrators are trusted.
        let rows=db.query(r#"
            SELECT definition FROM (
             SELECT 'relation:'||c.relname||':'||c.relkind::text AS definition FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='homecloud'
             UNION ALL
             SELECT 'column:'||c.relname||':'||a.attnum::text||':'||a.attname||':'||format_type(a.atttypid,a.atttypmod)||':'||a.attnotnull::text||':'||coalesce(pg_get_expr(d.adbin,d.adrelid),'') FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace LEFT JOIN pg_attrdef d ON d.adrelid=c.oid AND d.adnum=a.attnum WHERE n.nspname='homecloud' AND c.relkind='r' AND a.attnum>0 AND NOT a.attisdropped
             UNION ALL
             SELECT 'constraint:'||c.relname||':'||k.conname||':'||pg_get_constraintdef(k.oid) FROM pg_constraint k JOIN pg_class c ON c.oid=k.conrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='homecloud'
             UNION ALL
             SELECT 'index:'||indexname||':'||indexdef FROM pg_indexes WHERE schemaname='homecloud'
             UNION ALL
             SELECT 'trigger:'||c.relname||':'||t.tgname||':'||pg_get_triggerdef(t.oid) FROM pg_trigger t JOIN pg_class c ON c.oid=t.tgrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='homecloud' AND NOT t.tgisinternal
             UNION ALL
             SELECT 'function:'||p.proname||':'||pg_get_functiondef(p.oid) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='homecloud' AND p.prokind='f'
            ) q ORDER BY definition LIMIT 513
        "#,&[]).map_err(sql_error)?;
        if rows.len() > 512 {
            return Err(MetadataError::Refused);
        }
        let mut hasher = Sha256::new();
        for row in rows {
            let item: String = row.try_get(0).map_err(sql_error)?;
            if item.len() > 32_768 {
                return Err(MetadataError::Refused);
            }
            hasher.update((item.len() as u64).to_le_bytes());
            hasher.update(item.as_bytes());
        }
        Ok(hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }

    fn validate(db: &mut Client) -> Result<(), MetadataError> {
        let rows=db.query("SELECT version,migration_sha256 FROM homecloud.schema_version ORDER BY version LIMIT 6",&[]).map_err(sql_error)?;
        if rows.len() != MIGRATIONS.len() {
            return Err(MetadataError::Refused);
        }
        for (i, row) in rows.iter().enumerate() {
            let version: i32 = row.try_get(0).map_err(sql_error)?;
            let digest: String = row.try_get(1).map_err(sql_error)?;
            if version != (i + 1) as i32 || digest != hash_hex(MIGRATIONS[i].as_bytes()) {
                return Err(MetadataError::Refused);
            }
        }
        let recorded: String = db
            .query_one(
                "SELECT shape_sha256 FROM homecloud.schema_shape WHERE singleton=true",
                &[],
            )
            .map_err(sql_error)?
            .try_get(0)
            .map_err(sql_error)?;
        if recorded != Self::shape(db)? {
            return Err(MetadataError::Refused);
        }
        let valid:bool=db.query_one("SELECT (SELECT count(*) FROM homecloud.metadata_accounts)<=64 AND NOT EXISTS(SELECT 1 FROM homecloud.metadata_accounts a LEFT JOIN homecloud.account_credentials c ON c.owner=a.id LEFT JOIN homecloud.account_quotas q ON q.owner=a.id WHERE c.owner IS NULL OR q.owner IS NULL OR NOT EXISTS(SELECT 1 FROM homecloud.folders f WHERE f.owner=a.id AND f.parent IS NULL)) AND (SELECT count(*) FROM homecloud.quota_guard)=1 AND (SELECT count(*) FROM homecloud.uploads)<=128 AND (SELECT coalesce(sum(expected_bytes),0) FROM homecloud.uploads)<=268435456 AND NOT EXISTS(SELECT 1 FROM homecloud.account_quotas q WHERE q.limit_bytes<(SELECT coalesce(sum(expected_bytes),0) FROM homecloud.uploads u WHERE u.owner=q.owner))",&[]).map_err(sql_error)?.try_get(0).map_err(sql_error)?;
        if !valid {
            return Err(MetadataError::Refused);
        }
        Ok(())
    }

    fn lock_global(tx: &mut Transaction<'_>) -> Result<(), MetadataError> {
        if tx
            .query_opt(
                "SELECT singleton FROM homecloud.quota_guard WHERE singleton=true FOR UPDATE",
                &[],
            )
            .map_err(sql_error)?
            .is_none()
        {
            return Err(MetadataError::Refused);
        }
        Ok(())
    }

    pub(crate) fn provision(
        &mut self,
        owner: &AccountId,
        password: &[u8],
        label: &DisplayName,
        quota: u64,
    ) -> Result<FolderId, MetadataError> {
        let root = FolderId::new(
            BlobStore::fresh_id()
                .map_err(|_| MetadataError::Unavailable)?
                .as_str(),
        )
        .map_err(|_| MetadataError::Unavailable)?;
        self.provision_exact(owner, password, &root, label, quota)?;
        Ok(root)
    }
    fn provision_exact(
        &mut self,
        owner: &AccountId,
        password: &[u8],
        root: &FolderId,
        label: &DisplayName,
        quota: u64,
    ) -> Result<(), MetadataError> {
        if quota == 0 || quota > MAX_ACCOUNT_BYTES {
            return Err(MetadataError::Quota);
        }
        let phc = crate::accounts::prepare_persisted_hash(password).map_err(auth_error)?;
        let mut tx = self
            .db
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .map_err(sql_error)?;
        Self::lock_global(&mut tx)?;
        let n: i64 = tx
            .query_one("SELECT count(*) FROM homecloud.metadata_accounts", &[])
            .map_err(sql_error)?
            .try_get(0)
            .map_err(sql_error)?;
        if !(0..MAX_ACCOUNTS).contains(&n) {
            return Err(MetadataError::Refused);
        }
        tx.execute(
            "INSERT INTO homecloud.metadata_accounts(id) VALUES($1)",
            &[&owner.as_str()],
        )
        .map_err(sql_error)?;
        tx.execute(
            "INSERT INTO homecloud.account_credentials(owner,password_hash) VALUES($1,$2)",
            &[&owner.as_str(), &phc.as_str()],
        )
        .map_err(sql_error)?;
        tx.execute(
            "INSERT INTO homecloud.account_quotas(owner,limit_bytes) VALUES($1,$2)",
            &[&owner.as_str(), &(quota as i64)],
        )
        .map_err(sql_error)?;
        tx.execute("INSERT INTO homecloud.folders(id,owner,parent,label,label_key) VALUES($1,$2,NULL,$3,$4)",&[&root.as_str(),&owner.as_str(),&label.as_str(),&label.as_str().to_ascii_lowercase()]).map_err(sql_error)?;
        tx.commit().map_err(sql_error)
    }

    pub(crate) fn authenticate(
        &mut self,
        owner: &AccountId,
        password: &[u8],
    ) -> Result<PgAuthenticated, MetadataError> {
        let phc = self
            .db
            .query_opt(
                "SELECT password_hash FROM homecloud.account_credentials WHERE owner=$1",
                &[&owner.as_str()],
            )
            .map_err(sql_error)?
            .map(|r| r.try_get::<_, String>(0).map(Zeroizing::new))
            .transpose()
            .map_err(sql_error)?;
        let account = self
            .verifier
            .authenticate_persisted(owner, password, phc.as_deref().map(String::as_str))
            .map_err(auth_error)?;
        Ok(PgAuthenticated {
            account,
            scope: self.scope.clone(),
        })
    }

    fn require_scope(&self, account: &PgAuthenticated) -> Result<(), MetadataError> {
        if !Arc::ptr_eq(&self.scope, &account.scope) {
            return Err(MetadataError::Refused);
        }
        Ok(())
    }

    pub(crate) fn roots(
        &mut self,
        account: &PgAuthenticated,
    ) -> Result<Vec<FolderRow>, MetadataError> {
        self.require_scope(account)?;
        let rows=self.db.query("SELECT id,label FROM homecloud.folders WHERE owner=$1 AND parent IS NULL ORDER BY id LIMIT $2",&[&account.id().as_str(),&(MAX_ROWS+1)]).map_err(sql_error)?;
        if rows.len() > MAX_ROWS as usize {
            return Err(MetadataError::Refused);
        }
        rows.iter()
            .map(|r| {
                let id: String = r.try_get(0).map_err(sql_error)?;
                let label: String = r.try_get(1).map_err(sql_error)?;
                Ok(FolderRow {
                    id: FolderId::new(&id).map_err(|_| MetadataError::Refused)?,
                    label: DisplayName::new(&label).map_err(|_| MetadataError::Refused)?,
                })
            })
            .collect()
    }
    pub(crate) fn files(
        &mut self,
        account: &PgAuthenticated,
        folder: &FolderId,
    ) -> Result<Vec<FileRow>, MetadataError> {
        self.require_scope(account)?;
        let mut tx = self
            .db
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .map_err(sql_error)?;
        if tx
            .query_opt(
                "SELECT id FROM homecloud.folders WHERE owner=$1 AND id=$2 FOR SHARE",
                &[&account.id().as_str(), &folder.as_str()],
            )
            .map_err(sql_error)?
            .is_none()
        {
            return Err(MetadataError::Refused);
        }
        let rows=tx.query("SELECT f.id,f.label,f.size_bytes FROM homecloud.files f JOIN homecloud.folders d ON d.id=f.folder WHERE d.owner=$1 AND d.id=$2 AND NOT f.trashed ORDER BY f.id LIMIT $3",&[&account.id().as_str(),&folder.as_str(),&(MAX_ROWS+1)]).map_err(sql_error)?;
        if rows.len() > MAX_ROWS as usize {
            return Err(MetadataError::Refused);
        }
        let values = rows
            .iter()
            .map(|r| {
                let id: String = r.try_get(0).map_err(sql_error)?;
                let label: String = r.try_get(1).map_err(sql_error)?;
                let size: Option<i64> = r.try_get(2).map_err(sql_error)?;
                let size_bytes = size
                    .map(|n| u64::try_from(n).map_err(|_| MetadataError::Refused))
                    .transpose()?;
                if size_bytes.is_some_and(|n| n > MAX_SAFE_INTEGER) {
                    return Err(MetadataError::Refused);
                }
                Ok(FileRow {
                    id: FileId::new(&id).map_err(|_| MetadataError::Refused)?,
                    label: DisplayName::new(&label).map_err(|_| MetadataError::Refused)?,
                    size_bytes,
                })
            })
            .collect::<Result<Vec<_>, MetadataError>>()?;
        tx.commit().map_err(sql_error)?;
        Ok(values)
    }

    pub(crate) fn reserve_upload(
        &mut self,
        account: &PgAuthenticated,
        folder: &FolderId,
        id: &BlobId,
        bytes: u64,
    ) -> Result<(), MetadataError> {
        self.require_scope(account)?;
        if bytes > MAX_BLOB_BYTES {
            return Err(MetadataError::Quota);
        }
        let mut tx = self
            .db
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .map_err(sql_error)?;
        Self::lock_global(&mut tx)?;
        let limit: i64 = tx
            .query_opt(
                "SELECT limit_bytes FROM homecloud.account_quotas WHERE owner=$1 FOR UPDATE",
                &[&account.id().as_str()],
            )
            .map_err(sql_error)?
            .ok_or(MetadataError::Refused)?
            .try_get(0)
            .map_err(sql_error)?;
        if tx
            .query_opt(
                "SELECT id FROM homecloud.folders WHERE owner=$1 AND id=$2 FOR SHARE",
                &[&account.id().as_str(), &folder.as_str()],
            )
            .map_err(sql_error)?
            .is_none()
        {
            return Err(MetadataError::Refused);
        }
        let row=tx.query_one("SELECT count(*)::bigint,coalesce(sum(expected_bytes),0)::bigint FROM homecloud.uploads",&[]).map_err(sql_error)?;
        let count: i64 = row.try_get(0).map_err(sql_error)?;
        let total: i64 = row.try_get(1).map_err(sql_error)?;
        let used:i64=tx.query_one("SELECT coalesce(sum(expected_bytes),0)::bigint FROM homecloud.uploads WHERE owner=$1",&[&account.id().as_str()]).map_err(sql_error)?.try_get(0).map_err(sql_error)?;
        let n = i64::try_from(bytes).map_err(|_| MetadataError::Quota)?;
        if !(0..MAX_UPLOAD_ROWS).contains(&count)
            || used < 0
            || total < 0
            || used.checked_add(n).is_none_or(|v| v > limit)
            || total
                .checked_add(n)
                .is_none_or(|v| v > MAX_GLOBAL_BYTES as i64)
        {
            return Err(MetadataError::Quota);
        }
        tx.execute("INSERT INTO homecloud.uploads(blob_id,owner,folder,expected_bytes,state) VALUES($1,$2,$3,$4,'reserved')",
            &[&id.as_str(),&account.id().as_str(),&folder.as_str(),&n]).map_err(sql_error)?;
        tx.commit().map_err(sql_error)
    }

    // Only the existing confined native blob verifier can create this proof.
    // No API accepts a claimed hash as verified bytes.
    pub(crate) fn commit_verified_upload(
        &mut self,
        account: &PgAuthenticated,
        folder: &FolderId,
        label: &DisplayName,
        verified: VerifiedBlob,
    ) -> Result<FileId, MetadataError> {
        self.require_scope(account)?;
        let file = FileId::new(
            BlobStore::fresh_id()
                .map_err(|_| MetadataError::Unavailable)?
                .as_str(),
        )
        .map_err(|_| MetadataError::Unavailable)?;
        let version = VersionId::new(
            BlobStore::fresh_id()
                .map_err(|_| MetadataError::Unavailable)?
                .as_str(),
        )
        .map_err(|_| MetadataError::Unavailable)?;
        let mut tx = self
            .db
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .map_err(sql_error)?;
        Self::lock_global(&mut tx)?;
        let expected:i64=tx.query_opt("SELECT expected_bytes FROM homecloud.uploads WHERE blob_id=$1 AND owner=$2 AND folder=$3 AND state='reserved' FOR UPDATE",&[&verified.id().as_str(),&account.id().as_str(),&folder.as_str()]).map_err(sql_error)?.ok_or(MetadataError::Refused)?.try_get(0).map_err(sql_error)?;
        if verified.bytes() > MAX_BLOB_BYTES || expected != verified.bytes() as i64 {
            return Err(MetadataError::Refused);
        }
        if tx.query_opt("SELECT id FROM homecloud.folders WHERE owner=$1 AND parent=$2 AND label_key=$3 FOR SHARE",&[&account.id().as_str(),&folder.as_str(),&label.as_str().to_ascii_lowercase()]).map_err(sql_error)?.is_some(){return Err(MetadataError::Refused);}
        tx.execute("INSERT INTO homecloud.files(id,folder,label,label_key,size_bytes) VALUES($1,$2,$3,$4,$5)",&[&file.as_str(),&folder.as_str(),&label.as_str(),&label.as_str().to_ascii_lowercase(),&expected]).map_err(sql_error)?;
        tx.execute("INSERT INTO homecloud.versions(id,file_id,blob_id,hash_label,size_bytes) VALUES($1,$2,$3,$4,$5)",&[&version.as_str(),&file.as_str(),&verified.id().as_str(),&verified.hash().as_str(),&expected]).map_err(sql_error)?;
        tx.execute(
            "UPDATE homecloud.files SET current_version=$1 WHERE id=$2",
            &[&version.as_str(), &file.as_str()],
        )
        .map_err(sql_error)?;
        let changed=tx.execute("UPDATE homecloud.uploads SET state='committed' WHERE blob_id=$1 AND owner=$2 AND state='reserved'",&[&verified.id().as_str(),&account.id().as_str()]).map_err(sql_error)?;
        if changed != 1 {
            return Err(MetadataError::Refused);
        }
        tx.commit().map_err(sql_error)?;
        Ok(file)
    }

    pub(crate) fn download_info(
        &mut self,
        account: &PgAuthenticated,
        file: &FileId,
    ) -> Result<(DisplayName, BlobId, u64, Digest), MetadataError> {
        self.require_scope(account)?;
        let r=self.db.query_opt("SELECT f.label,v.blob_id,f.size_bytes,v.hash_label FROM homecloud.files f JOIN homecloud.folders d ON d.id=f.folder JOIN homecloud.versions v ON v.file_id=f.id JOIN homecloud.uploads u ON u.blob_id=v.blob_id AND u.owner=d.owner AND u.folder=d.id AND u.expected_bytes=v.size_bytes WHERE f.id=$1 AND d.owner=$2 AND NOT f.trashed AND f.current_version=v.id AND f.size_bytes=v.size_bytes AND u.state='committed'",&[&file.as_str(),&account.id().as_str()]).map_err(sql_error)?.ok_or(MetadataError::Refused)?;
        let label: String = r.try_get(0).map_err(sql_error)?;
        let blob: String = r.try_get(1).map_err(sql_error)?;
        let n: i64 = r.try_get(2).map_err(sql_error)?;
        let digest: String = r.try_get(3).map_err(sql_error)?;
        let size = u64::try_from(n).map_err(|_| MetadataError::Refused)?;
        if size > MAX_BLOB_BYTES {
            return Err(MetadataError::Refused);
        }
        Ok((
            DisplayName::new(&label).map_err(|_| MetadataError::Refused)?,
            BlobId::new(&blob).map_err(|_| MetadataError::Refused)?,
            size,
            Digest::new(&digest).map_err(|_| MetadataError::Refused)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blob_store::tests::{proof, RootFixture};
    use std::{
        sync::{Arc, Barrier},
        thread,
    };

    const PASS_A: &[u8] = b"fixture-pg-account-password-A";
    const PASS_B: &[u8] = b"fixture-pg-account-password-B";
    fn id(s: &str) -> AccountId {
        AccountId::new(s).unwrap()
    }
    fn label(s: &str) -> DisplayName {
        DisplayName::new(s).unwrap()
    }
    fn new_blob() -> BlobId {
        BlobStore::fresh_id().unwrap()
    }
    fn fixture() -> (u16, Zeroizing<String>) {
        assert_eq!(
            std::env::var("DISKFORGE_PG_FIXTURE").as_deref(),
            Ok("1"),
            "postgres-metadata tests require an explicitly configured disposable cluster"
        );
        let port = std::env::var("DISKFORGE_PG_FIXTURE_PORT")
            .expect("fixture port")
            .parse()
            .expect("numeric fixture port");
        let password = Zeroizing::new(
            std::env::var("DISKFORGE_PG_FIXTURE_PASSWORD")
                .expect("generated ephemeral fixture credential"),
        );
        (port, password)
    }

    #[test]
    fn actual_postgres_fixture_migrations_credentials_acl_and_concurrent_quota() {
        let (port, password) = fixture();
        let mut store = PgMetadataStore::connect_fixture(port, password.as_bytes(), true).unwrap();
        assert!(PgMetadataStore::connect_fixture(port, password.as_bytes(), true).is_err());
        let a = id("fixture-a");
        let b = id("fixture-b");
        let fa = store.provision(&a, PASS_A, &label("a"), 100).unwrap();
        let fb = store.provision(&b, PASS_B, &label("b"), 100).unwrap();
        assert!(store.provision(&a, PASS_B, &label("a2"), 100).is_err());
        assert!(store
            .provision_exact(&id("collision"), PASS_A, &fa, &label("collision"), 100)
            .is_err());
        assert!(store.authenticate(&id("collision"), PASS_A).is_err());
        let _fc = store
            .provision(&id("collision"), PASS_A, &label("collision"), 100)
            .unwrap();
        assert!(store.authenticate(&a, PASS_B).is_err());
        assert!(store.authenticate(&id("unknown"), PASS_A).is_err());
        let ta = store.authenticate(&a, PASS_A).unwrap();
        let tb = store.authenticate(&b, PASS_B).unwrap();
        // An identical account ID authenticated in a different connection
        // does not inherit this connection's authority.
        let mut other = PgMetadataStore::connect_fixture(port, password.as_bytes(), false).unwrap();
        assert_eq!(other.roots(&ta), Err(MetadataError::Refused));
        let other_a = other.authenticate(&a, PASS_A).unwrap();
        assert_eq!(other.roots(&other_a).unwrap()[0].id, fa);
        drop(other);

        assert_eq!(store.roots(&ta).unwrap()[0].id, fa);
        assert_eq!(store.roots(&tb).unwrap()[0].id, fb);
        assert_eq!(store.files(&tb, &fa), Err(MetadataError::Refused));
        assert!(store.files(&tb, &fb).unwrap().is_empty());
        assert_eq!(
            store.reserve_upload(&tb, &fa, &new_blob(), 1),
            Err(MetadataError::Refused)
        );

        // Actual native proof from a confined Linux fixture, not a constructed
        // hash claim; SQL commit cannot publish unreserved/foreign metadata.
        let root = RootFixture::new();
        let blobs = root.store();
        let data = b"postgres fixture bytes";
        let blob = new_blob();
        store
            .reserve_upload(&ta, &fa, &blob, data.len() as u64)
            .unwrap();
        let mut stage = blobs.stage(blob.clone(), data.len() as u64).unwrap();
        blobs.append_stream(&mut stage, &mut &data[..]).unwrap();
        let verified = blobs.verify_publish(stage, &proof(data)).unwrap();
        let file = store
            .commit_verified_upload(&ta, &fa, &label("file.txt"), verified)
            .unwrap();
        assert_eq!(store.download_info(&tb, &file), Err(MetadataError::Refused));
        let (_, blob_id, size, hash) = store.download_info(&ta, &file).unwrap();
        assert_eq!(blobs.read_verified(&blob_id, size, &hash).unwrap(), data);
        assert_eq!(store.files(&ta, &fa).unwrap()[0].id, file);

        // Independent clients and real concurrent transactions on the same
        // account. The already committed bytes are still charged.
        let barrier = Arc::new(Barrier::new(2));
        let mut workers = vec![];
        for _ in 0..2 {
            let password = Zeroizing::new(password.to_string());
            let barrier = barrier.clone();
            let folder = fa.clone();
            let owner = a.clone();
            workers.push(thread::spawn(move || {
                let mut db =
                    PgMetadataStore::connect_fixture(port, password.as_bytes(), false).unwrap();
                let auth = db.authenticate(&owner, PASS_A).unwrap();
                barrier.wait();
                db.reserve_upload(&auth, &folder, &new_blob(), 60)
            }));
        }
        let outcomes = workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            outcomes
                .iter()
                .filter(|r| **r == Err(MetadataError::Quota))
                .count(),
            1
        );

        // Quota GLOBAL contention with *different* owners. Only metadata rows,
        // never allocate large files. Existing small rows remain charged.
        let mut large = vec![];
        for n in 0..5 {
            let account = id(&format!("global-{n}"));
            let folder = store
                .provision(&account, PASS_B, &label("root"), MAX_ACCOUNT_BYTES)
                .unwrap();
            large.push((account, folder));
        }
        for (i, (owner, folder)) in large.iter().take(4).enumerate() {
            let auth = store.authenticate(owner, PASS_B).unwrap();
            for _ in 0..if i == 3 { 3 } else { 4 } {
                store
                    .reserve_upload(&auth, folder, &new_blob(), MAX_BLOB_BYTES)
                    .unwrap();
            }
        }
        let used: i64 = store
            .db
            .query_one(
                "SELECT coalesce(sum(expected_bytes),0)::bigint FROM homecloud.uploads",
                &[],
            )
            .unwrap()
            .get(0);
        let remain = MAX_GLOBAL_BYTES - u64::try_from(used).unwrap();
        assert!(remain <= MAX_BLOB_BYTES && remain > 0);
        let barrier = Arc::new(Barrier::new(2));
        let mut workers = vec![];
        for (owner, folder) in large.iter().skip(3) {
            let owner = owner.clone();
            let folder = folder.clone();
            let barrier = barrier.clone();
            let password = Zeroizing::new(password.to_string());
            workers.push(thread::spawn(move || {
                let mut db =
                    PgMetadataStore::connect_fixture(port, password.as_bytes(), false).unwrap();
                let auth = db.authenticate(&owner, PASS_B).unwrap();
                barrier.wait();
                db.reserve_upload(&auth, &folder, &new_blob(), remain)
            }));
        }
        let outcomes = workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            outcomes
                .iter()
                .filter(|r| **r == Err(MetadataError::Quota))
                .count(),
            1
        );

        // Real SQL rejects FK cross-owner parent and mismatched current version.
        let cross = root.store();
        drop(cross);
        let bad=store.db.execute("INSERT INTO homecloud.folders(id,owner,parent,label,label_key)VALUES('cross','fixture-b',$1,'bad','bad')",&[&fa.as_str()]);
        assert!(bad.is_err());
        let version: String = store
            .db
            .query_one(
                "SELECT current_version FROM homecloud.files WHERE id=$1",
                &[&file.as_str()],
            )
            .unwrap()
            .get(0);
        assert!(store.db.execute("INSERT INTO homecloud.files(id,folder,label,label_key,size_bytes,current_version) VALUES('cross-version',$1,'bad','bad',0,$2)",&[&fb.as_str(),&version]).is_err());
        let phc: String = store
            .db
            .query_one(
                "SELECT password_hash FROM homecloud.account_credentials WHERE owner='fixture-a'",
                &[],
            )
            .unwrap()
            .get(0);
        assert!(phc.starts_with("$argon2id$"));
        assert!(!phc.contains(std::str::from_utf8(PASS_A).unwrap()));

        // Reconnect and verify the durable catalog/credential references;
        // reservations remain charged. No auto-reconciliation or dual-write.
        drop(store);
        let mut store = PgMetadataStore::connect_fixture(port, password.as_bytes(), false).unwrap();
        let ta = store.authenticate(&a, PASS_A).unwrap();
        let (_, blob_id, size, hash) = store.download_info(&ta, &file).unwrap();
        assert_eq!(blobs.read_verified(&blob_id, size, &hash).unwrap(), data);
        let total: i64 = store
            .db
            .query_one(
                "SELECT coalesce(sum(expected_bytes),0)::bigint FROM homecloud.uploads",
                &[],
            )
            .unwrap()
            .get(0);
        assert_eq!(total, MAX_GLOBAL_BYTES as i64);

        // Tampering with the version marker or schema deterministically refuses.
        store.db.execute("UPDATE homecloud.schema_version SET migration_sha256=repeat('0',64) WHERE version=2",&[]).unwrap();
        assert!(PgMetadataStore::connect_fixture(port, password.as_bytes(), false).is_err());
        store
            .db
            .execute(
                "UPDATE homecloud.schema_version SET migration_sha256=$1 WHERE version=2",
                &[&hash_hex(MIGRATIONS[1].as_bytes())],
            )
            .unwrap();
        store
            .db
            .batch_execute("CREATE TABLE homecloud.unexpected(value text)")
            .unwrap();
        assert!(PgMetadataStore::connect_fixture(port, password.as_bytes(), false).is_err());
    }
}
