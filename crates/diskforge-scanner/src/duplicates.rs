//! Vérification en lecture seule des candidats issus d'un scan natif.
use super::{
    excluded_metadata, io_issue, make_entry, open_selected_root, safe_child_dir, CancellationToken,
    ScanIssueKind, ScanReport,
};
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, Metadata, OpenOptions};
use diskforge_domain::{group_duplicate_candidates, Entry, EntryKind, ScanStatus};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Component, Path},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub struct HashLimits {
    pub max_bytes: u64,
    pub max_duration: Duration,
}
impl Default for HashLimits {
    fn default() -> Self {
        Self {
            max_bytes: 16 * 1024 * 1024 * 1024,
            max_duration: Duration::from_secs(120),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashIssueKind {
    InvalidInventory,
    Filesystem(ScanIssueKind),
    Changed,
    Cancelled,
    Limit,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashIssue {
    pub path: String,
    pub kind: HashIssueKind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedGroup {
    pub size: u64,
    pub sha256: String,
    pub paths: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateReport {
    /// False si le scan ou la vérification n'est pas exhaustif.
    pub complete: bool,
    pub candidate_count: usize,
    pub hashed_count: usize,
    pub groups: Vec<VerifiedGroup>,
    pub issues: Vec<HashIssue>,
}

/// Ne lit que les fichiers ordinaires de même taille présents dans le rapport.
/// À appeler exclusivement depuis un worker natif, après une action explicite.
/// Un résultat indique une égalité de taille et de SHA-256 observée, et non
/// une autorisation de suppression. Les chemins physiques liés ne permettent
/// pas de déduire une économie de stockage.
pub fn verify_duplicates(
    report: &ScanReport,
    limits: HashLimits,
    cancel: &CancellationToken,
) -> DuplicateReport {
    let mut result = DuplicateReport {
        complete: report.complete,
        candidate_count: 0,
        hashed_count: 0,
        groups: vec![],
        issues: vec![],
    };
    let root_text = report.root.to_string_lossy().into_owned();
    let issue = |r: &mut DuplicateReport, path: String, kind| {
        r.complete = false;
        r.issues.push(HashIssue { path, kind });
    };
    if report.status != ScanStatus::Completed {
        issue(&mut result, root_text, HashIssueKind::InvalidInventory);
        return result;
    }
    let groups = match group_duplicate_candidates(&report.root, &report.entries) {
        Ok(groups) => groups,
        Err(_) => {
            issue(&mut result, root_text, HashIssueKind::InvalidInventory);
            return result;
        }
    };
    result.candidate_count = groups.iter().map(|g| g.files.len()).sum();
    let mut budget = Budget {
        remaining: limits.max_bytes.min(128 * 1024 * 1024 * 1024),
        duration: limits.max_duration.min(Duration::from_secs(600)),
        started: Instant::now(),
        cancel,
    };
    if let Err(kind) = budget.check() {
        issue(&mut result, root_text, kind);
        return result;
    }
    let root = match open_selected_root(&report.root) {
        Ok(root) => root,
        Err(kind) => {
            issue(&mut result, root_text, HashIssueKind::Filesystem(kind));
            return result;
        }
    };
    for group in groups {
        let mut verified = BTreeMap::<String, Vec<String>>::new();
        let mut interrupted = false;
        for entry in group.files {
            match hash_file(&root, &report.root, &entry, &mut budget) {
                Ok(hash) => {
                    result.hashed_count += 1;
                    verified.entry(hash).or_default().push(entry.path);
                }
                Err(kind) => {
                    issue(&mut result, entry.path, kind);
                    if matches!(kind, HashIssueKind::Cancelled | HashIssueKind::Limit) {
                        interrupted = true;
                        break;
                    }
                }
            }
        }
        // Aucun groupe partiellement calculé n'est présenté comme vérification complète.
        if interrupted {
            break;
        }
        result.groups.extend(
            verified
                .into_iter()
                .filter(|(_, paths)| paths.len() > 1)
                .map(|(sha256, paths)| VerifiedGroup {
                    size: group.size,
                    sha256,
                    paths,
                }),
        );
    }
    result
}

struct Budget<'a> {
    remaining: u64,
    duration: Duration,
    started: Instant,
    cancel: &'a CancellationToken,
}
impl Budget<'_> {
    fn check(&self) -> Result<(), HashIssueKind> {
        if self.cancel.is_cancelled() {
            Err(HashIssueKind::Cancelled)
        } else if self.started.elapsed() >= self.duration {
            Err(HashIssueKind::Limit)
        } else {
            Ok(())
        }
    }
}
fn fs_issue(e: std::io::Error) -> HashIssueKind {
    HashIssueKind::Filesystem(io_issue(e))
}
fn safe_metadata(meta: &Metadata, entry: &Entry) -> Result<(), HashIssueKind> {
    if let Some(kind) = excluded_metadata(meta) {
        return Err(HashIssueKind::Filesystem(kind));
    }
    if !meta.is_file()
        || Some(meta.len()) != entry.size
        || make_entry(&entry.path, meta, EntryKind::File).mtime != entry.mtime
        || meta.modified().is_err()
    {
        return Err(HashIssueKind::Changed);
    }
    Ok(())
}
fn same_metadata(a: &Metadata, b: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        if a.dev() != b.dev()
            || a.ino() != b.ino()
            || a.ctime() != b.ctime()
            || a.ctime_nsec() != b.ctime_nsec()
        {
            return false;
        }
    }
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}
fn hash_file(
    root: &Dir,
    root_path: &Path,
    entry: &Entry,
    budget: &mut Budget<'_>,
) -> Result<String, HashIssueKind> {
    budget.check()?;
    let expected = entry.size.ok_or(HashIssueKind::InvalidInventory)?;
    if expected > budget.remaining {
        return Err(HashIssueKind::Limit);
    }
    let relative = Path::new(&entry.path)
        .strip_prefix(root_path)
        .map_err(|_| HashIssueKind::InvalidInventory)?;
    let mut parts = relative.components().peekable();
    let mut directory = root.try_clone().map_err(fs_issue)?;
    #[cfg(unix)]
    let root_device = {
        use cap_std::fs::MetadataExt;
        root.dir_metadata().map_err(fs_issue)?.dev()
    };
    let name = loop {
        budget.check()?;
        let Some(Component::Normal(name)) = parts.next() else {
            return Err(HashIssueKind::InvalidInventory);
        };
        if parts.peek().is_none() {
            break name;
        }
        directory = safe_child_dir(&directory, name).map_err(HashIssueKind::Filesystem)?;
        #[cfg(unix)]
        {
            use cap_std::fs::MetadataExt;
            if directory.dir_metadata().map_err(fs_issue)?.dev() != root_device {
                return Err(HashIssueKind::Filesystem(ScanIssueKind::MountSkipped));
            }
        }
    };
    let before = directory.symlink_metadata(name).map_err(fs_issue)?;
    safe_metadata(&before, entry)?;
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    let mut file = directory.open_with(name, &options).map_err(fs_issue)?;
    let opened = file.metadata().map_err(fs_issue)?;
    safe_metadata(&opened, entry)?;
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        if opened.dev() != root_device {
            return Err(HashIssueKind::Filesystem(ScanIssueKind::MountSkipped));
        }
    }
    if !same_metadata(&before, &opened) {
        return Err(HashIssueKind::Changed);
    }
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut remaining = expected;
    while remaining > 0 {
        budget.check()?;
        let count = buffer.len().min(remaining.min(usize::MAX as u64) as usize);
        let read = file.read(&mut buffer[..count]).map_err(fs_issue)?;
        if read == 0 {
            return Err(HashIssueKind::Changed);
        }
        remaining -= read as u64;
        budget.remaining -= read as u64;
        digest.update(&buffer[..read]);
    }
    budget.check()?;
    // Recontrôler le fichier ouvert ET son nom, avant de conserver le résultat.
    let after = file.metadata().map_err(fs_issue)?;
    let named = directory.symlink_metadata(name).map_err(fs_issue)?;
    safe_metadata(&after, entry)?;
    safe_metadata(&named, entry)?;
    if !same_metadata(&opened, &after) || !same_metadata(&after, &named) {
        return Err(HashIssueKind::Changed);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}
