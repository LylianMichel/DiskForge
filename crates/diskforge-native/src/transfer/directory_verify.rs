//! Preuves d'intégrité en lecture seule pour un répertoire sélectionné.
//! Une égalité de manifeste n'autorise jamais un déplacement, écrasement ou effacement.
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use diskforge_scanner::CancellationToken;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    io::{self, Read},
    time::{Duration, Instant},
};

const BLOCK: usize = 64 * 1024;
const MAX_ENTRIES: usize = 250_000;
const MAX_DEPTH: usize = 128;
const MAX_BYTES: u64 = 512 * 1024 * 1024 * 1024;
const MAX_DURATION: Duration = Duration::from_secs(1800);
const MAX_PATH_BYTES: usize = 4096;
const MAX_ALL_PATH_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct ManifestLimits {
    pub max_entries: usize,
    pub max_depth: usize,
    pub max_bytes: u64,
    pub max_duration: Duration,
    pub max_read_bytes_per_second: Option<u64>,
}

impl Default for ManifestLimits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_depth: 64,
            max_bytes: 256 * 1024 * 1024 * 1024,
            max_duration: Duration::from_secs(600),
            max_read_bytes_per_second: None,
        }
    }
}

/// Les noms sont relatifs, exacts et séparés par '/'. Les dossiers vides
/// font partie de la preuve. L'empreinte porte sur le flux principal seulement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestEntry {
    Directory,
    File { bytes: u64, sha256: [u8; 32] },
}

/// Construction exclusivement par capture exhaustive et sans erreur.
/// Ne pas exposer les chemins privés dans un rapport public par défaut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryManifest {
    entries: BTreeMap<String, ManifestEntry>,
    total_bytes: u64,
    file_count: usize,
}

impl DirectoryManifest {
    pub fn entries(&self) -> &BTreeMap<String, ManifestEntry> {
        &self.entries
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn file_count(&self) -> usize {
        self.file_count
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryVerification {
    pub entry_count: usize,
    pub file_count: usize,
    pub total_bytes: u64,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct Budget<'a> {
    limits: ManifestLimits,
    started: Instant,
    cancel: &'a CancellationToken,
    entries: usize,
    bytes: u64,
    path_bytes: usize,
    visited_directories: BTreeSet<(u64, u64)>,
}

impl<'a> Budget<'a> {
    fn new(limits: ManifestLimits, cancel: &'a CancellationToken) -> io::Result<Self> {
        if limits.max_entries == 0
            || limits.max_depth == 0
            || limits.max_duration.is_zero()
            || limits
                .max_read_bytes_per_second
                .is_some_and(|v| v == 0 || v > 1024 * 1024 * 1024)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Limites nulles",
            ));
        }
        let limits = ManifestLimits {
            max_entries: limits.max_entries.min(MAX_ENTRIES),
            max_depth: limits.max_depth.min(MAX_DEPTH),
            max_bytes: limits.max_bytes.min(MAX_BYTES),
            max_duration: limits.max_duration.min(MAX_DURATION),
            max_read_bytes_per_second: limits.max_read_bytes_per_second,
        };
        Ok(Self {
            limits,
            started: Instant::now(),
            cancel,
            entries: 0,
            bytes: 0,
            path_bytes: 0,
            visited_directories: BTreeSet::new(),
        })
    }

    fn check(&self) -> io::Result<()> {
        if self.cancel.is_cancelled() {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Vérification annulée",
            ))
        } else if self.started.elapsed() >= self.limits.max_duration {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Durée maximale atteinte",
            ))
        } else {
            Ok(())
        }
    }

    fn entry(&mut self, path: &str, depth: usize) -> io::Result<()> {
        self.check()?;
        if depth > self.limits.max_depth || path.len() > MAX_PATH_BYTES {
            return Err(invalid("Profondeur ou longueur maximale atteinte"));
        }
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or_else(|| invalid("Trop d'entrées"))?;
        self.path_bytes = self
            .path_bytes
            .checked_add(path.len())
            .ok_or_else(|| invalid("Trop de chemins"))?;
        if self.entries > self.limits.max_entries || self.path_bytes > MAX_ALL_PATH_BYTES {
            return Err(invalid("Limite des entrées ou des chemins atteinte"));
        }
        Ok(())
    }

    fn file(&mut self, bytes: u64) -> io::Result<()> {
        self.check()?;
        self.bytes = self
            .bytes
            .checked_add(bytes)
            .ok_or_else(|| invalid("Taille hors limite"))?;
        if self.bytes > self.limits.max_bytes {
            return Err(invalid("Volume maximal de données atteint"));
        }
        Ok(())
    }
}

/// Sous-ensemble portable et volontairement conservateur : pas de noms Unicode
/// (collisions de casse), alias DOS 8.3, flux NTFS, composants réservés ou
/// chemins ambigus. Un refus n'est jamais transformé en omission.
pub(super) fn safe_name(name: &OsStr) -> io::Result<&str> {
    let name = name
        .to_str()
        .ok_or_else(|| invalid("Nom non représentable"))?;
    if name.is_empty()
        || name.len() > 255
        || name == "."
        || name == ".."
        || name.starts_with(' ')
        || name.ends_with([' ', '.'])
        || !name.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
        || name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*', '~'])
    {
        return Err(invalid("Nom de fichier ambigu ou non portable"));
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || (stem.len() == 4
        && matches!(&stem[..3], "COM" | "LPT")
        && matches!(stem.as_bytes()[3], b'0'..=b'9'));
    if reserved {
        return Err(invalid("Nom DOS réservé"));
    }
    Ok(name)
}

#[cfg(any(windows, test))]
use crate::path_policy::forbidden_content_attributes as forbidden_attributes;

fn ordinary(meta: &Metadata, directory: bool) -> io::Result<()> {
    if meta.is_symlink()
        || (if directory {
            !meta.is_dir()
        } else {
            !meta.is_file()
        })
    {
        return Err(invalid("Lien ou entrée non ordinaire"));
    }
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        if forbidden_attributes(meta.file_attributes()) {
            return Err(invalid("Attribut Windows non pris en charge"));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    volume: u64,
    object: u64,
    links: u64,
}

#[cfg(unix)]
fn unix_identity(meta: &Metadata) -> Identity {
    use cap_std::fs::MetadataExt;
    Identity {
        volume: meta.dev(),
        object: meta.ino(),
        links: meta.nlink(),
    }
}

#[cfg(windows)]
fn windows_identity(handle: std::os::windows::io::RawHandle) -> io::Result<Identity> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: raw handle emprunté et valide ; structure de sortie initialisée.
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if forbidden_attributes(info.dwFileAttributes) {
        return Err(invalid("Attribut Windows non pris en charge"));
    }
    let object = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if object == 0 || info.nNumberOfLinks == 0 {
        return Err(invalid("Identité du fichier inconnue"));
    }
    Ok(Identity {
        volume: u64::from(info.dwVolumeSerialNumber),
        object,
        links: u64::from(info.nNumberOfLinks),
    })
}

fn dir_identity(dir: &Dir) -> io::Result<Identity> {
    #[cfg(unix)]
    {
        Ok(unix_identity(&dir.dir_metadata()?))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        windows_identity(dir.as_raw_handle())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Plateforme non prise en charge",
        ))
    }
}

/// Compare two selected directory handles without canonicalizing either path.
pub(super) fn same_directory(a: &Dir, b: &Dir) -> io::Result<bool> {
    let (a, b) = (dir_identity(a)?, dir_identity(b)?);
    Ok(a.volume == b.volume && a.object == b.object)
}

/// Stable metadata fingerprint, not a capability. Root selection is still
/// reopened and checked even when an earlier observation matches this key.
pub(super) fn observation_identity(dir: &Dir) -> io::Result<[u8; 32]> {
    let identity = dir_identity(dir)?;
    let created = dir
        .dir_metadata()?
        .created()
        .ok()
        .and_then(|t| t.into_std().duration_since(std::time::UNIX_EPOCH).ok());
    let created = created
        .map(|t| t.as_nanos().to_le_bytes())
        .unwrap_or_default();
    Ok(super::sync_versions::fingerprint(&[
        b"diskforge-root-v1",
        &identity.volume.to_le_bytes(),
        &identity.object.to_le_bytes(),
        &created,
    ]))
}

fn file_identity(file: &File) -> io::Result<Identity> {
    #[cfg(unix)]
    {
        Ok(unix_identity(&file.metadata()?))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        windows_identity(file.as_raw_handle())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Plateforme non prise en charge",
        ))
    }
}

// Handle-only observation for the dormant checkpoint. Creation time and
// single-link identity are required; neither is a permission or proof of
// authority after a reboot, and callers must still compare the content.
pub(super) fn checkpoint_file_identity(file: &File) -> io::Result<[u8; 32]> {
    let metadata = file.metadata()?;
    ordinary(&metadata, false)?;
    let identity = file_identity(file)?;
    if identity.object == 0 || identity.links != 1 {
        return Err(invalid("Identité du fichier incertaine"));
    }
    let created = metadata
        .created()?
        .into_std()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| invalid("Date de création incertaine"))?
        .as_nanos()
        .to_le_bytes();
    Ok(super::sync_versions::fingerprint(&[
        b"diskforge-checkpoint-file-v1",
        &identity.volume.to_le_bytes(),
        &identity.object.to_le_bytes(),
        &created,
    ]))
}

pub(super) fn checkpoint_unchanged(a: &Metadata, b: &Metadata) -> io::Result<()> {
    ordinary(a, false)?;
    ordinary(b, false)?;
    unchanged(a, b)
}

fn unchanged(a: &Metadata, b: &Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        if unix_identity(a) != unix_identity(b)
            || a.ctime() != b.ctime()
            || a.ctime_nsec() != b.ctime_nsec()
        {
            return Err(invalid("Entrée modifiée pendant la vérification"));
        }
    }
    if a.len() != b.len() || a.modified()? != b.modified()? {
        return Err(invalid("Entrée modifiée pendant la vérification"));
    }
    Ok(())
}

fn open_regular(dir: &Dir, name: &OsStr) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        // Pendant le hash, les nouveaux écrivains et DELETE sont exclus.
        options.share_mode(FILE_SHARE_READ);
    }
    dir.open_with(name, &options)
}

fn hash_regular(
    dir: &Dir,
    name: &OsStr,
    before: &Metadata,
    volume: u64,
    budget: &mut Budget<'_>,
) -> io::Result<ManifestEntry> {
    ordinary(before, false)?;
    let mut file = open_regular(dir, name)?;
    let opened = file.metadata()?;
    ordinary(&opened, false)?;
    unchanged(before, &opened)?;
    let identity = file_identity(&file)?;
    if identity.volume != volume || identity.links != 1 {
        return Err(invalid(
            "Changement de volume ou lien physique non pris en charge",
        ));
    }
    let bytes = opened.len();
    budget.file(bytes)?;
    let mut remaining = bytes;
    let mut digest = Sha256::new();
    let mut buffer = vec![0u8; BLOCK];
    while remaining > 0 {
        budget.check()?;
        let limit = remaining.min(BLOCK as u64) as usize;
        let count = read_block(&mut file, &mut buffer[..limit], budget)?;
        if count == 0 {
            return Err(invalid("Fichier raccourci pendant la vérification"));
        }
        digest.update(&buffer[..count]);
        remaining -= count as u64;
    }
    if read_block(&mut file, &mut buffer[..1], budget)? != 0 {
        return Err(invalid("Fichier agrandi pendant la vérification"));
    }
    let after = file.metadata()?;
    ordinary(&after, false)?;
    unchanged(&opened, &after)?;
    let named = dir.symlink_metadata(name)?;
    ordinary(&named, false)?;
    unchanged(&after, &named)?;
    let reopened = open_regular(dir, name)?;
    if file_identity(&reopened)? != identity || file_identity(&file)? != identity {
        return Err(invalid("Identité de fichier modifiée"));
    }
    let reopened_meta = reopened.metadata()?;
    ordinary(&reopened_meta, false)?;
    unchanged(&after, &reopened_meta)?;
    budget.check()?;
    let mut sha256 = [0; 32];
    sha256.copy_from_slice(&digest.finalize());
    Ok(ManifestEntry::File { bytes, sha256 })
}

fn read_block(file: &mut File, buffer: &mut [u8], budget: &Budget<'_>) -> io::Result<usize> {
    loop {
        budget.check()?;
        // Pace every requested block before issuing the read. No credit
        // accumulated across idle periods, cancellation/timeout rechecked
        // every 50 ms; only content reads, not OS metadata or network I/O.
        if let Some(rate) = budget.limits.max_read_bytes_per_second {
            let wait = Duration::from_nanos(
                ((buffer.len() as u128 * 1_000_000_000).div_ceil(rate as u128)) as u64,
            );
            let start = Instant::now();
            while start.elapsed() < wait {
                budget.check()?;
                std::thread::sleep(
                    wait.saturating_sub(start.elapsed())
                        .min(Duration::from_millis(50)),
                );
            }
            budget.check()?;
        }
        match file.read(buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => {
                budget.check()?;
                return result;
            }
        }
    }
}

fn walk(
    dir: &Dir,
    prefix: &str,
    depth: usize,
    volume: u64,
    budget: &mut Budget<'_>,
    manifest: &mut DirectoryManifest,
) -> io::Result<()> {
    budget.check()?;
    let before = dir.dir_metadata()?;
    ordinary(&before, true)?;
    let identity = dir_identity(dir)?;
    if identity.volume != volume {
        return Err(invalid("Point de montage ou volume différent"));
    }
    if !budget
        .visited_directories
        .insert((identity.volume, identity.object))
    {
        return Err(invalid("Dossier déjà parcouru ou cycle détecté"));
    }
    let mut names = BTreeSet::new();
    for entry in dir.entries()? {
        budget.check()?;
        let name = entry?.file_name();
        let name_text = safe_name(&name)?;
        // Appliquer les règles de collision Windows aussi sur une fixture Linux.
        if !names.insert(name_text.to_ascii_lowercase()) {
            return Err(invalid("Collision de noms insensible à la casse"));
        }
        let relative = if prefix.is_empty() {
            name_text.to_owned()
        } else {
            format!("{prefix}/{name_text}")
        };
        budget.entry(&relative, depth + 1)?;
        let metadata = dir.symlink_metadata(&name)?;
        let value = if metadata.is_dir() {
            ordinary(&metadata, true)?;
            let child = dir.open_dir_nofollow(&name)?;
            let opened = child.dir_metadata()?;
            ordinary(&opened, true)?;
            unchanged(&metadata, &opened)?;
            let child_identity = dir_identity(&child)?;
            if child_identity.volume != volume {
                return Err(invalid("Point de montage ou volume différent"));
            }
            walk(&child, &relative, depth + 1, volume, budget, manifest)?;
            let after = child.dir_metadata()?;
            ordinary(&after, true)?;
            unchanged(&opened, &after)?;
            let named = dir.symlink_metadata(&name)?;
            ordinary(&named, true)?;
            unchanged(&after, &named)?;
            let reopened = dir.open_dir_nofollow(&name)?;
            if dir_identity(&reopened)? != child_identity || dir_identity(&child)? != child_identity
            {
                return Err(invalid("Identité de dossier modifiée"));
            }
            let reopened_meta = reopened.dir_metadata()?;
            ordinary(&reopened_meta, true)?;
            unchanged(&after, &reopened_meta)?;
            ManifestEntry::Directory
        } else {
            let value = hash_regular(dir, &name, &metadata, volume, budget)?;
            manifest.file_count += 1;
            value
        };
        if manifest.entries.insert(relative, value).is_some() {
            return Err(invalid("Chemin relatif répété"));
        }
    }
    let after = dir.dir_metadata()?;
    ordinary(&after, true)?;
    unchanged(&before, &after)?;
    if dir_identity(dir)? != identity {
        return Err(invalid("Dossier modifié pendant la vérification"));
    }
    budget.check()
}

/// Capture exhaustive sur un handle de dossier déjà validé et autorisé
/// par le worker natif. Aucun chemin ambiant et aucune écriture.
/// Les limites sont vérifiées entre les appels système, pas pendant une
/// lecture bloquée par le matériel. Aucune preuve partielle en cas d'erreur.
/// Un manifeste est une observation, pas un snapshot atomique. Les clients
/// de jeux doivent être fermés ; les modifications détectées invalident la preuve.
pub fn capture_manifest(
    root: &Dir,
    limits: ManifestLimits,
    cancel: &CancellationToken,
) -> io::Result<DirectoryManifest> {
    let mut budget = Budget::new(limits, cancel)?;
    budget.check()?;
    let volume = dir_identity(root)?.volume;
    let mut manifest = DirectoryManifest {
        entries: BTreeMap::new(),
        total_bytes: 0,
        file_count: 0,
    };
    walk(root, "", 0, volume, &mut budget, &mut manifest)?;
    manifest.total_bytes = budget.bytes;
    budget.check()?;
    Ok(manifest)
}

/// Compare une destination sélectionnée à un manifeste capturé auparavant.
/// Une différence de nom exact, type, taille, hash, une entrée supplémentaire
/// ou manquante (y compris les dossiers vides) donne un refus explicite.
/// Les ACL, flux secondaires NTFS, dates et attributs de restauration ne
/// font pas partie de cette preuve du contenu principal.
pub fn verify_directory(
    expected: &DirectoryManifest,
    destination: &Dir,
    limits: ManifestLimits,
    cancel: &CancellationToken,
) -> io::Result<DirectoryVerification> {
    let observed = capture_manifest(destination, limits, cancel)?;
    if &observed != expected {
        return Err(invalid("Le répertoire ne correspond pas au manifeste"));
    }
    Ok(DirectoryVerification {
        entry_count: observed.entries.len(),
        file_count: observed.file_count,
        total_bytes: observed.total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let uid = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root =
                std::env::temp_dir().join(format!("df-directory-{uid}-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn dir(&self) -> Dir {
            Dir::open_ambient_dir(&self.0, ambient_authority()).unwrap()
        }
        fn populate(&self) {
            fs::create_dir(self.0.join("empty")).unwrap();
            fs::create_dir(self.0.join("nested")).unwrap();
            fs::write(self.0.join("nested/game.bin"), vec![12u8; BLOCK * 2 + 5]).unwrap();
            fs::write(self.0.join("zero.txt"), b"").unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn real_content_rate_limit_paces_read_and_checks_cancel_timeout() {
        let src = Fixture::new();
        fs::write(src.0.join("paced.bin"), vec![7u8; BLOCK * 2]).unwrap();
        let c = CancellationToken::default();
        let start = Instant::now();
        let limits = ManifestLimits {
            max_read_bytes_per_second: Some(1024 * 1024),
            ..Default::default()
        };
        let result = capture_manifest(&src.dir(), limits, &c).unwrap();
        assert_eq!(result.total_bytes(), (BLOCK * 2) as u64);
        assert!(start.elapsed() >= Duration::from_millis(120));
        assert!(capture_manifest(
            &src.dir(),
            ManifestLimits {
                max_duration: Duration::from_millis(10),
                ..limits
            },
            &c
        )
        .is_err());
        c.cancel();
        assert!(capture_manifest(&src.dir(), limits, &c).is_err());
        assert!(capture_manifest(
            &src.dir(),
            ManifestLimits {
                max_read_bytes_per_second: Some(0),
                ..limits
            },
            &CancellationToken::default()
        )
        .is_err());
    }

    #[test]
    fn exact_manifest_includes_empty_directories_and_zero_byte_files() {
        let src = Fixture::new();
        let dst = Fixture::new();
        src.populate();
        dst.populate();
        let cancel = CancellationToken::default();
        let limits = ManifestLimits::default();
        let plan = capture_manifest(&src.dir(), limits, &cancel).unwrap();
        assert_eq!(plan.entries().len(), 4);
        assert_eq!(plan.entries()["empty"], ManifestEntry::Directory);
        let empty_hash = Sha256::digest([]);
        assert!(
            matches!(plan.entries()["zero.txt"], ManifestEntry::File { bytes: 0, sha256 } if sha256.as_slice() == &empty_hash[..])
        );
        let result = verify_directory(&plan, &dst.dir(), limits, &cancel).unwrap();
        assert_eq!(
            result,
            DirectoryVerification {
                entry_count: 4,
                file_count: 2,
                total_bytes: (BLOCK * 2 + 5) as u64
            }
        );
        assert_eq!(
            fs::read(src.0.join("nested/game.bin")).unwrap(),
            fs::read(dst.0.join("nested/game.bin")).unwrap()
        );
    }

    #[test]
    fn same_length_altered_content_and_layout_differences_are_refused() {
        let src = Fixture::new();
        let dst = Fixture::new();
        src.populate();
        dst.populate();
        let cancel = CancellationToken::default();
        let limits = ManifestLimits::default();
        let plan = capture_manifest(&src.dir(), limits, &cancel).unwrap();
        fs::write(dst.0.join("nested/game.bin"), vec![42u8; BLOCK * 2 + 5]).unwrap();
        assert!(verify_directory(&plan, &dst.dir(), limits, &cancel).is_err());
        fs::write(dst.0.join("nested/game.bin"), vec![12u8; BLOCK * 2 + 5]).unwrap();
        fs::remove_dir(dst.0.join("empty")).unwrap();
        assert!(verify_directory(&plan, &dst.dir(), limits, &cancel).is_err());
        fs::create_dir(dst.0.join("empty")).unwrap();
        fs::write(dst.0.join("extra.txt"), b"unexpected").unwrap();
        assert!(verify_directory(&plan, &dst.dir(), limits, &cancel).is_err());
        fs::remove_file(dst.0.join("extra.txt")).unwrap();
        fs::remove_file(dst.0.join("zero.txt")).unwrap();
        fs::create_dir(dst.0.join("zero.txt")).unwrap();
        assert!(verify_directory(&plan, &dst.dir(), limits, &cancel).is_err());
        assert_eq!(capture_manifest(&src.dir(), limits, &cancel).unwrap(), plan);
    }

    #[test]
    fn exact_path_casing_and_empty_tree_matter() {
        let src = Fixture::new();
        let dst = Fixture::new();
        let c = CancellationToken::default();
        let limits = ManifestLimits::default();
        let empty = capture_manifest(&src.dir(), limits, &c).unwrap();
        assert_eq!(
            verify_directory(&empty, &dst.dir(), limits, &c)
                .unwrap()
                .entry_count,
            0
        );
        fs::write(src.0.join("Game.bin"), b"same").unwrap();
        fs::write(dst.0.join("game.bin"), b"same").unwrap();
        let plan = capture_manifest(&src.dir(), limits, &c).unwrap();
        assert!(verify_directory(&plan, &dst.dir(), limits, &c).is_err());
    }

    #[test]
    fn limits_and_cancellation_never_return_partial_proof() {
        let root = Fixture::new();
        root.populate();
        let c = CancellationToken::default();
        let defaults = ManifestLimits::default();
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits {
                max_entries: 1,
                ..defaults
            },
            &c
        )
        .is_err());
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits {
                max_depth: 1,
                ..defaults
            },
            &c
        )
        .is_err());
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits {
                max_bytes: 1,
                ..defaults
            },
            &c
        )
        .is_err());
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits {
                max_duration: Duration::ZERO,
                ..defaults
            },
            &c
        )
        .is_err());
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits {
                max_duration: Duration::from_nanos(1),
                ..defaults
            },
            &c
        )
        .is_err());
        c.cancel();
        assert_eq!(
            capture_manifest(&root.dir(), defaults, &c)
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
    }

    #[test]
    fn ambiguous_names_and_windows_attributes_rejected() {
        for name in [
            ".",
            "..",
            "CON.txt",
            "aux.dat",
            "COM1",
            "LPT9.txt",
            "CONIN$",
            "CONOUT$.dat",
            "x:stream",
            "x\\y",
            "x/y",
            "x.",
            "x ",
            " x",
            "FILE~1",
            "é.txt",
        ] {
            assert!(safe_name(OsStr::new(name)).is_err(), "{name}");
        }
        for name in ["game.bin", "Game Data (1).pak", ".manifest", "a_b-c"] {
            assert!(safe_name(OsStr::new(name)).is_ok(), "{name}");
        }
        for flag in [0x4, 0x400, 0x1000, 0x4000, 0x40000, 0x400000] {
            assert!(forbidden_attributes(flag));
        }
        assert!(!forbidden_attributes(0x20));
    }

    #[cfg(unix)]
    #[test]
    fn case_collision_and_symlink_are_not_silently_skipped() {
        let root = Fixture::new();
        fs::write(root.0.join("A.txt"), b"a").unwrap();
        fs::write(root.0.join("a.txt"), b"a").unwrap();
        let c = CancellationToken::default();
        assert!(capture_manifest(&root.dir(), ManifestLimits::default(), &c).is_err());
        fs::remove_file(root.0.join("a.txt")).unwrap();
        std::os::unix::fs::symlink(root.0.join("A.txt"), root.0.join("link.txt")).unwrap();
        assert!(capture_manifest(&root.dir(), ManifestLimits::default(), &c).is_err());
        assert_eq!(fs::read(root.0.join("A.txt")).unwrap(), b"a");
    }

    #[test]
    fn hard_link_is_refused_without_modifying_either_name() {
        let root = Fixture::new();
        fs::write(root.0.join("a.txt"), b"fixture").unwrap();
        fs::hard_link(root.0.join("a.txt"), root.0.join("b.txt")).unwrap();
        assert!(capture_manifest(
            &root.dir(),
            ManifestLimits::default(),
            &CancellationToken::default()
        )
        .is_err());
        assert_eq!(fs::read(root.0.join("a.txt")).unwrap(), b"fixture");
        assert_eq!(fs::read(root.0.join("b.txt")).unwrap(), b"fixture");
    }
}
