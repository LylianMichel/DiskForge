//! Contrats métier purs : aucune opération système, aucune dépendance externe.
mod aggregates;
mod duplicates;
pub mod fileforge;
pub use aggregates::{
    aggregate_entries, FolderAggregate, ScanAggregates, SizeTotals, TypeAggregate,
};
pub use duplicates::{group_duplicate_candidates, CandidateGroup};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub id: String,
    pub root: String,
    pub free: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStatus {
    Pending,
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub id: String,
    pub path: String,
    pub status: ScanStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: Option<u64>,
    /// Secondes depuis l'époque Unix (UTC).
    pub mtime: Option<i64>,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    pub hash: String,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveStatus {
    Planned,
    Copying,
    Verified,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePlan {
    pub src: String,
    pub dst: String,
    pub status: MoveStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferJournal {
    pub action: String,
    pub hash: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    InvalidPath,
    SizeUnknown,
    SizeOverflow,
    AccessDenied,
    Cancelled,
    Unavailable,
}

/// Total logique des seuls fichiers ordinaires. Un inconnu n'est pas zéro.
pub fn total_file_size(entries: &[Entry]) -> Result<u64, DomainError> {
    entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::File)
        .try_fold(0u64, |sum, entry| {
            if entry.path.trim().is_empty() {
                return Err(DomainError::InvalidPath);
            }
            sum.checked_add(entry.size.ok_or(DomainError::SizeUnknown)?)
                .ok_or(DomainError::SizeOverflow)
        })
}

pub trait Inventory {
    fn volumes(&self) -> Result<Vec<Volume>, DomainError>;
    /// Aperçu en lecture seule ; un futur adaptateur devra appliquer la politique de chemins.
    fn entries(&self, scan: &Scan) -> Result<Vec<Entry>, DomainError>;
}

pub struct FixtureInventory;

impl Inventory for FixtureInventory {
    fn volumes(&self) -> Result<Vec<Volume>, DomainError> {
        Ok(vec![
            Volume {
                id: "demo-a".into(),
                root: "DEMO/A".into(),
                free: Some(10_000_000_000),
            },
            Volume {
                id: "demo-b".into(),
                root: "DEMO/B".into(),
                free: Some(400_000_000_000),
            },
        ])
    }

    fn entries(&self, scan: &Scan) -> Result<Vec<Entry>, DomainError> {
        if scan.path != "DEMO/A" {
            return Err(DomainError::InvalidPath);
        }
        Ok([("a.txt", 3), ("b.txt", 5), ("c.txt", 7)]
            .iter()
            .map(|(name, size)| Entry {
                path: format!("DEMO/A/{name}"),
                size: Some(*size),
                mtime: None,
                kind: EntryKind::File,
            })
            .collect())
    }
}

pub mod syncforge;

// Préparations facultatives, sans acquisition système.
pub mod application_inventory;
pub mod storage_health;
