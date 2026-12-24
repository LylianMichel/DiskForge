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
#[derive(Clone, Debug, Serialize)]
pub struct VolumeOption {
    pub id: String,
    pub root: String,
    pub name: String,
    pub filesystem: Option<String>,
    pub removable: Option<bool>,
    pub selectable: bool,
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
    fn observe(root: &Path) -> Result<(Self, Dir), String> {
        use cap_std::ambient_authority;
        use std::{os::windows::io::AsRawHandle, ptr::null_mut};
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, GetFinalPathNameByHandleW, GetVolumeInformationByHandleW,
            BY_HANDLE_FILE_INFORMATION, VOLUME_NAME_GUID,
        };
        let raw = root.to_str().ok_or("Lecteur non pris en charge.")?;
        let bytes = raw.as_bytes();
        if bytes.len() != 3
            || !bytes[0].is_ascii_uppercase()
            || bytes[1] != b':'
            || bytes[2] != b'\\'
        {
            return Err("Lecteur non pris en charge.".into());
        }
        crate::volume::validate_local_folder(root)?;
        let guid = volume_guid(raw)?;
        // A drive root has no ancestor. Checked DOS mapping + GUID + handle
        // final path reject SUBST/network mappings and replacement races.
        let dir = Dir::open_ambient_dir(root, ambient_authority())
            .map_err(|_| "Racine du volume indisponible.")?;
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
                .is_some_and(|s| {
                    s.trim_end_matches('\\')
                        .eq_ignore_ascii_case(guid.trim_end_matches('\\'))
                })
        {
            return Err("Identité du volume non confirmée.".into());
        }
        if unsafe { GetFileInformationByHandle(dir.as_raw_handle(), &mut info) } == 0
            || unsafe {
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
            return Err("Identité du volume non confirmée.".into());
        }
        let end = filesystem
            .iter()
            .position(|v| *v == 0)
            .ok_or("Système de fichiers inconnu.")?;
        if String::from_utf16(&filesystem[..end]).ok().as_deref() != Some("NTFS")
            || info.dwFileAttributes & 0x10 == 0
            || crate::path_policy::forbidden_content_attributes(info.dwFileAttributes)
        {
            return Err("Volume NTFS local accessible requis.".into());
        }
        let file_id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
        if file_id == 0 {
            return Err("Identité de racine indisponible.".into());
        }
        crate::volume::validate_local_folder(root)?;
        if !volume_guid(raw)?.eq_ignore_ascii_case(&guid) {
            return Err("Le volume a changé.".into());
        }
        Ok((
            Self {
                root: root.to_owned(),
                guid,
                identity: (info.dwVolumeSerialNumber as u64, file_id),
            },
            dir,
        ))
    }
    pub(crate) fn reopen(&self) -> Result<Dir, String> {
        let (current, dir) = Self::observe(&self.root)?;
        if current.root != self.root
            || current.identity != self.identity
            || !current.guid.eq_ignore_ascii_case(&self.guid)
        {
            return Err("Lecteur débranché ou remplacé ; actualisez la liste.".into());
        }
        Ok(dir)
    }
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
    pub(crate) fn identity(&self) -> (u64, u64) {
        self.identity
    }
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
                        VolumeBinding::observe(Path::new(&v.root)).ok()
                    } else {
                        None
                    };
                    let selectable = binding.is_some();
                    if let Some((binding, _)) = binding {
                        options.insert(id.clone(), binding);
                    }
                    VolumeOption {
                        id,
                        root: v.root,
                        name: v.name,
                        filesystem: v.filesystem,
                        removable: v.removable,
                        selectable,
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
