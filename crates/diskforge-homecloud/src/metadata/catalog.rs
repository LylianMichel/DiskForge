//! Owner-scoped direct-child catalog, literal search and stable revision.
use super::{
    organization::{confirm_parent, revision, OrganizationError},
    MetadataStore,
};
use diskforge_domain::homecloud::contract::{AccountId, DisplayName, FileId, FolderId};
use rusqlite::{params, OptionalExtension, TransactionBehavior};

const MAX_PAGE: u64 = 64;
const MAX_OFFSET: u64 = 4096;
const ENTRIES:&str="WITH entries AS (
 SELECT 'folder' AS kind,id,label,label_key,revision,NULL AS size FROM folders WHERE owner=?1 AND parent IS ?2
 UNION ALL
 SELECT 'file',f.id,f.label,f.label_key,f.revision,f.size_bytes FROM files f INNER JOIN folders d ON d.id=f.folder WHERE d.owner=?1 AND f.folder IS ?2 AND f.trashed=0
)";
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CatalogRef {
    Folder(FolderId),
    File(FileId),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogItem {
    pub reference: CatalogRef,
    pub label: DisplayName,
    pub revision: u64,
    pub size_bytes: Option<u64>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogPage {
    pub revision: u64,
    pub offset: u64,
    pub total: u64,
    pub items: Vec<CatalogItem>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogRequest {
    pub parent: Option<FolderId>,
    pub query: String,
    pub offset: u64,
    pub limit: u64,
    pub expected_revision: Option<u64>,
}

impl MetadataStore {
    pub(crate) fn browse(
        &mut self,
        owner: &AccountId,
        request: &CatalogRequest,
    ) -> Result<CatalogPage, OrganizationError> {
        if request.limit == 0
            || request.limit > MAX_PAGE
            || request.offset > MAX_OFFSET
            || (request.offset > 0 && request.expected_revision.is_none())
            || request.query.len() > 64
            || !request
                .query
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b'.'))
        {
            return Err(OrganizationError::Refused);
        }
        let query = request.query.trim().to_ascii_lowercase();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(|_| OrganizationError::Unavailable)?;
        confirm_parent(&tx, owner, request.parent.as_ref(), None)?;
        let observed: Option<i64> = tx
            .query_row(
                "SELECT revision FROM catalog_revisions WHERE owner=?1",
                [owner.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| OrganizationError::Unavailable)?;
        let current = revision(observed.ok_or(OrganizationError::Refused)?)?;
        if request.expected_revision.is_some_and(|r| r != current) {
            return Err(OrganizationError::Stale);
        }
        let parent = request.parent.as_ref().map(FolderId::as_str);
        let count_sql =
            format!("{ENTRIES} SELECT count(*) FROM entries WHERE instr(label_key,?3)>0");
        let raw_total: i64 = tx
            .query_row(&count_sql, params![owner.as_str(), parent, query], |r| {
                r.get(0)
            })
            .map_err(|_| OrganizationError::Unavailable)?;
        let total = u64::try_from(raw_total).map_err(|_| OrganizationError::Unavailable)?;
        if total > MAX_OFFSET || request.offset > total {
            return Err(OrganizationError::Limit);
        }
        let select_sql=format!("{ENTRIES} SELECT kind,id,label,revision,size FROM entries WHERE instr(label_key,?3)>0 ORDER BY label_key COLLATE BINARY,kind,id LIMIT ?4 OFFSET ?5");
        let mut stmt = tx
            .prepare(&select_sql)
            .map_err(|_| OrganizationError::Unavailable)?;
        let mut rows = stmt
            .query(params![
                owner.as_str(),
                parent,
                query,
                request.limit as i64,
                request.offset as i64
            ])
            .map_err(|_| OrganizationError::Unavailable)?;
        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(|_| OrganizationError::Unavailable)? {
            let kind: String = row.get(0).map_err(|_| OrganizationError::Unavailable)?;
            let id: String = row.get(1).map_err(|_| OrganizationError::Unavailable)?;
            let label: String = row.get(2).map_err(|_| OrganizationError::Unavailable)?;
            let r: i64 = row.get(3).map_err(|_| OrganizationError::Unavailable)?;
            let size: Option<i64> = row.get(4).map_err(|_| OrganizationError::Unavailable)?;
            let reference = match kind.as_str() {
                "folder" => CatalogRef::Folder(
                    FolderId::new(&id).map_err(|_| OrganizationError::Unavailable)?,
                ),
                "file" => {
                    CatalogRef::File(FileId::new(&id).map_err(|_| OrganizationError::Unavailable)?)
                }
                _ => return Err(OrganizationError::Unavailable),
            };
            let size_bytes = size
                .map(u64::try_from)
                .transpose()
                .map_err(|_| OrganizationError::Unavailable)?;
            if size_bytes
                .is_some_and(|n| n > diskforge_domain::syncforge::sync_contract::MAX_SAFE_INTEGER)
            {
                return Err(OrganizationError::Unavailable);
            }
            items.push(CatalogItem {
                reference,
                label: DisplayName::new(&label).map_err(|_| OrganizationError::Unavailable)?,
                revision: revision(r)?,
                size_bytes,
            });
        }
        drop(rows);
        drop(stmt);
        tx.commit().map_err(|_| OrganizationError::Unavailable)?;
        Ok(CatalogPage {
            revision: current,
            offset: request.offset,
            total,
            items,
        })
    }
}
