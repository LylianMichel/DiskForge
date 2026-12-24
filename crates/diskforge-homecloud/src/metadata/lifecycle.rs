//! Version and logical-trash metadata only. Immutable blobs stay charged.
use super::{
    organization::{revision, verify_committed_versions, FileObservation, OrganizationError},
    MetadataStore,
};
use diskforge_domain::homecloud::contract::{AccountId, DisplayName, FileId, FolderId, VersionId};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionObservation {
    pub id: VersionId,
    pub ordinal: u64,
    pub size_bytes: Option<u64>,
    pub current: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrashObservation {
    pub file: FileObservation,
}

pub(super) fn observe_any(
    db: &Connection,
    owner: &AccountId,
    id: &FileId,
) -> Result<(FileObservation, bool), OrganizationError> {
    let row:Option<(String,String,i64,i64)>=db.query_row("SELECT f.folder,f.label,f.revision,f.trashed FROM files f INNER JOIN folders d ON d.id=f.folder WHERE f.id=?1 AND d.owner=?2",params![id.as_str(),owner.as_str()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|_|OrganizationError::Unavailable)?;
    let (folder, label, raw_revision, trashed) = row.ok_or(OrganizationError::Refused)?;
    if !(0..=1).contains(&trashed) {
        return Err(OrganizationError::Unavailable);
    }
    Ok((
        FileObservation {
            id: id.clone(),
            folder: FolderId::new(&folder).map_err(|_| OrganizationError::Unavailable)?,
            label: DisplayName::new(&label).map_err(|_| OrganizationError::Unavailable)?,
            revision: revision(raw_revision)?,
        },
        trashed == 1,
    ))
}

impl MetadataStore {
    pub(crate) fn list_versions(
        &self,
        owner: &AccountId,
        file: &FileId,
    ) -> Result<Vec<VersionObservation>, OrganizationError> {
        let (observation, _) = observe_any(&self.db, owner, file)?;
        verify_committed_versions(&self.db, owner, &observation)?;
        let mut stmt=self.db.prepare("SELECT v.id,v.ordinal,v.size_bytes,CASE WHEN v.id=f.current_version THEN 1 ELSE 0 END FROM versions v INNER JOIN files f ON f.id=v.file_id WHERE f.id=?1 ORDER BY v.ordinal LIMIT 65").map_err(|_|OrganizationError::Unavailable)?;
        let mut rows = stmt
            .query([file.as_str()])
            .map_err(|_| OrganizationError::Unavailable)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| OrganizationError::Unavailable)? {
            if result.len() >= 64 {
                return Err(OrganizationError::Limit);
            }
            let id: String = row.get(0).map_err(|_| OrganizationError::Unavailable)?;
            let ordinal: i64 = row.get(1).map_err(|_| OrganizationError::Unavailable)?;
            let bytes: Option<i64> = row.get(2).map_err(|_| OrganizationError::Unavailable)?;
            let current: i64 = row.get(3).map_err(|_| OrganizationError::Unavailable)?;
            let size_bytes = bytes
                .map(u64::try_from)
                .transpose()
                .map_err(|_| OrganizationError::Unavailable)?;
            result.push(VersionObservation {
                id: VersionId::new(&id).map_err(|_| OrganizationError::Unavailable)?,
                ordinal: u64::try_from(ordinal).map_err(|_| OrganizationError::Unavailable)?,
                size_bytes,
                current: current == 1,
            });
        }
        Ok(result)
    }

    pub(crate) fn list_trash(
        &self,
        owner: &AccountId,
    ) -> Result<Vec<TrashObservation>, OrganizationError> {
        let mut stmt=self.db.prepare("SELECT f.id FROM files f INNER JOIN folders d ON d.id=f.folder WHERE d.owner=?1 AND f.trashed=1 ORDER BY f.id LIMIT 129").map_err(|_|OrganizationError::Unavailable)?;
        let mut rows = stmt
            .query([owner.as_str()])
            .map_err(|_| OrganizationError::Unavailable)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| OrganizationError::Unavailable)? {
            if result.len() >= 128 {
                return Err(OrganizationError::Limit);
            }
            let id: String = row.get(0).map_err(|_| OrganizationError::Unavailable)?;
            let id = FileId::new(&id).map_err(|_| OrganizationError::Unavailable)?;
            let (file, trashed) = observe_any(&self.db, owner, &id)?;
            if !trashed {
                return Err(OrganizationError::Refused);
            }
            result.push(TrashObservation { file });
        }
        Ok(result)
    }

    pub(crate) fn trash_file(
        &mut self,
        owner: &AccountId,
        id: &FileId,
        expected: u64,
        confirmed: bool,
    ) -> Result<TrashObservation, OrganizationError> {
        if !confirmed {
            return Err(OrganizationError::Refused);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OrganizationError::Unavailable)?;
        let (before, trashed) = observe_any(&tx, owner, id)?;
        if trashed {
            return Err(OrganizationError::Refused);
        }
        if before.revision != expected {
            return Err(OrganizationError::Stale);
        }
        verify_committed_versions(&tx, owner, &before)?;
        // Tombstone key is outside DisplayName alphabet. It releases the
        // live namespace without deleting a file, version, blob or quota row.
        let key = format!("@trash-{}", id.as_str());
        let changed=tx.execute("UPDATE files SET trashed=1,label_key=?1,revision=revision+1 WHERE id=?2 AND trashed=0 AND revision=?3", params![key,id.as_str(),expected as i64]).map_err(|_|OrganizationError::Refused)?;
        if changed != 1 {
            return Err(OrganizationError::Stale);
        }
        let (file, trashed) = observe_any(&tx, owner, id)?;
        if !trashed {
            return Err(OrganizationError::Unavailable);
        }
        tx.commit().map_err(|_| OrganizationError::Unavailable)?;
        Ok(TrashObservation { file })
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn commit_new_version(
        &mut self,
        owner: &AccountId,
        file: &FileId,
        expected: u64,
        version: &VersionId,
        verified: crate::blob_store::VerifiedBlob,
    ) -> Result<(), OrganizationError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OrganizationError::Unavailable)?;
        let (before, trashed) = observe_any(&tx, owner, file)?;
        if trashed {
            return Err(OrganizationError::Refused);
        }
        if before.revision != expected {
            return Err(OrganizationError::Stale);
        }
        verify_committed_versions(&tx, owner, &before)?;
        let charge:Option<i64>=tx.query_row("SELECT expected_bytes FROM uploads WHERE blob_id=?1 AND owner=?2 AND folder=?3 AND state='reserved'",params![verified.id().as_str(),owner.as_str(),before.folder.as_str()],|r|r.get(0)).optional().map_err(|_|OrganizationError::Unavailable)?;
        if charge != Some(verified.bytes() as i64) {
            return Err(OrganizationError::Refused);
        }
        let max: i64 = tx
            .query_row(
                "SELECT coalesce(max(ordinal),0) FROM versions WHERE file_id=?1",
                [file.as_str()],
                |r| r.get(0),
            )
            .map_err(|_| OrganizationError::Unavailable)?;
        if !(1..64).contains(&max) {
            return Err(OrganizationError::Limit);
        }
        tx.execute("INSERT INTO versions(id,file_id,blob_id,hash_label,size_bytes,ordinal) VALUES (?1,?2,?3,?4,?5,?6)",params![version.as_str(),file.as_str(),verified.id().as_str(),verified.hash().as_str(),verified.bytes() as i64,max+1]).map_err(|_|OrganizationError::Refused)?;
        let changed=tx.execute("UPDATE files SET current_version=?1,size_bytes=?2,revision=revision+1 WHERE id=?3 AND revision=?4 AND trashed=0",params![version.as_str(),verified.bytes() as i64,file.as_str(),expected as i64]).map_err(|_|OrganizationError::Refused)?;
        if changed != 1 {
            return Err(OrganizationError::Stale);
        }
        let changed=tx.execute("UPDATE uploads SET state='committed' WHERE blob_id=?1 AND owner=?2 AND state='reserved'",params![verified.id().as_str(),owner.as_str()]).map_err(|_|OrganizationError::Unavailable)?;
        if changed != 1 {
            return Err(OrganizationError::Unavailable);
        }
        tx.commit().map_err(|_| OrganizationError::Unavailable)
    }
}
