//! Windows-only, NTFS local. Locks all ancestors against rename/deletion and
//! opens the observed source itself with DELETE and no sharing for writes/deletes.
//! No ambient destination, no replace, no fallback and no implicit rollback.
use super::*;
use crate::fileforge_edits::{EditPreview, NativeEditRequest};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{
    ambient_authority,
    fs::{File, OpenOptions, OpenOptionsExt},
};
use diskforge_domain::fileforge::ChildName;
use std::{
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::null,
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            NtCreateFile, FILE_CREATE, FILE_DIRECTORY_FILE, FILE_OPEN_REPARSE_POINT,
            FILE_SYNCHRONOUS_IO_NONALERT,
        },
    },
    Win32::{
        Foundation::{
            CloseHandle, RtlNtStatusToDosError, INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE,
            STATUS_PENDING, STATUS_SUCCESS, UNICODE_STRING, WAIT_OBJECT_0,
        },
        Globalization::{CompareStringOrdinal, CSTR_EQUAL},
        Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE,
            FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
            FILE_SHARE_WRITE, FILE_TRAVERSE, SYNCHRONIZE,
        },
        System::{
            Threading::{WaitForSingleObject, INFINITE},
            IO::IO_STATUS_BLOCK,
        },
    },
};

fn info(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: held file handle, fixed-size output structure.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}
fn info_id(info: &BY_HANDLE_FILE_INFORMATION) -> io::Result<Identity> {
    let id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    if id == 0 {
        return Err(io::Error::other("Identité inconnue."));
    }
    Ok((info.dwVolumeSerialNumber as u64, id))
}
fn check_info(info: &BY_HANDLE_FILE_INFORMATION, directory: bool) -> io::Result<Identity> {
    if forbidden_content_attributes(info.dwFileAttributes)
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || (!directory && info.nNumberOfLinks != 1)
    {
        return Err(io::Error::other(
            "Type, attribut ou identité non pris en charge.",
        ));
    }
    info_id(info)
}
fn file_size(info: &BY_HANDLE_FILE_INFORMATION) -> u64 {
    ((info.nFileSizeHigh as u64) << 32) | info.nFileSizeLow as u64
}
fn open_object(
    parent: &Dir,
    name: &str,
    directory: bool,
    access: u32,
    share: u32,
) -> io::Result<File> {
    checked_name(OsStr::new(name)).map_err(|_| io::Error::other("Nom invalide."))?;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .access_mode(access)
        .share_mode(share)
        .follow(FollowSymlinks::No);
    if directory {
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    }
    parent.open_with(name, &options)
}
pub(super) fn observe_file(parent: &Dir, name: &str, size: u64) -> Option<Identity> {
    let file = open_object(
        parent,
        name,
        false,
        FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )
    .ok()?;
    let observed = info(&file).ok()?;
    if file_size(&observed) != size {
        return None;
    }
    check_info(&observed, false).ok()
}
fn locked_directory(parent: &Dir, name: &str) -> io::Result<Dir> {
    // FILE_SHARE_READ excludes DELETE and WRITE, including a junction conversion
    // through a competing metadata-write handle. All selected ancestors stay
    // held until completion/cancellation; a busy directory fails closed.
    let file = open_object(
        parent,
        name,
        true,
        FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | FILE_TRAVERSE | SYNCHRONIZE,
        FILE_SHARE_READ,
    )?;
    check_info(&info(&file)?, true)?;
    Ok(Dir::from_std_file(file.into_std()))
}
fn refusal(_: impl std::fmt::Display) -> String {
    "Dossier ou source modifié, protégé, occupé ou indisponible.".into()
}
fn require_absent(parent: &Dir, name: &str) -> io::Result<()> {
    match parent.symlink_metadata(name) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(io::Error::from(io::ErrorKind::AlreadyExists)),
        Err(err) => Err(err),
    }
}
fn check_not_case_only(old: &str, new: &str) -> io::Result<()> {
    let old: Vec<u16> = old.encode_utf16().collect();
    let new: Vec<u16> = new.encode_utf16().collect();
    // SAFETY: bounded UTF-16 components; explicit lengths, no termination needed.
    let equal = unsafe {
        CompareStringOrdinal(
            old.as_ptr(),
            old.len() as i32,
            new.as_ptr(),
            new.len() as i32,
            1,
        )
    };
    if equal == 0 || equal == CSTR_EQUAL {
        return Err(io::Error::other(
            "Renommage identique ou uniquement de casse refusé.",
        ));
    }
    Ok(())
}
fn opened_identity(parent: &Dir, name: &str, directory: bool) -> io::Result<Identity> {
    let observed = open_object(
        parent,
        name,
        directory,
        FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )?;
    check_info(&info(&observed)?, directory)
}
struct RenameSource {
    handle: File,
    name: String,
    expected: Identity,
    directory: bool,
    size: Option<u64>,
}
impl RenameSource {
    fn revalidate(&self, parent: &Dir) -> io::Result<()> {
        let current = info(&self.handle)?;
        if check_info(&current, self.directory)? != self.expected
            || current.dwFileAttributes & FILE_ATTRIBUTE_READONLY != 0
            || self.size.is_some_and(|size| file_size(&current) != size)
            || opened_identity(parent, &self.name, self.directory)? != self.expected
        {
            return Err(io::Error::other("Identité de la source modifiée."));
        }
        Ok(())
    }
}
struct LockedParent {
    ancestors: Vec<Dir>,
    ids: Vec<Identity>,
    selected_index: usize,
    display: PathBuf,
}
impl LockedParent {
    fn parent(&self) -> &Dir {
        self.ancestors.last().expect("prepared parent")
    }
    fn parent_id(&self) -> Identity {
        *self.ids.last().expect("prepared parent identity")
    }
    fn revalidate(&self, catalog: &NativeCatalog) -> Result<(), String> {
        for (dir, expected) in self.ancestors.iter().skip(1).zip(&self.ids) {
            if identity(dir).map_err(|_| "Dossier indisponible.")? != *expected
                || expected.0 != catalog.root_identity.0
            {
                return Err("Identité de dossier modifiée ou hors volume.".into());
            }
        }
        if self.ids[self.selected_index - 1] != catalog.root_identity {
            return Err("Racine modifiée.".into());
        }
        require_ntfs(self.parent()).map_err(|_| "Volume non NTFS.")?;
        Ok(())
    }
}
pub(crate) struct EditPlan {
    origin: LockedParent,
    destination: Option<LockedParent>,
    source: Option<RenameSource>,
    new_name: String,
    preview: EditPreview,
}
impl EditPlan {
    pub(crate) fn preview(&self) -> &EditPreview {
        &self.preview
    }
    fn target(&self) -> &LockedParent {
        self.destination.as_ref().unwrap_or(&self.origin)
    }
    pub(crate) fn revalidate(&self, catalog: &NativeCatalog) -> Result<(), String> {
        catalog
            .validate_root_binding()
            .map_err(|_| "Racine modifiée.")?;
        self.origin.revalidate(catalog)?;
        self.target().revalidate(catalog)?;
        require_absent(self.target().parent(), &self.new_name)
            .map_err(|_| "Destination déjà présente ou indisponible.")?;
        if let Some(source) = &self.source {
            source.revalidate(self.origin.parent()).map_err(refusal)?;
            if self.target().parent_id().0 != source.expected.0 {
                return Err("Déplacement entre volumes refusé.".into());
            }
        }
        Ok(())
    }
    pub(crate) fn apply(&self) -> io::Result<()> {
        if let Some(source) = &self.source {
            if let Some(destination) = &self.destination {
                crate::transfer::windows::move_handle_no_replace(
                    &source.handle,
                    destination.parent(),
                    &self.new_name,
                )?;
            } else {
                crate::transfer::windows::rename_handle_no_replace(&source.handle, &self.new_name)?;
            }
            // No rollback by name: verify the exact moved object, old name
            // absent; otherwise the caller revokes scope and reports uncertainty.
            let current = info(&source.handle)?;
            if check_info(&current, source.directory)? != source.expected
                || source.size.is_some_and(|size| file_size(&current) != size)
                || opened_identity(self.target().parent(), &self.new_name, source.directory)?
                    != source.expected
            {
                return Err(io::Error::other("Publication non confirmée."));
            }
            require_absent(self.origin.parent(), &source.name)?;
        } else {
            let created = create_directory_relative(self.origin.parent(), &self.new_name)?;
            let expected = check_info(&info(&created)?, true)?;
            if opened_identity(self.origin.parent(), &self.new_name, true)? != expected {
                return Err(io::Error::other("Création non confirmée."));
            }
        }
        Ok(())
    }
}

impl NativeCatalog {
    pub(crate) fn prepare_edit(
        &self,
        request: &NativeEditRequest,
        name: &ChildName,
    ) -> Result<EditPlan, String> {
        if self.volume_scope.is_some() {
            return Err("Navigation volume en lecture seule.".into());
        }
        self.validate_root_binding()
            .map_err(|_| "Racine FileForge modifiée.")?;
        let data = self.data.lock().map_err(|_| "Catalogue indisponible.")?;
        let mut rename = None;
        let parent = match request {
            NativeEditRequest::CreateDirectory { parent, .. } => parent
                .as_ref()
                .map(|r| EntryRef::new(&r.root_id, &r.id))
                .transpose()
                .map_err(|_| "Référence invalide.")?,
            NativeEditRequest::Rename { entry, .. } | NativeEditRequest::MoveFile { entry, .. } => {
                let reference =
                    EntryRef::new(&entry.root_id, &entry.id).map_err(|_| "Référence invalide.")?;
                self.checked_ref(&reference)
                    .map_err(|_| "Référence étrangère.")?;
                let observed = data
                    .entries
                    .get(reference.id.as_str())
                    .ok_or("Source non observée.")?;
                rename = Some(observed.clone());
                observed
                    .parent
                    .as_ref()
                    .map(|id| EntryRef::new(self.root_id.as_str(), id))
                    .transpose()
                    .map_err(|_| "Parent invalide.")?
            }
        };
        if let Some(reference) = &parent {
            self.checked_ref(reference)
                .map_err(|_| "Parent étranger.")?;
        }
        let origin = self.lock_edit_parent(&data, parent.as_ref())?;
        let destination = if let NativeEditRequest::MoveFile {
            destination_parent, ..
        } = request
        {
            let reference = destination_parent
                .as_ref()
                .map(|r| EntryRef::new(&r.root_id, &r.id))
                .transpose()
                .map_err(|_| "Destination invalide.")?;
            if let Some(reference) = &reference {
                self.checked_ref(reference)
                    .map_err(|_| "Destination étrangère.")?;
            }
            let target = self.lock_edit_parent(&data, reference.as_ref())?;
            if target.parent_id() == origin.parent_id() {
                return Err(
                    "Déplacement dans le même dossier refusé ; utiliser le renommage.".into(),
                );
            }
            Some(target)
        } else {
            None
        };
        let parent = origin.parent();
        let target = destination.as_ref().unwrap_or(&origin);
        let new_name = name.as_str().to_owned();
        require_absent(target.parent(), &new_name)
            .map_err(|_| "Destination déjà présente ou indisponible.")?;
        let source = if let Some(observed) = rename {
            ChildName::new(&observed.name).map_err(|_| "Nom de source ambigu.")?;
            if destination.is_none() {
                check_not_case_only(&observed.name, &new_name)
                    .map_err(|_| "Renommage identique ou uniquement de casse refusé.")?;
            } else if observed.item.kind() != EntryKind::File {
                return Err(
                    "Déplacement limité aux fichiers ordinaires ; dossiers refusés.".into(),
                );
            }
            let directory = observed.item.kind() == EntryKind::Directory;
            let expected = match observed.item.kind() {
                EntryKind::Directory => observed.directory,
                EntryKind::File => observed.file_identity,
                _ => None,
            }
            .ok_or("Identité de source non observée.")?;
            if expected.0 != self.root_identity.0 {
                return Err("Source hors volume.".into());
            }
            let handle = open_object(
                parent,
                &observed.name,
                directory,
                DELETE | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
                FILE_SHARE_READ,
            )
            .map_err(refusal)?;
            let size = observed.item.size_bytes();
            let source = RenameSource {
                handle,
                name: observed.name.clone(),
                expected,
                directory,
                size,
            };
            source.revalidate(parent).map_err(refusal)?;
            Some(source)
        } else {
            None
        };
        let destination_display = target.display.join(&new_name);
        let source_display = source.as_ref().map(|s| origin.display.join(&s.name));
        let preview = EditPreview {
            source: source_display
                .map(|p| {
                    p.to_str()
                        .filter(|s| s.len() <= MAX_DISPLAY_BYTES)
                        .map(str::to_owned)
                        .ok_or("Chemin de confirmation ambigu.")
                })
                .transpose()?,
            moving: destination.is_some(),
            destination: destination_display
                .to_str()
                .filter(|s| s.len() <= MAX_DISPLAY_BYTES)
                .ok_or("Chemin de confirmation ambigu.")?
                .to_owned(),
        };
        Ok(EditPlan {
            origin,
            destination,
            source,
            new_name,
            preview,
        })
    }
    fn lock_edit_parent(
        &self,
        data: &Observations,
        parent: Option<&EntryRef>,
    ) -> Result<LockedParent, String> {
        // Start from the chosen local drive. Lock each existing component
        // using a *relative* no-follow open and compare selected root identity.
        let chosen = Path::new(&self.display);
        crate::volume::validate_local_folder(chosen)?;
        let mut base = PathBuf::new();
        let mut names = Vec::new();
        for part in chosen.components() {
            match part {
                Component::Prefix(prefix) => base.push(prefix.as_os_str()),
                Component::RootDir => base.push(part.as_os_str()),
                Component::Normal(name) => names.push(name.to_str().ok_or("Nom invalide.")?),
                _ => return Err("Racine invalide.".into()),
            }
        }
        if names.is_empty() {
            return Err("Racine du disque refusée.".into());
        }
        let mut ancestors =
            vec![Dir::open_ambient_dir(base, ambient_authority()).map_err(refusal)?];
        let mut ids = Vec::new();
        for component in names {
            let dir = locked_directory(ancestors.last().unwrap(), component).map_err(refusal)?;
            ids.push(identity(&dir).map_err(|_| "Identité de dossier inconnue.")?);
            ancestors.push(dir);
        }
        let selected_index = ancestors.len() - 1;
        if ids.last() != Some(&self.root_identity) {
            return Err("Racine remplacée.".into());
        }
        require_ntfs(ancestors.last().unwrap()).map_err(|_| "Volume non NTFS.")?;
        let mut parents = Vec::new();
        let mut next = parent.map(|reference| reference.id.as_str());
        while let Some(id) = next {
            if parents.len() >= MAX_DEPTH {
                return Err("Profondeur maximale atteinte.".into());
            }
            let observed = data.entries.get(id).ok_or("Parent non observé.")?;
            if observed.item.kind() != EntryKind::Directory {
                return Err("Parent non ordinaire.".into());
            }
            parents.push(observed);
            next = observed.parent.as_deref();
        }
        let mut display = PathBuf::from(&self.display);
        for observed in parents.into_iter().rev() {
            let expected = observed.directory.ok_or("Identité du parent inconnue.")?;
            let dir =
                locked_directory(ancestors.last().unwrap(), &observed.name).map_err(refusal)?;
            if identity(&dir).map_err(|_| "Parent indisponible.")? != expected
                || expected.0 != self.root_identity.0
            {
                return Err("Parent remplacé ou hors volume.".into());
            }
            ids.push(expected);
            ancestors.push(dir);
            display.push(&observed.name);
        }
        let locked = LockedParent {
            ancestors,
            ids,
            selected_index,
            display,
        };
        locked.revalidate(self)?;
        Ok(locked)
    }
}

// NtCreateFile(FILE_CREATE | FILE_DIRECTORY_FILE) is exclusive creation under
// RootDirectory; kernel-level collision refusal, no path concatenation.
fn create_directory_relative(parent: &Dir, name: &str) -> io::Result<File> {
    ChildName::new(name).map_err(|_| io::Error::other("Nom invalide."))?;
    let mut units: Vec<u16> = name.encode_utf16().collect();
    let length = (units.len() * 2) as u16;
    let unicode = Box::new(UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: units.as_mut_ptr(),
    });
    let attrs = Box::new(OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &*unicode,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    });
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    let mut handle = Box::new(INVALID_HANDLE_VALUE);
    // SAFETY: valid locked directory handle; bounded single-component UTF-16
    // buffer and SDK structures live through synchronous NT completion.
    let mut status = unsafe {
        NtCreateFile(
            &mut *handle,
            FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE,
            &*attrs,
            &mut *iosb,
            null(),
            FILE_ATTRIBUTE_DIRECTORY,
            FILE_SHARE_READ,
            FILE_CREATE,
            FILE_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT,
            null(),
            0,
        )
    };
    if status == STATUS_PENDING {
        // Defensive only: synchronous creation normally never returns pending.
        if *handle == INVALID_HANDLE_VALUE
            || (*handle).is_null()
            || unsafe { WaitForSingleObject(*handle, INFINITE) } != WAIT_OBJECT_0
        {
            std::mem::forget(iosb);
            std::mem::forget(attrs);
            std::mem::forget(unicode);
            std::mem::forget(units);
            std::mem::forget(handle);
            return Err(io::Error::other("Création incertaine."));
        }
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS {
        if *handle != INVALID_HANDLE_VALUE && !(*handle).is_null() {
            // SAFETY: unexpected non-null native handle on failure.
            unsafe { CloseHandle(*handle) };
        }
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    if *handle == INVALID_HANDLE_VALUE || (*handle).is_null() {
        return Err(io::Error::other("Handle de création invalide."));
    }
    // SAFETY: successful exclusive native open produced one owned handle.
    Ok(File::from_std(unsafe {
        std::fs::File::from_raw_handle(*handle)
    }))
}
