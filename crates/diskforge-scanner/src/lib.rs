//! Scanner de métadonnées en lecture seule. Pas de commande IPC publique.
mod duplicates;
pub mod volume_scope;
use cap_fs_ext::DirExt;
use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata},
};
use diskforge_domain::{total_file_size, Entry, EntryKind, ScanStatus};
pub use duplicates::{
    verify_duplicates, DuplicateReport, HashIssue, HashIssueKind, HashLimits, VerifiedGroup,
};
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
    PermissionDenied,
    Disappeared,
    MountSkipped,
    RevisitedDirectory,
    Excluded,
    LinkSkipped,
    EntryLimit,
    DepthLimit,
    TimeLimit,
    InvalidName,
    VolumeScopeLimited,
    VolumeIdentityChanged,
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
    /// Métadonnées de taille pour chaque fichier ordinaire observé.
    pub allocations: Vec<FileAllocation>,
}

impl ScanReport {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            status: ScanStatus::Running,
            complete: true,
            entries: Vec::new(),
            issues: Vec::new(),
            allocations: Vec::new(),
        }
    }
    /// Agrégats des métadonnées observées, avant toute réduction en échantillon IPC.
    /// Le consommateur doit conserver le statut et le drapeau complete du rapport.
    pub fn aggregates(
        &self,
    ) -> Result<diskforge_domain::ScanAggregates, diskforge_domain::DomainError> {
        diskforge_domain::aggregate_entries(&self.root, &self.entries)
    }

    /// Les valeurs observées ne sont pas un total du dossier quand le scan
    /// est incomplet. Les blocs alloués ne prédisent jamais l'espace récupérable.
    pub fn sizes(&self) -> SizeSummary {
        let observed_logical_bytes = total_file_size(&self.entries).ok();
        #[cfg(unix)]
        let observed_allocated_bytes = {
            let count = self
                .entries
                .iter()
                .filter(|e| e.kind == EntryKind::File)
                .count();
            if count == self.allocations.len() {
                allocated_unique_bytes(&self.allocations)
            } else {
                None
            }
        };
        #[cfg(not(unix))]
        let observed_allocated_bytes = None;
        #[cfg(unix)]
        let observed_hard_link_paths = Some(
            self.allocations
                .iter()
                .filter(|a| a.link_count.is_some_and(|count| count > 1))
                .count(),
        );
        #[cfg(not(unix))]
        let observed_hard_link_paths = None;
        let complete = self.complete && self.status == ScanStatus::Completed;
        SizeSummary {
            observed_logical_bytes,
            observed_allocated_bytes,
            total_logical_bytes: complete.then_some(observed_logical_bytes).flatten(),
            total_allocated_bytes: complete.then_some(observed_allocated_bytes).flatten(),
            observed_hard_link_paths,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAllocation {
    /// Index dans ScanReport.entries (dont size donne la taille logique).
    pub entry_index: usize,
    /// Blocs occupés en octets, si fournis par l'OS.
    pub allocated_bytes: Option<u64>,
    /// Nombre de liens physiques connu, sans déduire une taille récupérable.
    pub link_count: Option<u64>,
    #[cfg(unix)]
    identity: (u64, u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeSummary {
    pub observed_logical_bytes: Option<u64>,
    pub observed_allocated_bytes: Option<u64>,
    pub total_logical_bytes: Option<u64>,
    pub total_allocated_bytes: Option<u64>,
    pub observed_hard_link_paths: Option<usize>,
}

fn file_allocation(entry_index: usize, metadata: &Metadata) -> FileAllocation {
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        // POSIX stat : unités de 512 octets, pas la taille de bloc I/O.
        FileAllocation {
            entry_index,
            allocated_bytes: metadata.blocks().checked_mul(512),
            link_count: Some(metadata.nlink()),
            identity: (metadata.dev(), metadata.ino()),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        // Ne pas extrapoler à partir de la taille logique : fichiers creux,
        // compression NTFS et hard links changent l'espace alloué.
        FileAllocation {
            entry_index,
            allocated_bytes: None,
            link_count: None,
        }
    }
}

#[cfg(unix)]
fn allocated_unique_bytes(files: &[FileAllocation]) -> Option<u64> {
    let mut identities = std::collections::HashMap::new();
    let mut sum = 0u64;
    for file in files {
        let bytes = file.allocated_bytes?;
        // Deux chemins pointant vers le même inode désignent les mêmes blocs.
        // Si les observations sont incompatibles (modification concurrente),
        // le total est inconnu plutôt que trompeur.
        match identities.insert(file.identity, bytes) {
            Some(previous) if previous != bytes => return None,
            Some(_) => {}
            None => sum = sum.checked_add(bytes)?,
        }
    }
    Some(sum)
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
        scope: None,
        started: Instant::now(),
        visited: 0,
        #[cfg(unix)]
        visited_dirs: std::collections::HashSet::new(),
        #[cfg(unix)]
        root_device: None,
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

/// Native-only scope using the already verified, held NTFS root handle.
/// The ordinary folder scan/root prohibition remains unchanged.
#[cfg(windows)]
pub fn scan_opened_volume_metadata(
    selected_root: &Path,
    dir: &Dir,
    limits: ScanLimits,
    cancel: &CancellationToken,
    scope: &volume_scope::VolumeScope,
) -> ScanReport {
    use std::path::Prefix;
    let mut components = selected_root.components();
    if !matches!(components.next(),Some(Component::Prefix(prefix)) if matches!(prefix.kind(),Prefix::Disk(_)))
        || !matches!(components.next(), Some(Component::RootDir))
        || components.next().is_some()
        || !scope.permits_directory(selected_root, dir)
    {
        let mut r = ScanReport::new(selected_root.to_owned());
        r.issue(selected_root, ScanIssueKind::InvalidRoot);
        r.status = ScanStatus::Failed;
        return r;
    }
    scan_opened_volume_scope(selected_root, dir, limits, cancel, scope)
}
#[cfg(any(windows, test))]
fn scan_opened_volume_scope(
    selected_root: &Path,
    dir: &Dir,
    limits: ScanLimits,
    cancel: &CancellationToken,
    scope: &volume_scope::VolumeScope,
) -> ScanReport {
    let mut report = ScanReport::new(selected_root.to_owned());
    report.issue(selected_root, ScanIssueKind::VolumeScopeLimited);
    let mut worker = Worker {
        limits: ScanLimits {
            max_entries: limits.max_entries.min(1_000_000),
            max_depth: limits.max_depth.min(128),
            max_duration: limits.max_duration.min(Duration::from_secs(600)),
        },
        cancel,
        scope: Some(scope),
        started: Instant::now(),
        visited: 0,
        #[cfg(unix)]
        visited_dirs: std::collections::HashSet::new(),
        #[cfg(unix)]
        root_device: None,
    };
    worker.walk(dir, selected_root, 0, &mut report);
    if report.status == ScanStatus::Running {
        report.status = ScanStatus::Completed;
    }
    report
}

struct Worker<'a> {
    limits: ScanLimits,
    cancel: &'a CancellationToken,
    scope: Option<&'a volume_scope::VolumeScope>,
    started: Instant,
    visited: usize,
    #[cfg(unix)]
    visited_dirs: std::collections::HashSet<(u64, u64)>,
    #[cfg(unix)]
    root_device: Option<u64>,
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
        if self
            .scope
            .is_some_and(|scope| !scope.permits_directory(path, dir))
        {
            report.issue(&report.root.clone(), ScanIssueKind::Excluded);
            return;
        }
        #[cfg(unix)]
        {
            use cap_std::fs::MetadataExt;
            let metadata = match dir.dir_metadata() {
                Ok(metadata) => metadata,
                Err(error) => {
                    report.issue(path, io_issue(error));
                    if depth == 0 {
                        report.status = ScanStatus::Failed;
                    }
                    return;
                }
            };
            let device = metadata.dev();
            let root_device = *self.root_device.get_or_insert(device);
            if device != root_device {
                report.issue(path, ScanIssueKind::MountSkipped);
                return;
            }
            if !self.visited_dirs.insert((device, metadata.ino())) {
                report.issue(path, ScanIssueKind::RevisitedDirectory);
                return;
            }
        }
        let children = match dir.entries() {
            Ok(children) => children,
            Err(error) => {
                report.issue(path, io_issue(error));
                if depth == 0 {
                    report.status = ScanStatus::Failed;
                }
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
                Err(error) => {
                    report.issue(path, io_issue(error));
                    continue;
                }
            };
            let name = child.file_name();
            let child_path = path.join(&name);
            if self
                .scope
                .is_some_and(|scope| !scope.permits_path(&child_path))
            {
                report.issue(path, ScanIssueKind::Excluded);
                continue;
            }
            if self.scope.is_none() && excluded(&child_path) {
                report.issue(&child_path, ScanIssueKind::Excluded);
                continue;
            }
            // Seul le composant final est inspecté, relativement au handle ouvert.
            let metadata = match dir.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(error) => {
                    report.issue(
                        if self.scope.is_some() {
                            path
                        } else {
                            &child_path
                        },
                        io_issue(error),
                    );
                    continue;
                }
            };
            if self
                .scope
                .is_some_and(|scope| !scope.permits_metadata(&child_path, &metadata))
            {
                report.issue(path, ScanIssueKind::Excluded);
                continue;
            }
            if let Some(kind) = excluded_metadata(&metadata) {
                report.issue(
                    if self.scope.is_some() {
                        path
                    } else {
                        &child_path
                    },
                    kind,
                );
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
                report.issue(&child_path, ScanIssueKind::Excluded);
                continue;
            };
            if self.scope.is_some() && metadata.is_dir() {
                let allowed_child = match safe_child_dir(dir, &name) {
                    Ok(next)
                        if self
                            .scope
                            .is_some_and(|scope| scope.permits_directory(&child_path, &next)) =>
                    {
                        next
                    }
                    Ok(_) => {
                        report.issue(path, ScanIssueKind::Excluded);
                        continue;
                    }
                    Err(kind) => {
                        report.issue(path, kind);
                        continue;
                    }
                };
                report.entries.push(make_entry(entry_path, &metadata, kind));
                if depth >= self.limits.max_depth {
                    report.issue(path, ScanIssueKind::DepthLimit);
                } else {
                    self.walk(&allowed_child, &child_path, depth + 1, report);
                }
                continue;
            }
            if kind == EntryKind::File {
                report
                    .allocations
                    .push(file_allocation(report.entries.len(), &metadata));
            }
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

/// Vérifie qu'une sélection native peut être ouverte sans suivre les liens,
/// sans énumérer son contenu. Le worker refait ce contrôle au démarrage.
pub fn validate_selected_directory(path: &Path) -> Result<(), ScanIssueKind> {
    open_selected_root(path).map(|_| ())
}

/// Ouverture confinée pour les autres services natifs après sélection explicite.
pub fn open_selected_root(path: &Path) -> Result<Dir, ScanIssueKind> {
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
    let mut dir = Dir::open_ambient_dir(base, ambient_authority()).map_err(io_issue)?;
    for name in names {
        dir = safe_child_dir(&dir, name)?;
    }
    Ok(dir)
}

fn io_issue(error: io::Error) -> ScanIssueKind {
    match error.kind() {
        io::ErrorKind::PermissionDenied => ScanIssueKind::PermissionDenied,
        io::ErrorKind::NotFound => ScanIssueKind::Disappeared,
        _ => ScanIssueKind::Unreadable,
    }
}

/// Windows system/reparse flags are available directly on the no-follow
/// metadata returned by cap-std. No data-reading file handle is needed.
#[cfg(any(windows, test))]
fn excluded_windows_attributes(attributes: u32) -> Option<ScanIssueKind> {
    const REPARSE_POINT: u32 = 0x400;
    const SYSTEM: u32 = 0x4;
    if attributes & REPARSE_POINT != 0 {
        Some(ScanIssueKind::LinkSkipped)
    } else if attributes & SYSTEM != 0 {
        Some(ScanIssueKind::Excluded)
    } else {
        None
    }
}

fn excluded_metadata(metadata: &Metadata) -> Option<ScanIssueKind> {
    if metadata.is_symlink() {
        return Some(ScanIssueKind::LinkSkipped);
    }
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        excluded_windows_attributes(metadata.file_attributes())
    }
    #[cfg(not(windows))]
    None
}

fn safe_child_dir(dir: &Dir, name: &OsStr) -> Result<Dir, ScanIssueKind> {
    let metadata = dir.symlink_metadata(name).map_err(io_issue)?;
    if let Some(kind) = excluded_metadata(&metadata) {
        return Err(kind);
    }
    if !metadata.is_dir() {
        return Err(ScanIssueKind::InvalidRoot);
    }
    let child = match dir.open_dir_nofollow(name) {
        Ok(child) => child,
        Err(error) => {
            if let Ok(meta) = dir.symlink_metadata(name) {
                if let Some(kind) = excluded_metadata(&meta) {
                    return Err(kind);
                }
            }
            return Err(io_issue(error));
        }
    };
    // Windows : inspecter les attributs natifs du handle non suivi avant toute énumération.
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let native = child
            .try_clone()
            .and_then(|clone| clone.into_std_file().metadata())
            .map_err(io_issue)?;
        if let Some(kind) = excluded_windows_attributes(native.file_attributes()) {
            return Err(kind);
        }
    }
    Ok(child)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn allocation_overflow_or_inconsistent_inode_is_unknown() {
        let first = FileAllocation {
            entry_index: 0,
            allocated_bytes: Some(u64::MAX),
            link_count: Some(1),
            identity: (1, 1),
        };
        let other = FileAllocation {
            entry_index: 1,
            allocated_bytes: Some(1),
            link_count: Some(1),
            identity: (1, 2),
        };
        assert_eq!(
            allocated_unique_bytes(&[first.clone(), other.clone()]),
            None
        );
        let same_identity = FileAllocation {
            identity: first.identity,
            ..other
        };
        assert_eq!(allocated_unique_bytes(&[first, same_identity]), None);
    }
    #[test]
    fn windows_attributes_filter_system_files_and_reparse_points() {
        assert_eq!(excluded_windows_attributes(0x20), None); // archive, ordinary file
        assert_eq!(
            excluded_windows_attributes(0x4),
            Some(ScanIssueKind::Excluded)
        );
        assert_eq!(
            excluded_windows_attributes(0x24),
            Some(ScanIssueKind::Excluded)
        );
        assert_eq!(
            excluded_windows_attributes(0x400),
            Some(ScanIssueKind::LinkSkipped)
        );
        assert_eq!(
            excluded_windows_attributes(0x404),
            Some(ScanIssueKind::LinkSkipped)
        );
        assert_eq!(
            excluded_windows_attributes(0x410),
            Some(ScanIssueKind::LinkSkipped)
        ); // directory reparse
    }
    #[test]
    fn permission_errors_are_explicit() {
        assert_eq!(
            io_issue(io::Error::from(io::ErrorKind::PermissionDenied)),
            ScanIssueKind::PermissionDenied
        );
        assert_eq!(
            io_issue(io::Error::from(io::ErrorKind::NotFound)),
            ScanIssueKind::Disappeared
        );
    }
    #[cfg(unix)]
    #[test]
    fn bounded_volume_fixture_walk_does_not_visit_others_or_protected_entries() {
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let base = std::env::temp_dir().join(format!(
            "dfu-volume-fixture-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let fixture = Fixture(base.canonicalize().unwrap());
        for d in [
            "Users/Synthetic/Documents",
            "Users/Synthetic/AppData",
            "Users/Other/Documents",
            "Windows/System32",
            "Projects",
        ] {
            fs::create_dir_all(fixture.0.join(d)).unwrap();
            fs::write(fixture.0.join(d).join("fixture.txt"), b"abc").unwrap();
        }
        fs::write(fixture.0.join("Projects/.env"), b"x").unwrap();
        std::os::unix::fs::symlink(
            fixture.0.join("Users/Other"),
            fixture.0.join("Projects/link"),
        )
        .unwrap();
        let root = Dir::open_ambient_dir(&fixture.0, ambient_authority()).unwrap();
        let users = root.open_dir_nofollow("Users").unwrap();
        let profile = users.open_dir_nofollow("Synthetic").unwrap();
        use volume_scope::{directory_identity, OwnProfile, VolumeScope};
        let scope = VolumeScope::new(
            fixture.0.clone(),
            directory_identity(&root).unwrap(),
            Some(OwnProfile {
                name: "Synthetic".into(),
                users_identity: directory_identity(&users).unwrap(),
                profile_identity: directory_identity(&profile).unwrap(),
            }),
        );
        let report = scan_opened_volume_scope(
            &fixture.0,
            &root,
            ScanLimits::default(),
            &CancellationToken::default(),
            &scope,
        );
        assert_eq!(report.status, ScanStatus::Completed);
        assert!(!report.complete);
        assert_eq!(
            report
                .entries
                .iter()
                .filter(|e| e.kind == EntryKind::File)
                .count(),
            2
        );
        assert!(report
            .entries
            .iter()
            .any(|e| e.path.ends_with("Synthetic/Documents/fixture.txt")));
        assert!(report.entries.iter().all(|e| !e.path.contains("Other")
            && !e.path.contains("Windows")
            && !e.path.contains("AppData")
            && !e.path.ends_with(".env")
            && !e.path.ends_with("/link")));
        assert!(report
            .issues
            .iter()
            .all(|i| !i.path.to_string_lossy().contains("Other")));
        assert_eq!(report.sizes().total_logical_bytes, None);
        let cancel = CancellationToken::default();
        cancel.cancel();
        let cancelled =
            scan_opened_volume_scope(&fixture.0, &root, ScanLimits::default(), &cancel, &scope);
        assert_eq!(cancelled.status, ScanStatus::Cancelled);
        assert!(cancelled.entries.is_empty());
        let limited = scan_opened_volume_scope(
            &fixture.0,
            &root,
            ScanLimits {
                max_entries: 1,
                ..ScanLimits::default()
            },
            &CancellationToken::default(),
            &scope,
        );
        assert!(!limited.complete);
        assert!(limited.entries.len() <= 1);
        fs::rename(
            fixture.0.join("Users/Synthetic"),
            fixture.0.join("Users/Old"),
        )
        .unwrap();
        fs::create_dir_all(fixture.0.join("Users/Synthetic/Documents")).unwrap();
        let replaced = scan_opened_volume_scope(
            &fixture.0,
            &root,
            ScanLimits::default(),
            &CancellationToken::default(),
            &scope,
        );
        assert!(!replaced
            .entries
            .iter()
            .any(|e| e.path.contains("Synthetic")));
    }
    #[test]
    fn cancellation_after_work_preserves_partial_state() {
        let cancel = CancellationToken::default();
        let worker = Worker {
            limits: ScanLimits::default(),
            cancel: &cancel,
            scope: None,
            started: Instant::now(),
            visited: 1,
            #[cfg(unix)]
            visited_dirs: std::collections::HashSet::new(),
            #[cfg(unix)]
            root_device: None,
        };
        let mut report = ScanReport::new(PathBuf::from("fixture"));
        report.entries.push(Entry {
            path: "fixture/a".into(),
            size: Some(3),
            mtime: None,
            kind: EntryKind::File,
        });
        assert!(!worker.stop(&mut report, Path::new("fixture")));
        cancel.cancel();
        assert!(worker.stop(&mut report, Path::new("fixture")));
        assert_eq!(report.status, ScanStatus::Cancelled);
        assert!(!report.complete);
        assert_eq!(report.entries.len(), 1);
    }
}
