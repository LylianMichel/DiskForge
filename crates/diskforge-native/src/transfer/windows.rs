//! Windows-only adapter. FileRenameInformation with ReplaceIfExists=false, by handle.
use super::*;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::OpenOptionsExt;
use std::{
    mem::{offset_of, size_of},
    os::windows::{ffi::OsStrExt, fs::MetadataExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::{
    Wdk::Storage::FileSystem::{
        FileRenameInformation, NtSetInformationFile, FILE_RENAME_INFORMATION,
    },
    Win32::{
        Foundation::{
            RtlNtStatusToDosError, HANDLE, STATUS_PENDING, STATUS_SUCCESS, WAIT_OBJECT_0,
        },
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetFileInformationByHandle, GetFinalPathNameByHandleW,
            GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE,
        },
        System::{
            Threading::{WaitForSingleObject, INFINITE},
            IO::IO_STATUS_BLOCK,
        },
    },
};

fn file_id(handle: HANDLE) -> io::Result<(u32, u64)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: valid borrowed file/directory handle; writable fixed-size structure.
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    if id == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Identité du fichier inconnue",
        ));
    }
    Ok((info.dwVolumeSerialNumber, id))
}
fn local_ntfs(handle: HANDLE) -> io::Result<()> {
    let mut fs = [0u16; 64];
    // SAFETY: handle valid for the duration, optional unused outputs are null.
    if unsafe {
        GetVolumeInformationByHandleW(
            handle,
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let name = String::from_utf16_lossy(&fs[..fs.iter().position(|v| *v == 0).unwrap_or(fs.len())]);
    if name != "NTFS" {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "V0.4 : seuls les volumes NTFS locaux sont pris en charge",
        ));
    }
    Ok(())
}
fn final_path(handle: HANDLE) -> io::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buf = vec![0u16; 32768];
    // SAFETY: valid borrowed handle, writable buffer with the declared length.
    let n = unsafe { GetFinalPathNameByHandleW(handle, buf.as_mut_ptr(), buf.len() as u32, 0) }
        as usize;
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    if n >= buf.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Chemin trop long",
        ));
    }
    Ok(std::ffi::OsString::from_wide(&buf[..n]).into())
}
fn checked_directory(path: &Path) -> Result<Dir, String> {
    if !journal::safe_display_path(path) {
        return Err("Chemin de confirmation ambigu ou non représentable.".into());
    }
    crate::volume::validate_local_folder(path)?;
    let dir = diskforge_scanner::open_selected_root(path)
        .map_err(|e| format!("Dossier refusé : {e:?}"))?;
    local_ntfs(dir.as_raw_handle()).map_err(|e| e.to_string())?;
    Ok(dir)
}
pub(super) fn open_source(path: &Path) -> Result<File, String> {
    let parent = checked_directory(path.parent().ok_or("Dossier source inconnu")?)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Nom source invalide")?;
    if !journal::safe_name(name) {
        return Err("Nom source non autorisé.".into());
    }
    let meta = parent.symlink_metadata(name).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.is_symlink() {
        return Err("Source non ordinaire.".into());
    }
    let mut options = OpenOptions::new();
    // A selected source is opened for reading only; exclude concurrent writers
    // and deletion for the lifetime of the plan/operation.
    options
        .read(true)
        .follow(FollowSymlinks::No)
        .share_mode(FILE_SHARE_READ);
    let file = parent
        .open_with(name, &options)
        .map_err(|e| e.to_string())?;
    let native = file
        .try_clone()
        .and_then(|f| f.into_std().metadata())
        .map_err(|e| e.to_string())?;
    if !native.is_file()
        || crate::path_policy::forbidden_content_attributes(native.file_attributes())
    {
        return Err("Attribut source incompatible.".into());
    }
    if meta.len() != native.len() {
        return Err("Source modifiée.".into());
    }
    Ok(file)
}
pub(super) fn open_destination(path: &Path) -> Result<Dir, String> {
    checked_directory(path)
}
pub(super) fn available(dir: &Dir, chosen: &Path) -> Result<u64, String> {
    let fresh = checked_directory(chosen)?;
    if file_id(fresh.as_raw_handle()).map_err(|e| e.to_string())?
        != file_id(dir.as_raw_handle()).map_err(|e| e.to_string())?
    {
        return Err("Dossier destination modifié depuis la sélection.".into());
    }
    let real = final_path(dir.as_raw_handle()).map_err(|e| e.to_string())?;
    crate::volume::validate_local_folder(&real)?;
    let wide: Vec<u16> = real
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free = 0u64;
    // SAFETY: NUL-terminated actual selected-directory path, writable u64.
    if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, null_mut(), null_mut()) } == 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(free)
}
pub(super) fn revalidate_source(source: &File, chosen: &Path, expected: u64) -> Result<(), String> {
    let fresh = open_source(chosen)?;
    if file_id(fresh.as_raw_handle()).map_err(|e| e.to_string())?
        != file_id(source.as_raw_handle()).map_err(|e| e.to_string())?
        || fresh.metadata().map_err(|e| e.to_string())?.len() != expected
    {
        return Err("Source modifiée depuis la sélection.".into());
    }
    Ok(())
}

/// Re-open the expected part without following a link, compare its identity
/// to the held part handle. The second handle only requests READ access; its
/// generous sharing flags permit coexistence with the already exclusive
/// writer/delete handle, not concurrent modifications of that original handle.
pub(super) fn revalidate_partial(dir: &Dir, partial: &PartialCopy) -> io::Result<()> {
    use cap_fs_ext::OsMetadataExt;
    let metadata = dir.symlink_metadata(&partial.name)?;
    if !metadata.is_file() || metadata.is_symlink() || metadata.file_attributes() & 0x400 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Partiel non ordinaire",
        ));
    }
    let mut options = OpenOptions::new();
    options
        .read(true)
        .follow(FollowSymlinks::No)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    let observed = dir.open_with(&partial.name, &options)?;
    if file_id(observed.as_raw_handle())? != file_id(partial.file.as_raw_handle())? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Identité du partiel modifiée",
        ));
    }
    Ok(())
}

/// The exact open part is renamed into the open destination directory.
/// No ambient destination path and no replacement flag. If the filesystem
/// refuses this primitive, the verified part is retained; no unsafe fallback.
pub(super) fn publish(partial: &mut PartialCopy, dir: &Dir, name: &str) -> io::Result<()> {
    journal::require_absent(dir, name)?;
    rename_handle_no_replace(&partial.file, name)
}

/// Shared same-parent NTFS rename of an exact locked handle, with no overwrite.
/// Caller must have checked the selected root, handle identity and confirmation.
pub(crate) fn rename_handle_no_replace(file: &File, name: &str) -> io::Result<()> {
    rename_handle_relative_no_replace(file, None, name)
}

/// Cross-parent rename only through an already held destination directory.
pub(crate) fn move_handle_no_replace(file: &File, destination: &Dir, name: &str) -> io::Result<()> {
    local_ntfs(file.as_raw_handle())?;
    local_ntfs(destination.as_raw_handle())?;
    if file_id(file.as_raw_handle())?.0 != file_id(destination.as_raw_handle())?.0 {
        return Err(io::Error::other("Déplacement entre volumes refusé."));
    }
    rename_handle_relative_no_replace(file, Some(destination), name)
}

fn rename_handle_relative_no_replace(
    file: &File,
    destination: Option<&Dir>,
    name: &str,
) -> io::Result<()> {
    if !journal::safe_name(name) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let units: Vec<u16> = name.encode_utf16().collect();
    #[repr(C)]
    struct RenameBuffer {
        flags: u32,
        root: HANDLE,
        length: u32,
        name: [u16; 256],
    }
    // Assert ABI compatibility with the SDK rather than relying on padding.
    assert_eq!(
        offset_of!(RenameBuffer, root),
        offset_of!(FILE_RENAME_INFORMATION, RootDirectory)
    );
    assert_eq!(
        offset_of!(RenameBuffer, length),
        offset_of!(FILE_RENAME_INFORMATION, FileNameLength)
    );
    assert_eq!(
        offset_of!(RenameBuffer, name),
        offset_of!(FILE_RENAME_INFORMATION, FileName)
    );
    let mut buffer = Box::new(RenameBuffer {
        flags: 0,
        // NULL is same-parent; otherwise use the exact locked destination handle.
        root: destination.map_or(null_mut(), |dir| dir.as_raw_handle()),
        length: (units.len() * 2) as u32,
        name: [0; 256],
    });
    buffer.name[..units.len()].copy_from_slice(&units);
    // The Win32 SetFileInformationByHandle wrapper resolves a bare name
    // against the process CWD (CI observed ERROR_NOT_SAME_DEVICE). The native
    // NtSetInformationFile FileRenameInformation contract explicitly renames
    // a single component with NULL RootDirectory in the current parent.
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    // SAFETY: checked ABI layout and bounded simple UTF-16 name, buffers live
    // through completion, synchronous part handle opened without OVERLAPPED,
    // ReplaceIfExists=false. No ambient destination path is used.
    let mut status = unsafe {
        NtSetInformationFile(
            file.as_raw_handle(),
            &mut *iosb,
            (&*buffer as *const RenameBuffer).cast(),
            size_of::<RenameBuffer>() as u32,
            FileRenameInformation,
        )
    };
    if status == STATUS_PENDING {
        // Defensive handling if a driver returns pending despite synchronous
        // open. Never release the buffers while the operation may use them.
        if unsafe { WaitForSingleObject(file.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
            std::mem::forget(iosb);
            std::mem::forget(buffer);
            return Err(io::Error::other(
                "Publication incertaine : attente du noyau impossible",
            ));
        }
        // SAFETY: completion signalled, IO_STATUS_BLOCK now contains a status.
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS {
        // SAFETY: pure NTSTATUS-to-Win32-error translation.
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    Ok(())
}
