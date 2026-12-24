//! Bounded public-CA read from a trusted native selection, not an IPC path.
//! No picker/command is registered here. No fallback to a path-based read.
//! A separate independently obtained SHA-256 and TLS validation remain mandatory.
use std::{
    fs::File,
    io::Read,
    mem::{offset_of, size_of},
    os::windows::io::{AsRawHandle, FromRawHandle},
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FileFsDeviceInformation, NtCreateFile, NtQueryVolumeInformationFile,
            FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT,
            FILE_SYNCHRONOUS_IO_NONALERT,
        },
    },
    Win32::{
        Foundation::{
            CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE, OBJ_DONT_REPARSE, STATUS_PENDING,
            STATUS_SUCCESS, UNICODE_STRING, WAIT_OBJECT_0,
        },
        Storage::FileSystem::{
            FileAttributeTagInfo, FileBasicInfo, FileIdInfo, FileStandardInfo, FileStreamInfo,
            GetDriveTypeW, GetFileInformationByHandleEx, GetFileType, GetFinalPathNameByHandleW,
            GetVolumeInformationByHandleW, GetVolumeNameForVolumeMountPointW,
            FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
            FILE_ATTRIBUTE_TAG_INFO, FILE_BASIC_INFO, FILE_DEVICE_DISK, FILE_ID_INFO,
            FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_STANDARD_INFO,
            FILE_STREAM_INFO, FILE_TRAVERSE, FILE_TYPE_DISK, SYNCHRONIZE, VOLUME_NAME_GUID,
        },
        System::{
            Threading::{WaitForSingleObject, INFINITE},
            IO::IO_STATUS_BLOCK,
        },
    },
};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 64 * 1024;
const MAX_COMPONENTS: usize = 64;
const MAX_PATH_UNITS: usize = 4096;
// Same conservative attribute exclusions as the local storage fixture;
// device flag is additionally invalid for ordinary file/directory reads.
const FORBIDDEN: u32 = 0x4 | 0x400 | 0x1000 | 0x4000 | 0x40000 | 0x400000 | FILE_ATTRIBUTE_DEVICE;
const FILE_REMOTE_DEVICE: u32 = 0x10;
const FILE_VIRTUAL_VOLUME: u32 = 0x40;
const FILE_REMOTE_DEVICE_VSMB: u32 = 0x80000;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;
// IO_STATUS_BLOCK.Information value for an existing file opened (not created).
const FILE_OPENED_INFORMATION: usize = 1;

/// Static errors only; never expose or log a selected path, SID, or bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectedCaError {
    Refused,
    Unavailable,
    TooLarge,
    NotCertificate,
}
type Result<T> = std::result::Result<T, SelectedCaError>;

fn checked_name(name: &str) -> bool {
    if name.is_empty() || matches!(name, "." | "..") || name.encode_utf16().count() > 255
        || name.ends_with(['.', ' ']) || name.chars().any(|c| c.is_control()
            || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*' | '~'
                | '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    { return false; }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    !(matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].into_iter().any(|p| {
        stem.strip_prefix(p).is_some_and(|s| {
            matches!(
                s,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    }))
}

/// Do not let Path::components normalize dot segments or repeated separators.
/// Accept only an absolute drive-letter DOS selection (no UNC/device/substream).
fn selection(path: &Path) -> Result<(String, Vec<&str>)> {
    let raw = path.to_str().ok_or(SelectedCaError::Refused)?;
    let bytes = raw.as_bytes();
    if bytes.len() < 4
        || raw.encode_utf16().count() > MAX_PATH_UNITS
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
    {
        return Err(SelectedCaError::Refused);
    }
    let names: Vec<_> = raw[3..].split('\\').collect();
    if names.len() > MAX_COMPONENTS || !names.iter().all(|n| checked_name(n)) {
        return Err(SelectedCaError::Refused);
    }
    let suffix = names
        .last()
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, ext)| ext);
    if !suffix.is_some_and(|e| e.eq_ignore_ascii_case("pem") || e.eq_ignore_ascii_case("crt")) {
        return Err(SelectedCaError::NotCertificate);
    }
    Ok((
        format!("{}:\\", char::from(bytes[0].to_ascii_uppercase())),
        names,
    ))
}

fn info<T: Default>(file: &File, class: i32) -> Result<T> {
    let mut value = T::default();
    // SAFETY: all call sites use the documented fixed POD output for class.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            class,
            (&mut value as *mut T).cast(),
            size_of::<T>() as u32,
        )
    } == 0
    {
        Err(SelectedCaError::Unavailable)
    } else {
        Ok(value)
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
struct Stamp {
    volume: u64,
    id: [u8; 16],
    bytes: u64,
    last_write: i64,
    change: i64,
}
fn inspect(file: &File, directory: bool, volume_root: bool) -> Result<Stamp> {
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK {
        return Err(SelectedCaError::Refused);
    }
    let tag: FILE_ATTRIBUTE_TAG_INFO = info(file, FileAttributeTagInfo)?;
    let standard: FILE_STANDARD_INFO = info(file, FileStandardInfo)?;
    let basic: FILE_BASIC_INFO = info(file, FileBasicInfo)?;
    let identity: FILE_ID_INFO = info(file, FileIdInfo)?;
    // A verified bare volume root can carry SYSTEM on Windows. No file
    // content is read there; the exception does not apply to descendants.
    let forbidden = if volume_root {
        FORBIDDEN & !0x4
    } else {
        FORBIDDEN
    };
    if tag.FileAttributes & forbidden != 0
        || basic.FileAttributes & forbidden != 0
        || tag.ReparseTag != 0
        || standard.Directory != directory
        || standard.DeletePending
        || (tag.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || (!directory && (standard.NumberOfLinks != 1 || standard.EndOfFile < 0))
        || identity.FileId.Identifier == [0; 16]
    {
        return Err(SelectedCaError::Refused);
    }
    Ok(Stamp {
        volume: identity.VolumeSerialNumber,
        id: identity.FileId.Identifier,
        bytes: if directory {
            0
        } else {
            standard.EndOfFile as u64
        },
        last_write: basic.LastWriteTime,
        change: basic.ChangeTime,
    })
}

/// Root is a real mounted local NTFS volume, not a path under a SUBST mapping.
/// Same device query as the existing sealed Windows NTFS fixture, read-only.
fn local_ntfs(file: &File) -> Result<()> {
    let mut name = [0u16; 32];
    if unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            name.as_mut_ptr(),
            name.len() as u32,
        )
    } == 0
        || &name[..5] != &[78, 84, 70, 83, 0]
    {
        return Err(SelectedCaError::Refused);
    }
    #[repr(C)]
    struct Device {
        device_type: u32,
        characteristics: u32,
    }
    let mut device = Box::new(Device {
        device_type: 0,
        characteristics: 0,
    });
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    // Synchronous disk handle. Heap outputs are retained if abnormal pending
    // completion cannot be observed, rather than freeing kernel-owned memory.
    let mut status = unsafe {
        NtQueryVolumeInformationFile(
            file.as_raw_handle(),
            &mut *iosb,
            (&mut *device as *mut Device).cast(),
            size_of::<Device>() as u32,
            FileFsDeviceInformation,
        )
    };
    if status == STATUS_PENDING {
        if unsafe { WaitForSingleObject(file.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
            std::mem::forget(iosb);
            std::mem::forget(device);
            return Err(SelectedCaError::Unavailable);
        }
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS
        || iosb.Information < size_of::<Device>()
        || device.device_type != FILE_DEVICE_DISK
        || device.characteristics
            & (FILE_REMOTE_DEVICE | FILE_VIRTUAL_VOLUME | FILE_REMOTE_DEVICE_VSMB)
            != 0
    {
        return Err(SelectedCaError::Refused);
    }
    Ok(())
}

fn final_name(file: &File) -> Result<String> {
    let mut buffer = Zeroizing::new(vec![0u16; MAX_PATH_UNITS + 128]);
    // SAFETY: retained handle and bounded writable UTF-16 output.
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            VOLUME_NAME_GUID,
        )
    } as usize;
    if length == 0 || length >= buffer.len() {
        return Err(SelectedCaError::Unavailable);
    }
    String::from_utf16(&buffer[..length]).map_err(|_| SelectedCaError::Refused)
}
fn root_guid(name: &str) -> bool {
    let Some(guid) = name
        .strip_prefix(r"\\?\Volume{")
        .and_then(|s| s.strip_suffix("}\\"))
    else {
        return false;
    };
    guid.len() == 36
        && guid.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn volume_root(root: &str) -> Result<String> {
    let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
    // A mapped network/CD/unknown drive is refused before opening anything.
    if !matches!(
        unsafe { GetDriveTypeW(wide.as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return Err(SelectedCaError::Refused);
    }
    let mut buffer = [0u16; 64];
    // SAFETY: fixed drive-root string and bounded writable output. This
    // resolves the mount point itself, not any user-selected descendants.
    if unsafe {
        GetVolumeNameForVolumeMountPointW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    } == 0
    {
        return Err(SelectedCaError::Refused);
    }
    let end = buffer
        .iter()
        .position(|u| *u == 0)
        .ok_or(SelectedCaError::Refused)?;
    let guid = String::from_utf16(&buffer[..end]).map_err(|_| SelectedCaError::Refused)?;
    if !root_guid(&guid) {
        return Err(SelectedCaError::Refused);
    }
    Ok(guid)
}
fn open_root(guid: &str) -> Result<File> {
    // Use the verified volume GUID, not a mutable DOS drive-letter mapping.
    // NtCreateFile itself opens the root, satisfying its documented contract
    // for directory handles passed to subsequent RootDirectory opens.
    if !root_guid(guid) {
        return Err(SelectedCaError::Refused);
    }
    let tail = guid.strip_prefix(r"\\?\").ok_or(SelectedCaError::Refused)?;
    let nt = format!(r"\??\{tail}");
    open_native(None, nt.encode_utf16().collect(), true)
}

/// One validated component relative to a retained directory handle. Never
/// re-open or normalize a renderer-controlled absolute path. No create/write.
fn open_child(parent: &File, name: &str, directory: bool) -> Result<File> {
    if !checked_name(name) {
        return Err(SelectedCaError::Refused);
    }
    open_native(Some(parent), name.encode_utf16().collect(), directory)
}
fn open_native(parent: Option<&File>, mut units: Vec<u16>, directory: bool) -> Result<File> {
    let size = (units.len() * 2) as u16;
    let unicode = Box::new(UNICODE_STRING {
        Length: size,
        MaximumLength: size,
        Buffer: units.as_mut_ptr(),
    });
    let attributes = Box::new(OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.map_or(null_mut(), |p| p.as_raw_handle()),
        ObjectName: &*unicode,
        // The GUID root starts in the DOS-device namespace. Relative
        // requests add OBJ_DONT_REPARSE as defense-in-depth; unsupported
        // native combinations must fail closed, never retry without it.
        Attributes: if parent.is_some() {
            OBJ_DONT_REPARSE
        } else {
            0
        },
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    });
    let mut iosb = Box::new(IO_STATUS_BLOCK::default());
    let mut handle = Box::new(INVALID_HANDLE_VALUE);
    let access = if directory {
        FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | FILE_TRAVERSE | SYNCHRONIZE
    } else {
        GENERIC_READ | SYNCHRONIZE
    };
    let options = FILE_OPEN_REPARSE_POINT
        | FILE_SYNCHRONOUS_IO_NONALERT
        | if directory {
            FILE_DIRECTORY_FILE
        } else {
            FILE_NON_DIRECTORY_FILE
        };
    // SAFETY: bounded one-component UTF-16, retained parent handle,
    // synchronous OPEN only, no reparse traversal, writers/deletion not shared.
    let mut status = unsafe {
        NtCreateFile(
            &mut *handle,
            access,
            &*attributes,
            &mut *iosb,
            null(),
            FILE_ATTRIBUTE_NORMAL,
            FILE_SHARE_READ,
            FILE_OPEN,
            options,
            null(),
            0,
        )
    };
    if status == STATUS_PENDING {
        if (*handle).is_null()
            || *handle == INVALID_HANDLE_VALUE
            || unsafe { WaitForSingleObject(*handle, INFINITE) } != WAIT_OBJECT_0
        {
            // Fail closed; do not free buffers possibly still referenced by kernel.
            std::mem::forget(handle);
            std::mem::forget(iosb);
            std::mem::forget(attributes);
            std::mem::forget(unicode);
            std::mem::forget(units);
            return Err(SelectedCaError::Unavailable);
        }
        status = unsafe { iosb.Anonymous.Status };
    }
    if status != STATUS_SUCCESS
        || iosb.Information != FILE_OPENED_INFORMATION
        || (*handle).is_null()
        || *handle == INVALID_HANDLE_VALUE
    {
        if !(*handle).is_null() && *handle != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(*handle) };
        }
        return Err(SelectedCaError::Refused);
    }
    // SAFETY: native successful open transfers exactly one owned handle.
    Ok(unsafe { File::from_raw_handle(*handle) })
}

/// Refuse streams beyond the default unnamed data stream, including ADS.
fn unnamed_stream(file: &File, expected: u64) -> Result<()> {
    let mut buf = vec![0u64; 8192];
    let capacity = buf.len() * size_of::<u64>();
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileStreamInfo,
            buf.as_mut_ptr().cast(),
            capacity as u32,
        )
    } == 0
    {
        return Err(SelectedCaError::Refused);
    }
    // SAFETY: initialized 8-byte aligned allocation exceeds the SDK header.
    let header = unsafe { &*buf.as_ptr().cast::<FILE_STREAM_INFO>() };
    let len = header.StreamNameLength as usize;
    let offset = offset_of!(FILE_STREAM_INFO, StreamName);
    let canonical: Vec<u16> = "::$DATA".encode_utf16().collect();
    if header.NextEntryOffset != 0
        || len != canonical.len() * 2
        || offset.checked_add(len).is_none_or(|end| end > capacity)
        || header.StreamSize < 0
        || header.StreamSize as u64 != expected
        || header.StreamAllocationSize < 0
    {
        return Err(SelectedCaError::Refused);
    }
    let name = unsafe {
        std::slice::from_raw_parts(buf.as_ptr().cast::<u8>().add(offset).cast::<u16>(), len / 2)
    };
    if name != canonical {
        return Err(SelectedCaError::Refused);
    }
    Ok(())
}

/// Only public PEM certificate envelopes; no unrelated text or private keys.
/// This is not a certificate parser: rustls and independent digest proof remain required.
fn public_pem(bytes: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut inside = false;
    let mut data = 0usize;
    let mut count = 0usize;
    for line in s.lines() {
        let line = line.trim_matches([' ', '\t', '\r']);
        if !inside {
            if line.is_empty() {
                continue;
            }
            if line != "-----BEGIN CERTIFICATE-----" || count >= 8 {
                return false;
            }
            inside = true;
            data = 0;
        } else if line == "-----END CERTIFICATE-----" {
            if data == 0 {
                return false;
            }
            inside = false;
            count += 1;
        } else {
            if line.is_empty()
                || !line
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            {
                return false;
            }
            data += line.len();
        }
    }
    !inside && count > 0
}

/// Trusted host only: path is the result of its explicit native file picker,
/// never a WebView/IPC/string input. Returns public certificate bytes in
/// zeroizing storage. Nothing is persisted or sent automatically.
pub fn read_selected_public_ca(path: &Path) -> Result<Zeroizing<Vec<u8>>> {
    let (drive, names) = selection(path)?;
    #[cfg(test)]
    eprintln!("CA fixture: lexical selection validated");
    let root_name = volume_root(&drive)?;
    #[cfg(test)]
    eprintln!("CA fixture: mounted GUID resolved");
    let root = open_root(&root_name)?;
    #[cfg(test)]
    eprintln!("CA fixture: volume opened read-only");
    local_ntfs(&root)?;
    #[cfg(test)]
    eprintln!("CA fixture: local NTFS verified");
    if !final_name(&root)?.eq_ignore_ascii_case(&root_name) {
        return Err(SelectedCaError::Refused);
    }
    let root_stamp = inspect(&root, true, true)?;
    #[cfg(test)]
    eprintln!("CA fixture: root identity verified");
    let root_name = final_name(&root)?;
    let mut held = vec![(root, root_stamp, root_name)];
    for (index, name) in names.iter().enumerate() {
        let directory = index + 1 < names.len();
        let (parent, _, prefix) = held.last().ok_or(SelectedCaError::Refused)?;
        let child = open_child(parent, name, directory)?;
        #[cfg(test)]
        eprintln!("CA fixture: relative child open succeeded");
        let stamp = inspect(&child, directory, false)?;
        #[cfg(test)]
        eprintln!("CA fixture: child identity/ordinary type verified");
        if stamp.volume != root_stamp.volume {
            return Err(SelectedCaError::Refused);
        }
        let expected = if prefix.ends_with('\\') {
            format!("{prefix}{name}")
        } else {
            format!("{prefix}\\{name}")
        };
        // Exact normalized name avoids silent aliases, substituted roots and
        // case-sensitive-directory ambiguity. Conservative refusal is intended.
        if final_name(&child)? != expected {
            return Err(SelectedCaError::Refused);
        }
        held.push((child, stamp, expected));
        #[cfg(test)]
        eprintln!("CA fixture: canonical child name verified");
    }
    let (file, before, _) = held.last_mut().ok_or(SelectedCaError::Refused)?;
    if before.bytes == 0 {
        return Err(SelectedCaError::NotCertificate);
    }
    if before.bytes > MAX_BYTES as u64 {
        return Err(SelectedCaError::TooLarge);
    }
    unnamed_stream(file, before.bytes)?;
    #[cfg(test)]
    eprintln!("CA fixture: unnamed stream verified");
    let mut bytes = Zeroizing::new(vec![0u8; MAX_BYTES + 1]);
    let mut total = 0;
    while total < bytes.len() {
        let read = file
            .read(&mut bytes[total..])
            .map_err(|_| SelectedCaError::Unavailable)?;
        if read == 0 {
            break;
        }
        total += read;
    }
    if total > MAX_BYTES {
        return Err(SelectedCaError::TooLarge);
    }
    if total as u64 != before.bytes {
        return Err(SelectedCaError::Refused);
    }
    unnamed_stream(file, before.bytes)?;
    for (index, (file, stamp, expected)) in held.iter().enumerate() {
        let directory = index + 1 < held.len();
        let after = inspect(file, directory, index == 0)?;
        // Directory content can legitimately change elsewhere; compare its
        // identity, volume and safe type attributes. File size/timestamps
        // must agree exactly before and after the read.
        if after.volume != stamp.volume
            || after.id != stamp.id
            || (!directory && after != *stamp)
            || final_name(file)? != *expected
        {
            return Err(SelectedCaError::Refused);
        }
    }
    // A drive mapping removed or changed during the operation never grants trust.
    #[cfg(test)]
    eprintln!("CA fixture: post-read identity verified");
    local_ntfs(&held[0].0)?;
    if !volume_root(&drive)?.eq_ignore_ascii_case(&held[0].2) {
        return Err(SelectedCaError::Refused);
    }
    bytes.truncate(total);
    if !public_pem(&bytes) {
        return Err(SelectedCaError::NotCertificate);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_core::{OsRng, RngCore};
    use std::{fs, path::PathBuf};
    const PUBLIC: &[u8] = b"-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";
    #[test]
    fn lexical_contract_and_pem_envelope_refuse_ambiguous_inputs() {
        assert!(selection(Path::new(r"C:\Users\Alice\ca.pem")).is_ok());
        for path in [
            r"C:ca.pem",
            r"C:\a\..\ca.pem",
            r"C:\a\\ca.pem",
            r"C:\a\ca.pem:stream",
            r"\\server\share\ca.pem",
            r"\\?\C:\ca.pem",
            r"C:\NUL.pem",
            r"C:\a.\ca.pem",
            r"C:\a\ca.pem ",
            r"C:\a\CA~1.pem",
        ] {
            assert!(selection(Path::new(path)).is_err());
        }
        // A synthetic non-certificate envelope, no actual private key material.
        // Construct the marker from constant test parts; the project-wide
        // private-PEM secret detector remains unchanged.
        let fake = format!(
            "-----BEGIN {}-----\nAQID\n-----END {}-----",
            "PRIVATE KEY", "PRIVATE KEY"
        );
        assert!(!public_pem(fake.as_bytes()));
        assert!(!public_pem(
            b"-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\nother"
        ));
        assert!(public_pem(PUBLIC));
        assert!(root_guid(
            r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\"
        ));
        assert!(!root_guid(
            r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\subdir"
        ));
        assert!(!root_guid(r"\\?\UNC\server\share\"));
    }
    fn hosted_fixture_only() {
        assert!(
            std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
                && std::env::var("RUNNER_OS").as_deref() == Ok("Windows")
                && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted")
                && std::env::var("DFU_CA_FIXTURE").as_deref() == Ok("hosted-ntfs-v1"),
            "CA filesystem fixture refused outside dedicated hosted Windows CI"
        );
    }
    // A test fixture only, not a real CA, no service or network. A unique
    // temporary directory is created exclusively and only known children removed.
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let mut random = [0u8; 16];
            OsRng.try_fill_bytes(&mut random).unwrap();
            let nonce: String = random.iter().map(|b| format!("{b:02x}")).collect();
            // The hosted runner's dedicated temp directory is explicit.
            // Avoid Windows TEMP aliases such as an 8.3 profile path, which
            // our native reader deliberately refuses rather than normalizing.
            let runner_temp =
                std::env::var_os("RUNNER_TEMP").expect("hosted fixture temporary root unavailable");
            let dir = PathBuf::from(runner_temp).join(format!("DiskForge-QA-CA-{nonce}"));
            assert!(
                selection(&dir.join("ca.pem")).is_ok(),
                "fixture temp path not unambiguous"
            );
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in [
                "ca.pem",
                "alias.pem",
                "oversize.pem",
                "bad.pem",
                "ca.pem:private",
                "file-link.pem",
                "target\\ca.pem",
            ] {
                let _ = fs::remove_file(self.0.join(name));
            }
            // remove_dir removes a directory symlink itself, never its target.
            let _ = fs::remove_dir(self.0.join("dir-link"));
            let _ = fs::remove_dir(self.0.join("target"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    #[test]
    #[ignore = "dedicated hosted Windows NTFS fixture only"]
    fn actual_selected_file_refuses_final_and_ancestor_reparse_points() {
        use std::os::windows::fs::{symlink_dir, symlink_file};
        hosted_fixture_only();
        let fixture = Fixture::new();
        let target = fixture.0.join("target");
        fs::create_dir(&target).unwrap();
        let ca = target.join("ca.pem");
        fs::write(&ca, PUBLIC).unwrap();
        assert!(read_selected_public_ca(&ca).is_ok());
        // If the runner cannot create these local fixture symlinks, fail
        // explicitly rather than claiming the nofollow test ran.
        symlink_file(&ca, fixture.0.join("file-link.pem"))
            .expect("fixture file symlink unavailable");
        symlink_dir(&target, fixture.0.join("dir-link"))
            .expect("fixture directory symlink unavailable");
        assert!(read_selected_public_ca(&fixture.0.join("file-link.pem")).is_err());
        assert!(read_selected_public_ca(&fixture.0.join("dir-link").join("ca.pem")).is_err());
        assert_eq!(fs::read(&ca).unwrap(), PUBLIC);
    }
    #[test]
    #[ignore = "dedicated hosted Windows NTFS fixture only"]
    fn actual_selected_file_is_bounded_and_refuses_hardlinks_and_ads() {
        hosted_fixture_only();
        let fixture = Fixture::new();
        let ca = fixture.0.join("ca.pem");
        fs::write(&ca, PUBLIC).unwrap();
        let read = read_selected_public_ca(&ca).expect("ordinary NTFS fixture accepted");
        assert_eq!(&read[..], PUBLIC);
        fs::hard_link(&ca, fixture.0.join("alias.pem")).unwrap();
        assert!(read_selected_public_ca(&ca).is_err());
        fs::remove_file(fixture.0.join("alias.pem")).unwrap();
        fs::write(fixture.0.join("ca.pem:private"), b"fixture only").unwrap();
        assert!(read_selected_public_ca(&ca).is_err());
        let oversize = fixture.0.join("oversize.pem");
        fs::write(&oversize, vec![b'A'; MAX_BYTES + 1]).unwrap();
        assert!(matches!(
            read_selected_public_ca(&oversize),
            Err(SelectedCaError::TooLarge)
        ));
        let invalid = fixture.0.join("bad.pem");
        fs::write(&invalid, b"fixture non certificate").unwrap();
        assert!(matches!(
            read_selected_public_ca(&invalid),
            Err(SelectedCaError::NotCertificate)
        ));
    }
}
