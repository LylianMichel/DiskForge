//! Aggregations over observed metadata, without touching the filesystem.
use crate::{DomainError, Entry, EntryKind};
use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeTotals {
    pub file_count: usize,
    /// Sum of known logical sizes, None if arithmetic overflowed.
    pub known_bytes: Option<u64>,
    pub unknown_size_count: usize,
}

impl Default for SizeTotals {
    fn default() -> Self {
        Self {
            file_count: 0,
            known_bytes: Some(0),
            unknown_size_count: 0,
        }
    }
}

impl SizeTotals {
    /// Unknown sizes are never silently counted as zero.
    pub fn logical_bytes(&self) -> Option<u64> {
        (self.unknown_size_count == 0)
            .then_some(self.known_bytes)
            .flatten()
    }

    fn add_file(&mut self, size: Option<u64>) {
        self.file_count += 1;
        if let Some(size) = size {
            self.known_bytes = self.known_bytes.and_then(|total| total.checked_add(size));
        } else {
            self.unknown_size_count += 1;
        }
    }

    fn combine(&mut self, other: Self) {
        self.file_count += other.file_count;
        self.unknown_size_count += other.unknown_size_count;
        self.known_bytes = self
            .known_bytes
            .zip(other.known_bytes)
            .and_then(|(left, right)| left.checked_add(right));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderAggregate {
    pub path: PathBuf,
    /// Recursive logical totals, including the files of child directories.
    pub totals: SizeTotals,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAggregate {
    /// Lowercase extension without a dot; None for extensionless files.
    pub extension: Option<String>,
    pub totals: SizeTotals,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanAggregates {
    pub folders: Vec<FolderAggregate>,
    pub types: Vec<TypeAggregate>,
}

/// Computes recursive folder totals and extension totals from all observed entries.
/// Partial scans describe observed files only; callers must retain the scan's
/// completeness flag. No allocated/recoverable bytes are inferred.
pub fn aggregate_entries(root: &Path, entries: &[Entry]) -> Result<ScanAggregates, DomainError> {
    if !root.components().any(|c| matches!(c, Component::Normal(_)))
        || root
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(DomainError::InvalidPath);
    }

    let mut folders = BTreeMap::<PathBuf, SizeTotals>::new();
    let mut types = BTreeMap::<Option<String>, SizeTotals>::new();
    let mut seen = HashMap::<&Path, EntryKind>::new();
    folders.insert(root.to_owned(), SizeTotals::default());

    for entry in entries {
        let path = Path::new(&entry.path);
        let relative = path
            .strip_prefix(root)
            .map_err(|_| DomainError::InvalidPath)?;
        if entry.path.trim().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || (relative.as_os_str().is_empty() && entry.kind != EntryKind::Directory)
            || seen.insert(path, entry.kind).is_some()
        {
            return Err(DomainError::InvalidPath);
        }
        let folder = match entry.kind {
            EntryKind::Directory => path,
            EntryKind::File => {
                let parent = path.parent().ok_or(DomainError::InvalidPath)?;
                folders
                    .entry(parent.to_owned())
                    .or_default()
                    .add_file(entry.size);
                let extension = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .filter(|ext| !ext.is_empty())
                    .map(str::to_lowercase);
                types.entry(extension).or_default().add_file(entry.size);
                parent
            }
            EntryKind::Symlink | EntryKind::Unknown => continue,
        };
        // Build missing ancestors (fixtures may omit directory entries). Stop
        // early once a previously registered ancestor is reached.
        let mut current = folder;
        loop {
            let inserted = !folders.contains_key(current);
            folders.entry(current.to_owned()).or_default();
            if current == root {
                break;
            }
            current = current.parent().ok_or(DomainError::InvalidPath)?;
            if !inserted && folders.contains_key(current) {
                break;
            }
        }
    }

    // Reject metadata claiming that a file/link is itself a directory.
    if folders.keys().any(|path| {
        seen.get(path.as_path())
            .is_some_and(|kind| *kind != EntryKind::Directory)
    }) {
        return Err(DomainError::InvalidPath);
    }

    // Sort deepest first so each subtree contributes exactly once to its parent.
    let mut ordered: Vec<PathBuf> = folders.keys().cloned().collect();
    ordered.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for path in ordered {
        if path == root {
            continue;
        }
        let total = folders[&path];
        let parent = path.parent().ok_or(DomainError::InvalidPath)?;
        folders
            .get_mut(parent)
            .ok_or(DomainError::InvalidPath)?
            .combine(total);
    }

    Ok(ScanAggregates {
        folders: folders
            .into_iter()
            .map(|(path, totals)| FolderAggregate { path, totals })
            .collect(),
        types: types
            .into_iter()
            .map(|(extension, totals)| TypeAggregate { extension, totals })
            .collect(),
    })
}
