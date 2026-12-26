//! Dedicated read-only volume catalogue; separate from FileForge write authority.
use crate::{
    fileforge::NativeCatalog,
    fileforge_live::{Breadcrumb, CataloguePage, EntryMetadata, EntryReference, PageRequest},
    NativeScanState, ScanStart,
};
#[cfg(windows)]
use cap_std::fs::Dir;
use diskforge_domain::fileforge::{FileCatalog, FileError, Identifier, ListRequest};
#[cfg(windows)]
use diskforge_scanner::volume_scope::{OwnProfile, VolumeScope};
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};
#[cfg(windows)]
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VolumeUnavailableReason {
    InvalidRoot,
    NotLocal,
    MountGuid,
    RootOpen,
    FinalGuid,
    RootInfo,
    FilesystemInfo,
    UnsupportedFormat,
    RootAttributes,
    RootIdentity,
    VolumeChanged,
}
#[cfg(windows)]
impl VolumeUnavailableReason {
    fn message(self) -> &'static str {
        match self {
            Self::InvalidRoot => "Lecteur non pris en charge.",
            Self::NotLocal => "Lecteur local non confirmé.",
            Self::MountGuid => "Identité de montage indisponible.",
            Self::RootOpen => "Racine inaccessible.",
            Self::FinalGuid => "Identité du volume par handle non confirmée.",
            Self::RootInfo => "Métadonnées de racine indisponibles.",
            Self::FilesystemInfo => "Système de fichiers par handle non confirmé.",
            Self::UnsupportedFormat => "Format NTFS local requis.",
            Self::RootAttributes => "Attributs de racine non autorisés.",
            Self::RootIdentity => "Identité de racine indisponible.",
            Self::VolumeChanged => "Le lecteur a changé.",
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct VolumeOption {
    pub id: String,
    pub root: String,
    pub name: String,
    pub filesystem: Option<String>,
    pub removable: Option<bool>,
    pub selectable: bool,
    pub unavailable_reason: Option<VolumeUnavailableReason>,
}
#[derive(Clone, Debug, Serialize)]
pub struct VolumeSelection {
    pub root_id: String,
    pub root: String,
    pub scan: ScanStart,
    pub profile_included: bool,
}
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VolumeBinding {
    root: PathBuf,
    guid: String,
    identity: (u64, u64),
}
#[cfg(windows)]
impl VolumeBinding {
    fn observe(root: &Path) -> Result<(Self, Dir), VolumeUnavailableReason> {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE, SYNCHRONIZE,
        };
        use VolumeUnavailableReason as Reason;
        let raw = root.to_str().ok_or(Reason::InvalidRoot)?;
        let bytes = raw.as_bytes();
        if bytes.len() != 3
            || !bytes[0].is_ascii_uppercase()
            || bytes[1] != b':'
            || bytes[2] != b'\\'
        {
            return Err(Reason::InvalidRoot);
        }
        crate::volume::validate_local_folder(root).map_err(|_| Reason::NotLocal)?;
        let guid = volume_guid(raw).map_err(|_| Reason::MountGuid)?;
        // A drive root has no ancestor. Checked DOS mapping + GUID + handle
        // final path reject SUBST/network mappings and replacement races.
        // Request only the access needed for a read-only directory walk and
        // metadata. Do not request GENERIC_READ's additional ACL/EA rights.
        // Never follow a reparse point, and retain the existing no-delete share.
        let file = OpenOptions::new()
            .read(true)
            .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | FILE_TRAVERSE | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(root)
            .map_err(|_| Reason::RootOpen)?;
        let dir = Dir::from_std_file(file);
        let identity = root_handle_identity(&dir, &guid)?;
        crate::volume::validate_local_folder(root).map_err(|_| Reason::VolumeChanged)?;
        if !volume_guid(raw)
            .map_err(|_| Reason::VolumeChanged)?
            .eq_ignore_ascii_case(&guid)
        {
            return Err(Reason::VolumeChanged);
        }
        Ok((
            Self {
                root: root.to_owned(),
                guid,
                identity,
            },
            dir,
        ))
    }
    pub(crate) fn reopen(&self) -> Result<Dir, String> {
        let (current, dir) =
            Self::observe(&self.root).map_err(|reason| reason.message().to_owned())?;
        if current.root != self.root
            || current.identity != self.identity
            || !current.guid.eq_ignore_ascii_case(&self.guid)
        {
            return Err("Lecteur débranché ou remplacé ; actualisez la liste.".into());
        }
        Ok(dir)
    }
    /// Revalidate the held handle against this explicitly selected volume,
    /// never grant this anchor policy to a descendant or generic folder.
    pub(crate) fn verify_held_root(&self, dir: &Dir) -> Result<(u64, u64), String> {
        use VolumeUnavailableReason as Reason;
        let raw = self
            .root
            .to_str()
            .ok_or_else(|| Reason::InvalidRoot.message().to_owned())?;
        let verify_mapping = || {
            crate::volume::validate_local_folder(&self.root)?;
            if !volume_guid(raw)?.eq_ignore_ascii_case(&self.guid) {
                return Err(Reason::VolumeChanged.message().to_owned());
            }
            Ok(())
        };
        verify_mapping()?;
        let identity = root_handle_identity(dir, &self.guid).map_err(|r| r.message().to_owned())?;
        if identity != self.identity {
            return Err(Reason::RootIdentity.message().to_owned());
        }
        verify_mapping()?;
        Ok(identity)
    }
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
    pub(crate) fn identity(&self) -> (u64, u64) {
        self.identity
    }
}
#[cfg(windows)]
fn root_handle_identity(dir: &Dir, guid: &str) -> Result<(u64, u64), VolumeUnavailableReason> {
    use std::{os::windows::io::AsRawHandle, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, GetFinalPathNameByHandleW, GetVolumeInformationByHandleW,
        BY_HANDLE_FILE_INFORMATION, VOLUME_NAME_GUID,
    };
    use VolumeUnavailableReason as Reason;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut filesystem = [0u16; 64];
    let mut final_name = [0u16; 128];
    // SAFETY: held read-only directory handle, initialized writable buffers.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            dir.as_raw_handle(),
            final_name.as_mut_ptr(),
            final_name.len() as u32,
            VOLUME_NAME_GUID,
        )
    };
    if n == 0
        || n as usize >= final_name.len()
        || !String::from_utf16(&final_name[..n as usize])
            .ok()
            .is_some_and(|s| root_guid_matches(&s, guid))
    {
        return Err(Reason::FinalGuid);
    }
    if unsafe { GetFileInformationByHandle(dir.as_raw_handle(), &mut info) } == 0 {
        return Err(Reason::RootInfo);
    }
    if unsafe {
        GetVolumeInformationByHandleW(
            dir.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    } == 0
    {
        return Err(Reason::FilesystemInfo);
    }
    let end = filesystem
        .iter()
        .position(|v| *v == 0)
        .ok_or(Reason::FilesystemInfo)?;
    let filesystem = String::from_utf16(&filesystem[..end]).map_err(|_| Reason::FilesystemInfo)?;
    let file_id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    let identity = root_metadata_identity(
        &filesystem,
        info.dwFileAttributes,
        info.dwVolumeSerialNumber,
        file_id,
    )?;
    Ok(identity)
}
#[cfg(any(windows, test))]
fn root_guid_matches(final_name: &str, guid: &str) -> bool {
    final_name
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(guid.trim_end_matches('\\'))
}
#[cfg(any(windows, test))]
fn root_metadata_identity(
    filesystem: &str,
    attributes: u32,
    serial: u32,
    file_id: u64,
) -> Result<(u64, u64), VolumeUnavailableReason> {
    use VolumeUnavailableReason as Reason;
    if filesystem != "NTFS" {
        return Err(Reason::UnsupportedFormat);
    }
    // A real NTFS drive root is a directory anchor, not a catalog entry.
    // ARM64 CI measured 0x16 (DIRECTORY | HIDDEN | SYSTEM). Only the
    // GUID-verified local root handle may carry these flags. Descendants
    // continue through the strict normal directory/content policies.
    // Explicit allowlist also rejects devices, reparse, offline, encrypted,
    // recall and unknown flags instead of interpreting them as ordinary.
    const DIRECTORY: u32 = 0x10;
    const ANCHOR_FLAGS: u32 = DIRECTORY | 0x1 | 0x2 | 0x4 | 0x20;
    if attributes & DIRECTORY == 0 || attributes & !ANCHOR_FLAGS != 0 {
        return Err(Reason::RootAttributes);
    }
    if file_id == 0 {
        return Err(Reason::RootIdentity);
    }
    Ok((serial as u64, file_id))
}
#[cfg(windows)]
fn volume_guid(root: &str) -> Result<String, String> {
    use windows_sys::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = [0u16; 128];
    // SAFETY: exact terminated drive root and fixed writable buffer.
    if unsafe {
        GetVolumeNameForVolumeMountPointW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    } == 0
    {
        return Err("Volume local non confirmé.".into());
    }
    let end = buffer
        .iter()
        .position(|v| *v == 0)
        .ok_or("Identité indisponible.")?;
    let guid = String::from_utf16(&buffer[..end]).map_err(|_| "Identité indisponible.")?;
    let lower = guid.to_ascii_lowercase();
    let id = lower
        .strip_prefix(r"\\?\volume{")
        .and_then(|v| v.strip_suffix("}\\"))
        .ok_or("Identité non prise en charge.")?;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return Err("Identité non prise en charge.".into());
    }
    Ok(guid)
}
#[cfg(windows)]
fn own_profile(binding: &VolumeBinding, root: &Dir) -> Option<OwnProfile> {
    use cap_fs_ext::{DirExt, OsMetadataExt};
    use diskforge_scanner::volume_scope::{directory_identity, ordinary_attributes, ordinary_name};
    use std::{os::windows::ffi::OsStringExt, path::Component, ptr::null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::TOKEN_QUERY,
        System::Threading::{GetCurrentProcess, OpenProcessToken},
        UI::Shell::GetUserProfileDirectoryW,
    };
    let mut token: HANDLE = null_mut();
    // SAFETY: query-only current process token, closed on every successful open.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    struct Token(HANDLE);
    impl Drop for Token {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }
    let token = Token(token);
    let mut data = [0u16; 1024];
    let mut length = data.len() as u32;
    if unsafe { GetUserProfileDirectoryW(token.0, data.as_mut_ptr(), &mut length) } == 0
        || length == 0
        || length as usize > data.len()
    {
        return None;
    }
    let end = data.iter().position(|v| *v == 0)?;
    let path = PathBuf::from(std::ffi::OsString::from_wide(&data[..end]));
    let relative = path.strip_prefix(binding.root()).ok()?;
    let mut parts = relative.components();
    let users = match parts.next()? {
        Component::Normal(name) if name.to_str()?.eq_ignore_ascii_case("Users") => name,
        _ => return None,
    };
    let profile = match parts.next()? {
        Component::Normal(name) if ordinary_name(name.to_str()?) => name,
        _ => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    let users_dir = root.open_dir_nofollow(users).ok()?;
    let profile_dir = users_dir.open_dir_nofollow(profile).ok()?;
    if !ordinary_attributes(users_dir.dir_metadata().ok()?.file_attributes())
        || !ordinary_attributes(profile_dir.dir_metadata().ok()?.file_attributes())
    {
        return None;
    }
    let users_identity = directory_identity(&users_dir)?;
    let profile_identity = directory_identity(&profile_dir)?;
    if users_identity.0 != binding.identity.0 || profile_identity.0 != binding.identity.0 {
        return None;
    }
    Some(OwnProfile {
        name: profile.to_str()?.to_owned(),
        users_identity,
        profile_identity,
    })
}
#[derive(Default)]
struct Session {
    #[cfg(windows)]
    generation: u64,
    selecting: bool,
    #[cfg(windows)]
    options: BTreeMap<String, VolumeBinding>,
    catalog: Option<NativeCatalog>,
}
#[derive(Clone, Default)]
pub struct NativeVolumeBrowseState(Arc<Mutex<Session>>);
fn message(_: FileError) -> String {
    "Entrée du volume indisponible, accès refusé ou limite atteinte.".into()
}
impl NativeVolumeBrowseState {
    fn lock(&self) -> Result<MutexGuard<'_, Session>, String> {
        self.0
            .lock()
            .map_err(|_| "Inventaire de volumes indisponible.".into())
    }
    pub fn options(&self) -> Result<Vec<VolumeOption>, String> {
        #[cfg(not(windows))]
        {
            Ok(vec![])
        }
        #[cfg(windows)]
        {
            let mut session = self.lock()?;
            if session.selecting {
                return Err("Sélection de volume en cours.".into());
            }
            let generation = session
                .generation
                .checked_add(1)
                .ok_or("Inventaire expiré.")?;
            let mut options = BTreeMap::new();
            let rows = crate::list_native_volumes()
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    let id = format!("volume-{generation}-{i}");
                    let binding = if v.filesystem.as_deref() == Some("NTFS") {
                        VolumeBinding::observe(Path::new(&v.root))
                    } else {
                        Err(VolumeUnavailableReason::UnsupportedFormat)
                    };
                    let (selectable, unavailable_reason) = match binding {
                        Ok((binding, _)) => {
                            options.insert(id.clone(), binding);
                            (true, None)
                        }
                        Err(reason) => (false, Some(reason)),
                    };
                    VolumeOption {
                        id,
                        root: v.root,
                        name: v.name,
                        filesystem: v.filesystem,
                        removable: v.removable,
                        selectable,
                        unavailable_reason,
                    }
                })
                .collect();
            session.options = options;
            session.generation = generation;
            Ok(rows)
        }
    }
    pub fn begin(&self, volume_id: &str) -> Result<VolumeSelectionPermit, String> {
        #[cfg(not(windows))]
        {
            let _ = volume_id;
            Err("Navigation par volume réservée à Windows NTFS.".into())
        }
        #[cfg(windows)]
        {
            let mut session = self.lock()?;
            if session.selecting {
                return Err("Sélection de volume en cours.".into());
            }
            let binding = session
                .options
                .get(volume_id)
                .cloned()
                .ok_or("Volume absent ou inventaire obsolète.")?;
            binding.reopen()?;
            session.selecting = true;
            Ok(VolumeSelectionPermit {
                state: self.clone(),
                binding,
                committed: false,
            })
        }
    }
    fn with_catalog<T>(
        &self,
        id: &str,
        f: impl FnOnce(&NativeCatalog) -> Result<T, FileError>,
    ) -> Result<T, String> {
        let session = self.lock()?;
        if session.selecting {
            return Err("Sélection de volume en cours.".into());
        }
        let catalog = session
            .catalog
            .as_ref()
            .filter(|c| c.root_id().as_str() == id)
            .ok_or("Volume fermé ou sélection obsolète.")?;
        f(catalog).map_err(message)
    }
    pub fn list(&self, request: PageRequest) -> Result<CataloguePage, String> {
        let input = ListRequest::new(
            Identifier::new(&request.root_id).map_err(message)?,
            request
                .parent
                .as_ref()
                .map(EntryReference::domain)
                .transpose()
                .map_err(message)?,
            request.offset,
            request.limit,
        )
        .map_err(message)?;
        self.with_catalog(&request.root_id, |c| {
            let page = c.list(&input)?;
            Ok(CataloguePage {
                items: page.items.iter().map(Into::into).collect(),
                offset: page.offset,
                total: page.total,
            })
        })
    }
    pub fn inspect(&self, entry: EntryReference) -> Result<EntryMetadata, String> {
        let reference = entry.domain().map_err(message)?;
        self.with_catalog(&entry.root_id, |c| {
            let meta = c.metadata(&reference)?;
            let item = crate::fileforge_live::CatalogueEntry::from(&meta);
            let label = std::path::Path::new(&item.display_path)
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or(FileError::InvalidDisplay)?
                .to_owned();
            Ok(EntryMetadata {
                entry_ref: item.entry_ref,
                label,
                kind: item.kind,
                size_bytes: item.size_bytes,
                modified_unix_seconds: item.modified_unix_seconds,
            })
        })
    }
    pub fn breadcrumb(
        &self,
        root_id: String,
        parent: Option<EntryReference>,
    ) -> Result<Vec<Breadcrumb>, String> {
        let reference = parent
            .as_ref()
            .map(EntryReference::domain)
            .transpose()
            .map_err(message)?;
        self.with_catalog(&root_id, |c| {
            Ok(c.breadcrumb(reference.as_ref())?
                .into_iter()
                .map(|(label, r)| Breadcrumb {
                    label,
                    entry_ref: r.as_ref().map(Into::into),
                })
                .collect())
        })
    }
    pub fn close(&self, root_id: String) -> Result<(), String> {
        let mut session = self.lock()?;
        if session.selecting
            || !session
                .catalog
                .as_ref()
                .is_some_and(|c| c.root_id().as_str() == root_id)
        {
            return Err("Volume fermé ou sélection obsolète.".into());
        }
        session.catalog = None;
        Ok(())
    }
}
pub struct VolumeSelectionPermit {
    state: NativeVolumeBrowseState,
    #[cfg(windows)]
    binding: VolumeBinding,
    committed: bool,
}
impl VolumeSelectionPermit {
    pub fn preview(&self) -> String {
        #[cfg(windows)]
        {
            format!("Ouvrir le volume {} ?\nNavigation et analyse bornées de métadonnées uniquement. Dossiers protégés, éléments cachés, autres profils et liens exclus. Si le profil de ce compte est confirmé, seuls ses dossiers personnels ordinaires seront inclus. Aucun contenu lu, aucune écriture ni suppression.",self.binding.root.display())
        }
        #[cfg(not(windows))]
        {
            "Volume non pris en charge.".into()
        }
    }
    pub fn finish_after_confirmation(
        self,
        scans: &NativeScanState,
    ) -> Result<VolumeSelection, String> {
        #[cfg(not(windows))]
        {
            let _ = scans;
            Err("Navigation par volume réservée à Windows NTFS.".into())
        }
        #[cfg(windows)]
        {
            let mut permit = self;
            let root = permit.binding.reopen()?;
            let profile = own_profile(&permit.binding, &root);
            let profile_included = profile.is_some();
            let scope = VolumeScope::new(
                permit.binding.root.clone(),
                permit.binding.identity,
                profile,
            );
            let catalog = NativeCatalog::from_verified_volume(
                &permit.binding,
                root.try_clone().map_err(|_| "Racine indisponible.")?,
                scope.clone(),
            )
            .map_err(message)?;
            catalog
                .list(&ListRequest::new(catalog.root_id().clone(), None, 0, 1).map_err(message)?)
                .map_err(message)?;
            let mut state = permit.state.lock()?;
            if !state.selecting {
                return Err("Sélection expirée.".into());
            }
            let scan =
                scans
                    .begin_selection()?
                    .start_volume(permit.binding.clone(), root, scope)?;
            let output = VolumeSelection {
                root_id: catalog.root_id().as_str().into(),
                root: permit
                    .binding
                    .root
                    .to_str()
                    .ok_or("Lecteur indisponible.")?
                    .into(),
                scan,
                profile_included,
            };
            state.catalog = Some(catalog);
            state.selecting = false;
            permit.committed = true;
            Ok(output)
        }
    }
}
impl Drop for VolumeSelectionPermit {
    fn drop(&mut self) {
        if !self.committed {
            if let Ok(mut state) = self.state.lock() {
                state.selecting = false;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_validation_reports_failure_without_accepting_unsafe_metadata() {
        use VolumeUnavailableReason as Reason;
        let guid = r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\";
        assert!(root_guid_matches(guid, &guid.to_ascii_uppercase()));
        assert!(root_guid_matches(guid.trim_end_matches('\\'), guid));
        assert!(!root_guid_matches(&format!("{guid}folder"), guid));
        assert!(!root_guid_matches(
            r"\\?\Volume{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}\",
            guid
        ));
        assert_eq!(root_metadata_identity("NTFS", 0x10, 4, 5), Ok((4, 5)));
        assert_eq!(
            root_metadata_identity("exFAT", 0x10, 4, 5),
            Err(Reason::UnsupportedFormat)
        );
        assert_eq!(root_metadata_identity("NTFS", 0x16, 4, 5), Ok((4, 5)));
        for flags in [0x11, 0x12, 0x14, 0x30, 0x36] {
            assert_eq!(root_metadata_identity("NTFS", flags, 4, 5), Ok((4, 5)));
        }
        // Every other bit is rejected, including DEVICE, REPARSE and unknown.
        for attr in [
            0x40, 0x80, 0x100, 0x200, 0x400, 0x800, 0x1000, 0x2000, 0x4000, 0x8000, 0x10000,
            0x40000, 0x400000, 0x80000000,
        ] {
            assert_eq!(
                root_metadata_identity("NTFS", 0x10 | attr, 4, 5),
                Err(Reason::RootAttributes)
            );
        }
        assert_eq!(
            root_metadata_identity("NTFS", 0, 4, 5),
            Err(Reason::RootAttributes)
        );
        assert_eq!(
            root_metadata_identity("NTFS", 0x10, 4, 0),
            Err(Reason::RootIdentity)
        );
    }
    #[cfg(windows)]
    #[test]
    fn native_ntfs_runner_root_binding_metadata_only() {
        use std::path::{Component, Prefix};
        let temp = std::env::temp_dir();
        let letter = match temp.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter.to_ascii_uppercase(),
                _ => panic!("Runner: un lecteur local est requis"),
            },
            _ => panic!("Runner: un lecteur local est requis"),
        };
        let root = PathBuf::from(format!("{}:\\", char::from(letter)));
        // No listing, scan, profile discovery or content access.
        let (binding, held) =
            VolumeBinding::observe(&root).expect("Identité NTFS du lecteur de test");
        assert!(binding.root() == root);
        assert!(binding.identity().1 != 0);
        let reopened = binding.reopen().expect("Réouverture de la même identité");
        assert!(binding.verify_held_root(&held).unwrap() == binding.identity());
        assert!(binding.verify_held_root(&reopened).unwrap() == binding.identity());
        let mut wrong_id = binding.clone();
        wrong_id.identity.1 ^= 1;
        assert!(wrong_id.verify_held_root(&held).is_err());
        let mut wrong_guid = binding.clone();
        wrong_guid.guid = r"\\?\Volume{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}\".into();
        assert!(wrong_guid.verify_held_root(&held).is_err());
        let scope = VolumeScope::new(binding.root().to_owned(), binding.identity(), None);
        let catalog = NativeCatalog::from_verified_volume(&binding, held, scope)
            .expect("Catalogue de racine en lecture seule");
        assert_eq!(catalog.breadcrumb(None).unwrap().len(), 1);
        assert!(
            catalog.checked_root_path().is_err(),
            "Pas d'autorité d’écriture"
        );
        // Neither the real drive contents nor user profile are enumerated.
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "only on explicitly attested disposable hosted VHD"]
    fn vhd036_catalogue() {
        let root = super::vhd036_guard::root();
        let (binding, held) = VolumeBinding::observe(&root).expect("VHD NTFS");
        assert!(binding
            .guid
            .eq_ignore_ascii_case(&std::env::var("DFU036_VOLUME_GUID").unwrap()));
        assert_eq!(binding.verify_held_root(&held).unwrap(), binding.identity());
        let scope = VolumeScope::new(root.clone(), binding.identity(), None);
        let catalog = NativeCatalog::from_verified_volume(&binding, held, scope).unwrap();
        assert!(catalog.checked_root_path().is_err(), "read-only catalogue");
        drop(catalog);

        let state = NativeVolumeBrowseState::default();
        let scans = NativeScanState::default();
        let rows = state.options().unwrap();
        let row = rows
            .iter()
            .find(|r| Path::new(&r.root) == root)
            .expect("VHD detected");
        assert!(row.selectable && row.filesystem.as_deref() == Some("NTFS"));
        assert!(state.begin(root.to_str().unwrap()).is_err());
        let permit = state.begin(&row.id).unwrap();
        drop(permit); // cancelled selection must release the slot.
        let selection = state
            .begin(&row.id)
            .unwrap()
            .finish_after_confirmation(&scans)
            .unwrap();
        assert_eq!(selection.root, row.root);
        assert!(!selection.profile_included);
        let page = |parent, offset, limit| {
            state.list(PageRequest {
                root_id: selection.root_id.clone(),
                parent,
                offset,
                limit,
            })
        };
        let roots = page(None, 0, 100).unwrap();
        let fixture = roots
            .items
            .iter()
            .find(|item| item.display_path.ends_with("dfu036-fixture"))
            .unwrap()
            .entry_ref
            .clone();
        assert!(roots
            .items
            .iter()
            .all(|item| !item.display_path.ends_with("Windows")
                && !item.display_path.ends_with("Users")));
        let first = page(Some(fixture.clone()), 0, 2).unwrap();
        let second = page(Some(fixture.clone()), 2, 2).unwrap();
        assert_eq!(
            (first.total, second.total, first.offset, second.offset),
            (4, 4, 0, 2)
        );
        let mut names = Vec::new();
        for entry in first.items.iter().chain(&second.items) {
            let metadata = state.inspect(entry.entry_ref.clone()).unwrap();
            if metadata.kind == "file" {
                assert_eq!(metadata.size_bytes, Some(14));
            }
            names.push(metadata.label);
        }
        names.sort();
        assert_eq!(names, ["alpha.txt", "beta.txt", "ordinary", "école.txt"]);
        assert!(page(
            Some(EntryReference {
                root_id: selection.root_id.clone(),
                id: "../Windows".into()
            }),
            0,
            1
        )
        .is_err());
        assert!(
            state
                .breadcrumb(selection.root_id.clone(), Some(fixture))
                .unwrap()
                .len()
                >= 2
        );
        // Cancellation is idempotent if the tiny fixture already completed.
        scans.cancel(selection.scan.scan_id).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let snapshot = scans.snapshot(selection.scan.scan_id).unwrap();
            if snapshot.status != "running" {
                assert!(matches!(snapshot.status, "completed" | "cancelled"));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        state.close(selection.root_id.clone()).unwrap();
        assert!(page(None, 0, 1).is_err());
        println!(
            "VHD036_BINDING {} {}",
            binding.identity.0, binding.identity.1
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "only after exact hosted VHD detached by the attested harness"]
    fn vhd036_detached() {
        let root = super::vhd036_guard::root();
        assert!(!root.exists());
        let old = VolumeBinding {
            root,
            guid: std::env::var("DFU036_VOLUME_GUID").unwrap(),
            identity: (
                std::env::var("DFU036_SERIAL").unwrap().parse().unwrap(),
                std::env::var("DFU036_ROOT_ID").unwrap().parse().unwrap(),
            ),
        };
        assert!(old.reopen().is_err(), "old real identity must be refused");
    }

    #[test]
    fn forged_path_or_unissued_token_cannot_select_a_volume() {
        let state = NativeVolumeBrowseState::default();
        for token in [r"C:\\", r"\\server\share", "volume-1-0", "root-1", ""] {
            assert!(state.begin(token).is_err());
        }
        assert!(state
            .list(PageRequest {
                root_id: "root-1".into(),
                parent: None,
                offset: 0,
                limit: 1
            })
            .is_err());
        assert!(state.close("root-1".into()).is_err());
    }
}

#[cfg(all(test, windows))]
mod vhd036_guard {
    use std::path::PathBuf;
    pub(super) fn root() -> PathBuf {
        for (name, value) in [
            ("GITHUB_ACTIONS", "true"),
            ("RUNNER_OS", "Windows"),
            ("RUNNER_ARCH", "ARM64"),
            ("RUNNER_ENVIRONMENT", "github-hosted"),
            ("GITHUB_REPOSITORY", "LylianMichel/DiskForge"),
            ("GITHUB_REF", "refs/heads/test/dfu-036-volume-vhd-cloud"),
        ] {
            assert_eq!(std::env::var(name).as_deref(), Ok(value));
        }
        let root = std::env::var("DFU036_ROOT").unwrap();
        let bytes = root.as_bytes();
        assert!(bytes.len() == 3 && bytes[0].is_ascii_uppercase() && &bytes[1..] == b":\\");
        let host = PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
        assert_ne!(
            PathBuf::from(&root).components().next(),
            host.components().next()
        );
        root.into()
    }
}
