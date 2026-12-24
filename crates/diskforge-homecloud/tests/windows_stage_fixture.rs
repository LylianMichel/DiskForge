//! Windows-only, test-only NTFS staging experiment. Never a server, IPC or
//! production adapter. Every write is within a new private temporary fixture.
#![cfg(windows)]

use rand_core::{OsRng, RngCore};
use std::{
    ffi::c_void,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    mem::{size_of, zeroed},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FileFsDeviceInformation, NtCreateFile, NtQueryVolumeInformationFile, FILE_CREATE,
            FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT,
            FILE_SYNCHRONOUS_IO_NONALERT, FILE_WRITE_THROUGH,
        },
    },
    Win32::{
        Foundation::{
            CloseHandle, LocalFree, RtlNtStatusToDosError, GENERIC_READ, GENERIC_WRITE, HANDLE,
            INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE, STATUS_PENDING, STATUS_SUCCESS,
            UNICODE_STRING, WAIT_OBJECT_0,
        },
        Security::{
            AclSizeInformation,
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
            },
            EqualSid, GetAce, GetAclInformation, GetSecurityDescriptorControl, GetTokenInformation,
            TokenUser, ACCESS_ALLOWED_ACE, ACL, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION,
            OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
            SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
        },
        Storage::FileSystem::{
            CreateDirectoryW, CreateFileW, FileAttributeTagInfo, FileIdInfo, FileStandardInfo,
            FlushFileBuffers, GetFileInformationByHandleEx, GetFileType,
            GetVolumeInformationByHandleW, DELETE, FILE_ALL_ACCESS, FILE_ATTRIBUTE_NORMAL,
            FILE_ATTRIBUTE_TAG_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_ID_INFO, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, FILE_TRAVERSE, FILE_TYPE_DISK,
            OPEN_EXISTING, READ_CONTROL, SYNCHRONIZE,
        },
        System::{
            Threading::{GetCurrentProcess, OpenProcessToken, WaitForSingleObject, INFINITE},
            IO::IO_STATUS_BLOCK,
        },
    },
};

// Matches the existing HomeCloud bound, not a new upload service.
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const FORBIDDEN: u32 = 0x4 | 0x400 | 0x1000 | 0x4000 | 0x40000 | 0x400000;
const FILE_PERSISTENT_ACLS: u32 = 0x8;
const FILE_REMOTE_DEVICE: u32 = 0x10;
const FILE_VIRTUAL_VOLUME: u32 = 0x40;
const FILE_READ_ONLY_DEVICE: u32 = 0x2;
const FILE_DEVICE_DISK: u32 = 7;

fn refused() -> io::Error {
    io::Error::other("NTFS fixture capability refused")
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
fn checked(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct Allocated(*mut c_void);
impl Drop for Allocated {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: pointer returned by a LocalAlloc-backed Windows API.
            unsafe { LocalFree(self.0) };
        }
    }
}

struct OwnedToken(HANDLE);
impl Drop for OwnedToken {
    fn drop(&mut self) {
        // SAFETY: uniquely owned token handle, not the pseudo process handle.
        unsafe { CloseHandle(self.0) };
    }
}

// Aligned storage retains the TOKEN_USER and the SID to which it points.
struct FixtureSid {
    token_user: Vec<usize>,
}
impl FixtureSid {
    fn current() -> io::Result<Self> {
        let mut token = null_mut();
        checked(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
        let token = OwnedToken(token);
        let mut bytes = 0u32;
        // SAFETY: ordinary two-pass API; null output reports required size.
        unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut bytes) };
        if bytes < size_of::<TOKEN_USER>() as u32 || bytes > 64 * 1024 {
            return Err(refused());
        }
        let mut words = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        checked(unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                words.as_mut_ptr().cast(),
                bytes,
                &mut bytes,
            )
        })?;
        Ok(Self { token_user: words })
    }
    fn ptr(&self) -> PSID {
        // SAFETY: GetTokenInformation filled this aligned, retained buffer.
        unsafe { (*(self.token_user.as_ptr().cast::<TOKEN_USER>())).User.Sid }
    }
    fn string(&self) -> io::Result<String> {
        let mut ptr = null_mut();
        checked(unsafe { ConvertSidToStringSidW(self.ptr(), &mut ptr) })?;
        let allocated = Allocated(ptr.cast());
        if allocated.0.is_null() {
            return Err(refused());
        }
        let mut len = 0;
        // SAFETY: API returns NUL-terminated SID string; bound traversal.
        while len < 256 && unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        if len == 256 {
            return Err(refused());
        }
        String::from_utf16(unsafe { std::slice::from_raw_parts(ptr, len) }).map_err(|_| refused())
    }
    fn descriptor(&self, permissive: bool) -> io::Result<Allocated> {
        let sid = self.string()?;
        // Current token user only. Permissive descriptor is exclusively for
        // a negative fixture (untrusted DACL is never used for staging).
        let extra = if permissive { "(A;;FR;;;WD)" } else { "" };
        let sddl = wide(&format!("O:{sid}D:P(A;;FA;;;{sid}){extra}"));
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        checked(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        })?;
        if sd.is_null() {
            return Err(refused());
        }
        Ok(Allocated(sd))
    }
}

fn verify_private_acl(file: &File, sid: &FixtureSid) -> io::Result<()> {
    let mut owner: PSID = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: handle opened with READ_CONTROL; API allocates descriptor and
    // returns owner and DACL pointers inside it.
    let result = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    let descriptor = Allocated(descriptor);
    if result != 0 || descriptor.0.is_null() || owner.is_null() || dacl.is_null() {
        return Err(refused());
    }
    if unsafe { EqualSid(owner, sid.ptr()) } == 0 {
        return Err(refused());
    }
    let mut control = 0;
    let mut revision = 0;
    checked(unsafe { GetSecurityDescriptorControl(descriptor.0, &mut control, &mut revision) })?;
    if control & SE_DACL_PROTECTED == 0 {
        return Err(refused());
    }
    let mut size: ACL_SIZE_INFORMATION = unsafe { zeroed() };
    checked(unsafe {
        GetAclInformation(
            dacl,
            (&mut size as *mut ACL_SIZE_INFORMATION).cast(),
            size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    })?;
    if size.AceCount != 1 {
        return Err(refused());
    }
    let mut ace = null_mut();
    checked(unsafe { GetAce(dacl, 0, &mut ace) })?;
    if ace.is_null() {
        return Err(refused());
    }
    // SAFETY: GetAce returned an ACL entry. Check header before accessing
    // the ACCESS_ALLOWED_ACE fields and SID. Type 0 is ACCESS_ALLOWED_ACE_TYPE.
    let header = unsafe { &*ace.cast::<windows_sys::Win32::Security::ACE_HEADER>() };
    if header.AceType != 0
        || header.AceFlags != 0
        || usize::from(header.AceSize) < size_of::<ACCESS_ALLOWED_ACE>()
    {
        return Err(refused());
    }
    let ace = unsafe { &*ace.cast::<ACCESS_ALLOWED_ACE>() };
    if ace.Mask != FILE_ALL_ACCESS
        || unsafe { EqualSid((&ace.SidStart as *const u32).cast_mut().cast(), sid.ptr()) } == 0
    {
        return Err(refused());
    }
    Ok(())
}

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
struct Identity(u64, [u8; 16]);

fn info<T: Default>(file: &File, class: i32) -> io::Result<T> {
    // All call sites supply the documented fixed output struct. Zero is
    // valid for these SDK integer/POD structures.
    let mut value: T = T::default();
    checked(unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            class,
            (&mut value as *mut T).cast(),
            size_of::<T>() as u32,
        )
    })?;
    Ok(value)
}

fn inspect(
    file: &File,
    sid: &FixtureSid,
    directory: bool,
    bytes: Option<u64>,
) -> io::Result<Identity> {
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK {
        return Err(refused());
    }
    let tag: FILE_ATTRIBUTE_TAG_INFO = info(file, FileAttributeTagInfo)?;
    let standard: FILE_STANDARD_INFO = info(file, FileStandardInfo)?;
    if tag.FileAttributes & FORBIDDEN != 0
        || tag.ReparseTag != 0
        || standard.Directory != directory
        || standard.DeletePending
        || (!directory && (standard.NumberOfLinks != 1 || standard.EndOfFile < 0))
        || bytes.is_some_and(|n| standard.EndOfFile as u64 != n)
    {
        return Err(refused());
    }
    verify_private_acl(file, sid)?;
    let id: FILE_ID_INFO = info(file, FileIdInfo)?;
    if id.FileId.Identifier == [0; 16] {
        return Err(refused());
    }
    Ok(Identity(id.VolumeSerialNumber, id.FileId.Identifier))
}

fn local_ntfs(file: &File) -> io::Result<()> {
    let mut flags = 0;
    let mut name = [0u16; 32];
    checked(unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            name.as_mut_ptr(),
            name.len() as u32,
        )
    })?;
    if flags & FILE_PERSISTENT_ACLS == 0 || &name[..5] != &[78, 84, 70, 83, 0] {
        return Err(refused());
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
            return Err(refused());
        }
        status = unsafe { iosb.Anonymous.Status };
    }
    // Never treat NTFS label alone as proof of a local volume.
    if status != STATUS_SUCCESS
        || device.device_type != FILE_DEVICE_DISK
        || device.characteristics
            & (FILE_REMOTE_DEVICE | FILE_VIRTUAL_VOLUME | FILE_READ_ONLY_DEVICE)
            != 0
    {
        return Err(refused());
    }
    Ok(())
}

fn opaque_name(id: &str) -> io::Result<String> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(refused());
    }
    Ok(format!("blob-{id}.part"))
}

struct PrivateRoot {
    root: File,
    identity: Identity,
    sid: FixtureSid,
}
impl PrivateRoot {
    fn from_handle(root: File, sid: FixtureSid) -> io::Result<Self> {
        local_ntfs(&root)?;
        let identity = inspect(&root, &sid, true, None)?;
        Ok(Self {
            root,
            identity,
            sid,
        })
    }
    fn revalidate(&self) -> io::Result<()> {
        local_ntfs(&self.root)?;
        if inspect(&self.root, &self.sid, true, None)? != self.identity {
            return Err(refused());
        }
        Ok(())
    }
    fn open_relative(&self, name: &str, create: bool) -> io::Result<File> {
        // input is already generated from the exact canonical ID, but check
        // again at this low-level boundary. No path, slash, colon, aliases.
        if name.len() != 42
            || !name.starts_with("blob-")
            || !name.ends_with(".part")
            || opaque_name(&name[5..37])? != name
        {
            return Err(refused());
        }
        let mut units: Vec<u16> = name.encode_utf16().collect();
        let size = (units.len() * 2) as u16;
        let unicode = Box::new(UNICODE_STRING {
            Length: size,
            MaximumLength: size,
            Buffer: units.as_mut_ptr(),
        });
        let descriptor = if create {
            Some(self.sid.descriptor(false)?)
        } else {
            None
        };
        let attributes = Box::new(OBJECT_ATTRIBUTES {
            Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
            RootDirectory: self.root.as_raw_handle(),
            ObjectName: &*unicode,
            Attributes: OBJ_CASE_INSENSITIVE,
            SecurityDescriptor: descriptor
                .as_ref()
                .map_or(null(), |d| d.0.cast_const().cast()),
            SecurityQualityOfService: null(),
        });
        let mut iosb = Box::new(IO_STATUS_BLOCK::default());
        let mut handle = Box::new(INVALID_HANDLE_VALUE);
        let access = if create {
            GENERIC_READ | GENERIC_WRITE | DELETE | READ_CONTROL | SYNCHRONIZE
        } else {
            FILE_READ_ATTRIBUTES | READ_CONTROL | SYNCHRONIZE
        };
        let share = if create {
            FILE_SHARE_READ
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        };
        let options = FILE_NON_DIRECTORY_FILE
            | FILE_OPEN_REPARSE_POINT
            | FILE_SYNCHRONOUS_IO_NONALERT
            | if create { FILE_WRITE_THROUGH } else { 0 };
        // SAFETY: owned buffers and descriptor survive synchronous NtCreateFile.
        let mut status = unsafe {
            NtCreateFile(
                &mut *handle,
                access,
                &*attributes,
                &mut *iosb,
                null(),
                FILE_ATTRIBUTE_NORMAL,
                share,
                if create { FILE_CREATE } else { FILE_OPEN },
                options,
                null(),
                0,
            )
        };
        if status == STATUS_PENDING {
            // Unexpected on synchronous create. Never free request storage
            // while pending; leak only on impossible completion failure in test.
            if (*handle).is_null()
                || *handle == INVALID_HANDLE_VALUE
                || unsafe { WaitForSingleObject(*handle, INFINITE) } != WAIT_OBJECT_0
            {
                std::mem::forget(handle);
                std::mem::forget(iosb);
                std::mem::forget(attributes);
                std::mem::forget(unicode);
                std::mem::forget(units);
                std::mem::forget(descriptor);
                return Err(refused());
            }
            status = unsafe { iosb.Anonymous.Status };
        }
        if status != STATUS_SUCCESS {
            if !(*handle).is_null() && *handle != INVALID_HANDLE_VALUE {
                unsafe { CloseHandle(*handle) };
            }
            return Err(io::Error::from_raw_os_error(
                unsafe { RtlNtStatusToDosError(status) } as i32,
            ));
        }
        if (*handle).is_null() || *handle == INVALID_HANDLE_VALUE {
            return Err(refused());
        }
        // SAFETY: successful exclusive native open transferred one owned handle.
        Ok(unsafe { File::from_raw_handle(*handle) })
    }

    fn stage(&self, id: &str, expected: u64) -> io::Result<Pending> {
        self.revalidate()?;
        if expected > MAX_BYTES {
            return Err(refused());
        }
        let name = opaque_name(id)?;
        let file = self.open_relative(&name, true)?;
        let identity = inspect(&file, &self.sid, false, Some(0))?;
        let part = Pending {
            file,
            name,
            identity,
            expected,
            written: 0,
        };
        self.check_part(&part)?;
        Ok(part)
    }
    fn check_part(&self, part: &Pending) -> io::Result<()> {
        self.revalidate()?;
        let named = self.open_relative(&part.name, false)?;
        let actual = inspect(&part.file, &self.sid, false, Some(part.written))?;
        let observed = inspect(&named, &self.sid, false, Some(part.written))?;
        if actual != part.identity || observed != actual || actual.0 != self.identity.0 {
            return Err(refused());
        }
        Ok(())
    }
    // Synthetic byte slice only, no production stream/transport. This
    // proves low-level write, flush, and identity checks, not upload logic.
    fn append_fixture(&self, part: &mut Pending, bytes: &[u8]) -> io::Result<()> {
        self.check_part(part)?;
        let next = part
            .written
            .checked_add(bytes.len() as u64)
            .ok_or_else(refused)?;
        if next > part.expected {
            return Err(refused());
        }
        part.file.write_all(bytes)?;
        checked(unsafe { FlushFileBuffers(part.file.as_raw_handle()) })?;
        part.written = next;
        self.check_part(part)
    }
}
struct Pending {
    file: File,
    name: String,
    identity: Identity,
    expected: u64,
    written: u64,
}

struct Fixture(PathBuf);
impl Fixture {
    fn new(sid: &FixtureSid, permissive: bool) -> io::Result<Self> {
        let mut nonce = [0u8; 16];
        OsRng.try_fill_bytes(&mut nonce).map_err(|_| refused())?;
        let name: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("dfu-hc-stage-{name}"));
        let sd = sid.descriptor(permissive)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: 0,
        };
        checked(unsafe { CreateDirectoryW(wide_path(&path).as_ptr(), &attributes) })?;
        Ok(Self(path))
    }
    fn open(&self) -> io::Result<File> {
        let h = unsafe {
            CreateFileW(
                wide_path(&self.0).as_ptr(),
                FILE_LIST_DIRECTORY
                    | FILE_READ_ATTRIBUTES
                    | FILE_TRAVERSE
                    | READ_CONTROL
                    | SYNCHRONIZE,
                FILE_SHARE_READ,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
                null_mut(),
            )
        };
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_handle(h) })
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        //Only a new, test-owned directory; no recursive walk and no paths from
        // users. Known fixture files are removed by their specific test.
        let _ = fs::remove_dir(&self.0);
    }
}

const A: &str = "0123456789abcdef0123456789abcdef";
const B: &str = "abcdef0123456789abcdef0123456789";

#[test]
fn private_root_stage_and_locked_roundtrip() {
    let sid = FixtureSid::current().unwrap();
    let fixture = Fixture::new(&sid, false).unwrap();
    let root = PrivateRoot::from_handle(fixture.open().unwrap(), sid).unwrap();
    let mut part = root.stage(A, 5).unwrap();
    let path = fixture.0.join(opaque_name(A).unwrap());
    assert!(root.stage(A, 5).is_err()); // FILE_CREATE collision refuses
    assert!(root.append_fixture(&mut part, b"too long").is_err());
    root.append_fixture(&mut part, b"abc").unwrap();
    // An ordinary competing write/rename must not acquire access.
    assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
    assert!(fs::rename(&path, fixture.0.join("competing.part")).is_err());
    root.append_fixture(&mut part, b"de").unwrap();
    part.file.seek(SeekFrom::Start(0)).unwrap();
    let mut bytes = Vec::new();
    part.file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"abcde");
    root.check_part(&part).unwrap();
    drop(part);
    assert_eq!(fs::read(&path).unwrap(), b"abcde");
    fs::remove_file(path).unwrap();
    drop(root);
}

#[test]
fn invalid_ids_size_unsafe_acl_and_hardlink_refused() {
    let sid = FixtureSid::current().unwrap();
    let invalid = Fixture::new(&sid, true).unwrap();
    assert!(PrivateRoot::from_handle(invalid.open().unwrap(), sid).is_err());
    assert_eq!(fs::read_dir(&invalid.0).unwrap().count(), 0);

    let sid = FixtureSid::current().unwrap();
    let fixture = Fixture::new(&sid, false).unwrap();
    let root = PrivateRoot::from_handle(fixture.open().unwrap(), sid).unwrap();
    for invalid_id in [
        "../outside",
        "C:stream",
        "A23456789abcdef0123456789abcdef",
        "a/b",
        "",
    ] {
        assert!(root.stage(invalid_id, 0).is_err());
    }
    assert!(root.stage(B, MAX_BYTES + 1).is_err());
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 0);
    let part = root.stage(B, 0).unwrap();
    let path = fixture.0.join(opaque_name(B).unwrap());
    let identity = part.identity;
    let root_identity = root.identity;
    drop(part);
    // Seed a pre-existing hardlink in the isolated fixture, outside any plan.
    // The locked root intentionally refuses the competing metadata write.
    drop(root);
    let alias = fixture.0.join("hardlink-fixture");
    fs::hard_link(&path, &alias).unwrap();
    let root = PrivateRoot::from_handle(fixture.open().unwrap(), FixtureSid::current().unwrap())
        .unwrap();
    assert_eq!(root.identity, root_identity);
    let named = root.open_relative(&opaque_name(B).unwrap(), false).unwrap();
    assert!(inspect(&named, &root.sid, false, Some(0)).is_err());
    drop(named);
    fs::remove_file(alias).unwrap();
    let named = root.open_relative(&opaque_name(B).unwrap(), false).unwrap();
    assert_eq!(
        inspect(&named, &root.sid, false, Some(0)).unwrap(),
        identity
    );
    drop(named);
    fs::remove_file(path).unwrap();
    drop(root);
}

#[test]
fn existing_reparse_name_never_opens_or_overwrites_sentinel() {
    let sid = FixtureSid::current().unwrap();
    let outside = Fixture::new(&sid, false).unwrap();
    let sentinel = outside.0.join("sentinel.txt");
    fs::write(&sentinel, b"outside fixture unchanged").unwrap();
    let fixture = Fixture::new(&sid, false).unwrap();
    let root = PrivateRoot::from_handle(fixture.open().unwrap(), sid).unwrap();
    let link = fixture.0.join(opaque_name(A).unwrap());
    // If runner cannot create this synthetic reparse point, this required
    // negative scenario is not proved. Do not silently skip it.
    std::os::windows::fs::symlink_file(&sentinel, &link).unwrap();
    assert!(root.stage(A, 0).is_err());
    if let Ok(handle) = root.open_relative(&opaque_name(A).unwrap(), false) {
        assert!(inspect(&handle, &root.sid, false, None).is_err());
    }
    assert_eq!(fs::read(&sentinel).unwrap(), b"outside fixture unchanged");
    fs::remove_file(link).unwrap();
    fs::remove_file(sentinel).unwrap();
    drop(root);
}
