//! Scanner de métadonnées en lecture seule. Pas de commande IPC publique.
use cap_fs_ext::DirExt;
use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata},
};
use diskforge_domain::{Entry, EntryKind, ScanStatus};
use std::{
    ffi::OsStr,
    io,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, UNIX_EPOCH},
};

#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Bornes sur le travail et la mémoire, même en cas d'arborescence inattendue.
#[derive(Debug, Clone, Copy)]
pub struct ScanLimits {
    pub max_entries: usize,
    pub max_depth: usize,
    pub max_duration: Duration,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_depth: 64,
            max_duration: Duration::from_secs(120),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanIssueKind {
    InvalidRoot,
    Unreadable,
    Excluded,
    LinkSkipped,
    EntryLimit,
    DepthLimit,
    TimeLimit,
    InvalidName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanIssue {
    pub path: PathBuf,
    pub kind: ScanIssueKind,
}

#[derive(Debug)]
pub struct ScanReport {
    pub root: PathBuf,
    pub status: ScanStatus,
    /// False si annulé, interrompu ou si des données sélectionnées sont indisponibles.
    pub complete: bool,
    pub entries: Vec<Entry>,
    pub issues: Vec<ScanIssue>,
}

impl ScanReport {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            status: ScanStatus::Running,
            complete: true,
            entries: Vec::new(),
            issues: Vec::new(),
        }
    }
    fn issue(&mut self, path: &Path, kind: ScanIssueKind) {
        self.complete = false;
        self.issues.push(ScanIssue {
            path: path.to_owned(),
            kind,
        });
    }
}

/// Lance le travail hors du thread d'interface. L'appelant natif doit obtenir
/// le chemin par une sélection explicite de l'utilisateur avant de l'appeler.
pub fn start_scan(
    selected_root: PathBuf,
    limits: ScanLimits,
    cancel: CancellationToken,
) -> io::Result<JoinHandle<ScanReport>> {
    thread::Builder::new()
        .name("diskforge-scan".into())
        .spawn(move || scan_selected_directory(&selected_root, limits, &cancel))
}

/// Variante synchrone pour tests et workers natifs ; ne pas appeler dans le renderer.
pub fn scan_selected_directory(
    selected_root: &Path,
    limits: ScanLimits,
    cancel: &CancellationToken,
) -> ScanReport {
    let mut report = ScanReport::new(selected_root.to_owned());
    let mut worker = Worker {
        limits: ScanLimits {
            max_entries: limits.max_entries.min(1_000_000),
            max_depth: limits.max_depth.min(128),
            max_duration: limits.max_duration.min(Duration::from_secs(600)),
        },
        cancel,
        started: Instant::now(),
        visited: 0,
    };
    if worker.stop(&mut report, selected_root) {
        return report;
    }
    let dir = match open_selected_root(selected_root) {
        Ok(dir) => dir,
        Err(kind) => {
            report.issue(selected_root, kind);
            report.status = ScanStatus::Failed;
            return report;
        }
    };
    worker.walk(&dir, selected_root, 0, &mut report);
    if report.status == ScanStatus::Running {
        report.status = ScanStatus::Completed;
    }
    report
}

struct Worker<'a> {
    limits: ScanLimits,
    cancel: &'a CancellationToken,
    started: Instant,
    visited: usize,
}

impl Worker<'_> {
    fn stop(&self, report: &mut ScanReport, path: &Path) -> bool {
        if report.status != ScanStatus::Running {
            return true;
        }
        if self.cancel.is_cancelled() {
            report.status = ScanStatus::Cancelled;
            report.complete = false;
            return true;
        }
        let kind = if self.started.elapsed() >= self.limits.max_duration {
            Some(ScanIssueKind::TimeLimit)
        } else if self.visited >= self.limits.max_entries {
            Some(ScanIssueKind::EntryLimit)
        } else {
            None
        };
        if let Some(kind) = kind {
            report.issue(path, kind);
            report.status = ScanStatus::Completed;
            return true;
        }
        false
    }

    fn walk(&mut self, dir: &Dir, path: &Path, depth: usize, report: &mut ScanReport) {
        if self.stop(report, path) {
            return;
        }
        let children = match dir.entries() {
            Ok(children) => children,
            Err(_) => {
                report.issue(path, ScanIssueKind::Unreadable);
                return;
            }
        };
        for child in children {
            if self.stop(report, path) {
                return;
            }
            self.visited += 1;
            let child = match child {
                Ok(child) => child,
                Err(_) => {
                    report.issue(path, ScanIssueKind::Unreadable);
                    continue;
                }
            };
            let name = child.file_name();
            let child_path = path.join(&name);
            if excluded(&child_path) {
                report.issue(&child_path, ScanIssueKind::Excluded);
                continue;
            }
            // Seul le composant final est inspecté, relativement au handle ouvert.
            let metadata = match dir.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(_) => {
                    report.issue(&child_path, ScanIssueKind::Unreadable);
                    continue;
                }
            };
            if metadata.is_symlink() {
                report.issue(&child_path, ScanIssueKind::LinkSkipped);
                continue;
            }
            let Some(entry_path) = child_path.to_str() else {
                report.issue(&child_path, ScanIssueKind::InvalidName);
                continue;
            };
            let kind = if metadata.is_file() {
                EntryKind::File
            } else if metadata.is_dir() {
                EntryKind::Directory
            } else {
                EntryKind::Unknown
            };
            report.entries.push(make_entry(entry_path, &metadata, kind));
            if metadata.is_dir() {
                if depth >= self.limits.max_depth {
                    report.issue(&child_path, ScanIssueKind::DepthLimit);
                    continue;
                }
                // Ouvrir atomiquement le prochain répertoire sans suivre un lien,
                // même si le nom a changé depuis la lecture de ses métadonnées.
                match safe_child_dir(dir, &name) {
                    Ok(next) => self.walk(&next, &child_path, depth + 1, report),
                    Err(kind) => report.issue(&child_path, kind),
                }
            }
        }
        // Vérifier l'annulation même quand une lecture de répertoire s'est terminée.
        if self.cancel.is_cancelled() {
            report.status = ScanStatus::Cancelled;
            report.complete = false;
        }
    }
}

fn make_entry(path: &str, meta: &Metadata, kind: EntryKind) -> Entry {
    Entry {
        path: path.into(),
        size: (kind == EntryKind::File).then(|| meta.len()),
        mtime: meta
            .modified()
            .ok()
            .and_then(|time| time.into_std().duration_since(UNIX_EPOCH).ok())
            .and_then(|duration| i64::try_from(duration.as_secs()).ok()),
        kind,
    }
}

/// Refuse les dossiers système principaux, les chemins relatifs et racines entières.
/// Politique volontairement conservatrice : aucune permission élevée.
fn excluded(path: &Path) -> bool {
    let first = path.components().find_map(|part| match part {
        Component::Normal(name) => Some(name.to_string_lossy().to_ascii_lowercase()),
        _ => None,
    });
    let Some(first) = first else {
        return true;
    };
    #[cfg(windows)]
    let system = [
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "$recycle.bin",
        "system volume information",
        "recovery",
        "perflogs",
    ];
    #[cfg(not(windows))]
    let system = [
        "proc", "sys", "dev", "etc", "boot", "usr", "bin", "sbin", "lib", "lib64", "run", "var",
        "root",
    ];
    system.contains(&first.as_str())
}

fn open_selected_root(path: &Path) -> Result<Dir, ScanIssueKind> {
    if !path.is_absolute() || excluded(path) {
        return Err(ScanIssueKind::InvalidRoot);
    }
    // Ne jamais canonicaliser : cela suivrait les liens des composants parents.
    let mut base = PathBuf::new();
    let mut names = Vec::new();
    for component in path.components() {
        match component {
            #[cfg(windows)]
            Component::Prefix(prefix) => {
                use std::path::Prefix;
                // Pas de UNC, chemins de périphériques ou partage réseau explicite.
                if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                    return Err(ScanIssueKind::InvalidRoot);
                }
                base.push(prefix.as_os_str());
            }
            Component::RootDir => base.push(component.as_os_str()),
            Component::Normal(name) => names.push(name),
            _ => return Err(ScanIssueKind::InvalidRoot),
        }
    }
    if names.is_empty() || names.len() > 128 {
        return Err(ScanIssueKind::InvalidRoot);
    }
    let mut dir =
        Dir::open_ambient_dir(base, ambient_authority()).map_err(|_| ScanIssueKind::Unreadable)?;
    for name in names {
        dir = safe_child_dir(&dir, name)?;
    }
    Ok(dir)
}

fn safe_child_dir(dir: &Dir, name: &OsStr) -> Result<Dir, ScanIssueKind> {
    let metadata = dir
        .symlink_metadata(name)
        .map_err(|_| ScanIssueKind::Unreadable)?;
    if metadata.is_symlink() {
        return Err(ScanIssueKind::LinkSkipped);
    }
    if !metadata.is_dir() {
        return Err(ScanIssueKind::InvalidRoot);
    }
    let child = dir
        .open_dir_nofollow(name)
        .map_err(|_| ScanIssueKind::Unreadable)?;
    // Windows : inspecter les attributs natifs du handle non suivi avant toute énumération.
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        const SYSTEM: u32 = 0x4;
        let native = child
            .try_clone()
            .and_then(|clone| clone.into_std_file().metadata())
            .map_err(|_| ScanIssueKind::Unreadable)?;
        if native.file_attributes() & REPARSE_POINT != 0 {
            return Err(ScanIssueKind::LinkSkipped);
        }
        if native.file_attributes() & SYSTEM != 0 {
            return Err(ScanIssueKind::Excluded);
        }
    }
    Ok(child)
}
