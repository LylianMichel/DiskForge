//! Metadata organization; no path resolution, blob movement or deletion.
use super::MetadataStore;
use diskforge_domain::homecloud::contract::{AccountId, DisplayName, FileId, FolderId};
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrganizationError {
    Refused,
    Collision,
    Stale,
    Limit,
    Unavailable,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderObservation {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub label: DisplayName,
    pub revision: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileObservation {
    pub id: FileId,
    pub folder: FolderId,
    pub label: DisplayName,
    pub revision: u64,
}

pub(super) fn revision(raw: i64) -> Result<u64, OrganizationError> {
    let v = u64::try_from(raw).map_err(|_| OrganizationError::Unavailable)?;
    if v == 0 || v > diskforge_domain::syncforge::sync_contract::MAX_SAFE_INTEGER {
        return Err(OrganizationError::Unavailable);
    }
    Ok(v)
}
pub(super) fn folder_observation(
    db: &Connection,
    owner: &AccountId,
    id: &FolderId,
) -> Result<FolderObservation, OrganizationError> {
    let row: Option<(Option<String>, String, i64)> = db
        .query_row(
            "SELECT parent,label,revision FROM folders WHERE id=?1 AND owner=?2",
            params![id.as_str(), owner.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|_| OrganizationError::Unavailable)?;
    let (parent, label, r) = row.ok_or(OrganizationError::Refused)?;
    Ok(FolderObservation {
        id: id.clone(),
        parent: parent
            .map(|v| FolderId::new(&v))
            .transpose()
            .map_err(|_| OrganizationError::Unavailable)?,
        label: DisplayName::new(&label).map_err(|_| OrganizationError::Unavailable)?,
        revision: revision(r)?,
    })
}
pub(super) fn file_observation(
    db: &Connection,
    owner: &AccountId,
    id: &FileId,
) -> Result<FileObservation, OrganizationError> {
    let row:Option<(String,String,i64)>=db.query_row("SELECT f.folder,f.label,f.revision FROM files f INNER JOIN folders d ON d.id=f.folder WHERE f.id=?1 AND d.owner=?2 AND f.trashed=0",params![id.as_str(),owner.as_str()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_|OrganizationError::Unavailable)?;
    let (folder, label, r) = row.ok_or(OrganizationError::Refused)?;
    Ok(FileObservation {
        id: id.clone(),
        folder: FolderId::new(&folder).map_err(|_| OrganizationError::Unavailable)?,
        label: DisplayName::new(&label).map_err(|_| OrganizationError::Unavailable)?,
        revision: revision(r)?,
    })
}
pub(super) fn confirm_parent(
    db: &Connection,
    owner: &AccountId,
    parent: Option<&FolderId>,
    moving: Option<&FolderId>,
) -> Result<(), OrganizationError> {
    let mut cursor = parent.cloned();
    let mut seen = BTreeSet::new();
    while let Some(id) = cursor {
        if moving == Some(&id) || !seen.insert(id.clone()) {
            return Err(OrganizationError::Refused);
        }
        if seen.len() > 64 {
            return Err(OrganizationError::Limit);
        }
        cursor = folder_observation(db, owner, &id)?.parent;
    }
    Ok(())
}
pub(super) fn check_collision(
    db: &Connection,
    owner: &AccountId,
    parent: Option<&FolderId>,
    label: &DisplayName,
    except_folder: Option<&FolderId>,
    except_file: Option<&FileId>,
) -> Result<(), OrganizationError> {
    let key = label.as_str().to_ascii_lowercase();
    let folder:Option<u8>=db.query_row("SELECT 1 FROM folders WHERE owner=?1 AND parent IS ?2 AND label_key=?3 AND (?4 IS NULL OR id<>?4) LIMIT 1",params![owner.as_str(),parent.map(FolderId::as_str),key,except_folder.map(FolderId::as_str)],|r|r.get(0)).optional().map_err(|_|OrganizationError::Unavailable)?;
    if folder.is_some() {
        return Err(OrganizationError::Collision);
    }
    if let Some(parent) = parent {
        let file:Option<u8>=db.query_row("SELECT 1 FROM files f INNER JOIN folders d ON d.id=f.folder WHERE d.owner=?1 AND f.folder=?2 AND f.trashed=0 AND f.label_key=?3 AND (?4 IS NULL OR f.id<>?4) LIMIT 1",params![owner.as_str(),parent.as_str(),key,except_file.map(FileId::as_str)],|r|r.get(0)).optional().map_err(|_|OrganizationError::Unavailable)?;
        if file.is_some() {
            return Err(OrganizationError::Collision);
        }
    }
    Ok(())
}
pub(super) fn verify_committed_versions(
    db: &Connection,
    owner: &AccountId,
    file: &FileObservation,
) -> Result<(), OrganizationError> {
    let (total,committed):(i64,i64)=db.query_row("SELECT count(*),coalesce(sum(CASE WHEN u.state='committed' AND u.owner=?2 AND u.folder=?3 THEN 1 ELSE 0 END),0) FROM versions v LEFT JOIN uploads u ON u.blob_id=v.blob_id WHERE v.file_id=?1",params![file.id.as_str(),owner.as_str(),file.folder.as_str()],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|OrganizationError::Unavailable)?;
    if total < 1 || total != committed {
        return Err(OrganizationError::Refused);
    }
    Ok(())
}
impl MetadataStore {
    pub(crate) fn observe_folder(
        &self,
        owner: &AccountId,
        id: &FolderId,
    ) -> Result<FolderObservation, OrganizationError> {
        folder_observation(&self.db, owner, id)
    }
    pub(crate) fn observe_file(
        &self,
        owner: &AccountId,
        id: &FileId,
    ) -> Result<FileObservation, OrganizationError> {
        file_observation(&self.db, owner, id)
    }
    pub(crate) fn create_folder(
        &mut self,
        owner: &AccountId,
        parent: Option<&FolderId>,
        label: &DisplayName,
    ) -> Result<FolderObservation, OrganizationError> {
        let mut random = [0u8; 16];
        OsRng
            .try_fill_bytes(&mut random)
            .map_err(|_| OrganizationError::Unavailable)?;
        let text: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let id = FolderId::new(&text).map_err(|_| OrganizationError::Unavailable)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OrganizationError::Unavailable)?;
        let exists: Option<u8> = tx
            .query_row(
                "SELECT 1 FROM metadata_accounts WHERE id=?1",
                [owner.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| OrganizationError::Unavailable)?;
        if exists.is_none() {
            return Err(OrganizationError::Refused);
        }
        confirm_parent(&tx, owner, parent, None)?;
        check_collision(&tx, owner, parent, label, None, None)?;
        let count: i64 = tx
            .query_row(
                "SELECT count(*) FROM folders WHERE owner=?1",
                [owner.as_str()],
                |r| r.get(0),
            )
            .map_err(|_| OrganizationError::Unavailable)?;
        if count >= 1024 {
            return Err(OrganizationError::Limit);
        }
        tx.execute(
            "INSERT INTO folders(id,owner,parent,label,label_key) VALUES (?1,?2,?3,?4,?5)",
            params![
                id.as_str(),
                owner.as_str(),
                parent.map(FolderId::as_str),
                label.as_str(),
                label.as_str().to_ascii_lowercase()
            ],
        )
        .map_err(|_| OrganizationError::Refused)?;
        let result = folder_observation(&tx, owner, &id)?;
        tx.commit().map_err(|_| OrganizationError::Unavailable)?;
        Ok(result)
    }
    pub(crate) fn organize_folder(
        &mut self,
        owner: &AccountId,
        id: &FolderId,
        expected: u64,
        target: Option<&FolderId>,
        label: &DisplayName,
    ) -> Result<FolderObservation, OrganizationError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OrganizationError::Unavailable)?;
        let before = folder_observation(&tx, owner, id)?;
        if before.revision != expected {
            return Err(OrganizationError::Stale);
        }
        confirm_parent(&tx, owner, target, Some(id))?;
        check_collision(&tx, owner, target, label, Some(id), None)?;
        if before.parent.as_ref() == target && before.label == *label {
            return Ok(before);
        }
        let changed=tx.execute("UPDATE folders SET parent=?1,label=?2,label_key=?3,revision=revision+1 WHERE id=?4 AND owner=?5 AND revision=?6",params![target.map(FolderId::as_str),label.as_str(),label.as_str().to_ascii_lowercase(),id.as_str(),owner.as_str(),expected as i64]).map_err(|_|OrganizationError::Refused)?;
        if changed != 1 {
            return Err(OrganizationError::Stale);
        }
        let result = folder_observation(&tx, owner, id)?;
        tx.commit().map_err(|_| OrganizationError::Unavailable)?;
        Ok(result)
    }
    pub(crate) fn organize_file(
        &mut self,
        owner: &AccountId,
        id: &FileId,
        expected: u64,
        target: &FolderId,
        label: &DisplayName,
    ) -> Result<FileObservation, OrganizationError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OrganizationError::Unavailable)?;
        let before = file_observation(&tx, owner, id)?;
        if before.revision != expected {
            return Err(OrganizationError::Stale);
        }
        confirm_parent(&tx, owner, Some(target), None)?;
        check_collision(&tx, owner, Some(target), label, None, Some(id))?;
        verify_committed_versions(&tx, owner, &before)?;
        if before.folder == *target && before.label == *label {
            return Ok(before);
        }
        tx.execute("UPDATE uploads SET folder=?1 WHERE owner=?2 AND folder=?3 AND state='committed' AND blob_id IN (SELECT blob_id FROM versions WHERE file_id=?4)",params![target.as_str(),owner.as_str(),before.folder.as_str(),id.as_str()]).map_err(|_|OrganizationError::Refused)?;
        let changed=tx.execute("UPDATE files SET folder=?1,label=?2,label_key=?3,revision=revision+1 WHERE id=?4 AND revision=?5",params![target.as_str(),label.as_str(),label.as_str().to_ascii_lowercase(),id.as_str(),expected as i64]).map_err(|_|OrganizationError::Refused)?;
        if changed != 1 {
            return Err(OrganizationError::Stale);
        }
        let result = file_observation(&tx, owner, id)?;
        tx.commit().map_err(|_| OrganizationError::Unavailable)?;
        Ok(result)
    }
}
