use crate::js_number;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct NativeVolume {
    pub id: String,
    pub root: String,
    pub name: String,
    pub filesystem: Option<String>,
    pub kind: Option<String>,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub removable: Option<bool>,
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        path::{Component, Prefix},
        ptr::null_mut,
    };
    use windows_sys::Win32::{
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
            QueryDosDeviceW,
        },
        System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    };

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn text(buffer: &[u16]) -> Option<String> {
        let stop = buffer
            .iter()
            .position(|&value| value == 0)
            .unwrap_or(buffer.len());
        let value = String::from_utf16(&buffer[..stop]).ok()?;
        (!value.is_empty()).then_some(value)
    }

    /// Fail closed for remote, device aliases (SUBST), missing, or unknown drives.
    fn local_drive(letter: u8) -> Option<bool> {
        let root = format!("{}:\\", char::from(letter));
        let root_wide = wide(&root);
        // SAFETY: NUL-terminated drive root, no write pointers.
        let drive_type = unsafe { GetDriveTypeW(root_wide.as_ptr()) };
        if !matches!(drive_type, DRIVE_FIXED | DRIVE_REMOVABLE) {
            return None;
        }
        // QueryDosDeviceW returns a MULTI_SZ. Accept only the current native
        // local volume mapping, not a path alias into an arbitrary folder.
        let device = wide(&format!("{}:", char::from(letter)));
        let mut target = [0u16; 2048];
        // SAFETY: buffers are allocated and passed with their actual length.
        let count =
            unsafe { QueryDosDeviceW(device.as_ptr(), target.as_mut_ptr(), target.len() as u32) };
        if count == 0 {
            return None;
        }
        let target = text(&target)?.to_ascii_lowercase();
        let suffix = target.strip_prefix(r"\device\harddiskvolume")?;
        if suffix.is_empty() || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        Some(drive_type == DRIVE_REMOVABLE)
    }

    pub fn validate_local_folder(path: &Path) -> Result<(), String> {
        let mut components = path.components();
        let letter = match components.next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter.to_ascii_uppercase(),
                _ => return Err("Les chemins réseau ou périphériques sont refusés.".into()),
            },
            _ => return Err("Lecteur local requis.".into()),
        };
        if local_drive(letter).is_none() {
            return Err("Lecteur réseau, alias ou lecteur non local refusé.".into());
        }
        // Prevent DOS short-name aliases for excluded root folders.
        let names = components
            .filter_map(|component| match component {
                Component::Normal(name) => Some(name.to_string_lossy()),
                _ => None,
            })
            .collect::<Vec<_>>();
        if names.first().is_some_and(|name| name.contains('~'))
            || names
                .iter()
                .any(|name| name.ends_with('.') || name.ends_with(' ') || name.contains(':'))
        {
            return Err("Choisissez le nom complet du dossier local.".into());
        }
        Ok(())
    }

    pub fn list_native_volumes() -> Vec<NativeVolume> {
        // SAFETY: no parameters; returns a drive-letter bitmap.
        let mask = unsafe { GetLogicalDrives() };
        (0..26u8)
            .filter_map(|index| {
                if mask & (1u32 << index) == 0 {
                    return None;
                }
                let letter = b'A' + index;
                let removable = local_drive(letter)?;
                let root = format!("{}:\\", char::from(letter));
                let root_wide = wide(&root);
                let mut label = [0u16; 261];
                let mut filesystem = [0u16; 261];
                // SAFETY: NUL-terminated root and correctly-sized writable buffers.
                let info = unsafe {
                    GetVolumeInformationW(
                        root_wide.as_ptr(),
                        label.as_mut_ptr(),
                        label.len() as u32,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        filesystem.as_mut_ptr(),
                        filesystem.len() as u32,
                    )
                } != 0;
                let mut available = 0u64;
                let mut total = 0u64;
                // SAFETY: writable u64 outputs for the corresponding Win32 API.
                let size = unsafe {
                    GetDiskFreeSpaceExW(root_wide.as_ptr(), &mut available, &mut total, null_mut())
                } != 0;
                Some(NativeVolume {
                    id: format!("volume:{root}"),
                    name: (info.then(|| text(&label)).flatten()).unwrap_or_else(|| root.clone()),
                    filesystem: info.then(|| text(&filesystem)).flatten(),
                    kind: None, // Drive type does not establish whether the device is SSD or HDD.
                    total_bytes: size.then(|| js_number(total)).flatten(),
                    free_bytes: size.then(|| js_number(available)).flatten(),
                    removable: Some(removable),
                    root,
                })
            })
            .collect()
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use sysinfo::{DiskKind, Disks};

    pub fn list_native_volumes() -> Vec<NativeVolume> {
        let Ok(disks) = Disks::new_with_refreshed_list() else {
            return Vec::new();
        };
        disks
            .iter()
            .filter_map(|disk| {
                let root = disk.mount_point().to_str()?.to_owned();
                let filesystem = disk
                    .file_system()
                    .to_str()
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned);
                Some(NativeVolume {
                    id: format!("volume:{root}"),
                    name: disk
                        .name()
                        .to_str()
                        .filter(|value| !value.is_empty())
                        .unwrap_or(&root)
                        .to_owned(),
                    filesystem,
                    kind: match disk.kind() {
                        DiskKind::SSD => Some("SSD".into()),
                        DiskKind::HDD => Some("HDD".into()),
                        _ => None,
                    },
                    total_bytes: (disk.total_space() > 0)
                        .then(|| js_number(disk.total_space()))
                        .flatten(),
                    free_bytes: (disk.total_space() > 0)
                        .then(|| js_number(disk.available_space()))
                        .flatten(),
                    removable: Some(disk.is_removable()),
                    root,
                })
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    fn unescape_mount(value: &str) -> Option<String> {
        let mut result = Vec::new();
        let mut bytes = value.bytes();
        while let Some(byte) = bytes.next() {
            if byte == b'\\' {
                let digits = [bytes.next()?, bytes.next()?, bytes.next()?];
                let octal = std::str::from_utf8(&digits).ok()?;
                result.push(u8::from_str_radix(octal, 8).ok()?);
            } else {
                result.push(byte);
            }
        }
        String::from_utf8(result).ok()
    }

    #[cfg(target_os = "linux")]
    pub fn validate_local_folder(path: &Path) -> Result<(), String> {
        // Local kernel metadata only, not file contents in the selected folder.
        let mounts = std::fs::read_to_string("/proc/self/mountinfo")
            .map_err(|_| "Montages locaux indisponibles.")?;
        let mut best: Option<(String, String)> = None;
        for line in mounts.lines() {
            let Some((before, after)) = line.split_once(" - ") else {
                continue;
            };
            let Some(mount) = before.split_whitespace().nth(4).and_then(unescape_mount) else {
                continue;
            };
            let Some(filesystem) = after.split_whitespace().next() else {
                continue;
            };
            if path.starts_with(Path::new(&mount))
                && best
                    .as_ref()
                    .is_none_or(|(previous, _)| mount.len() >= previous.len())
            {
                best = Some((mount, filesystem.into()));
            }
        }
        let (mount, filesystem) = best.ok_or("Montage local inconnu.")?;
        if path == Path::new(&mount) {
            return Err("Choisissez un sous-dossier, pas la racine d'un volume.".into());
        }
        // Reject unknown/remote mounts instead of attempting a scan there.
        if !matches!(
            filesystem.as_str(),
            "ext2"
                | "ext3"
                | "ext4"
                | "xfs"
                | "btrfs"
                | "f2fs"
                | "vfat"
                | "exfat"
                | "ntfs"
                | "ntfs3"
                | "overlay"
                | "tmpfs"
                | "zfs"
        ) {
            return Err("Type de montage non local ou non pris en charge.".into());
        }
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn validate_local_folder(_path: &Path) -> Result<(), String> {
        Err("Validation de lecteur local non disponible sur ce système.".into())
    }
}

pub use platform::{list_native_volumes, validate_local_folder};
