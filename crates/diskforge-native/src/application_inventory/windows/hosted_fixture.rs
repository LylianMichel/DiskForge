//! Test-only writes to private, volatile HKCU fixture, never Uninstall.
//! Ignored by ordinary test runs and refused outside hosted Windows CI.
use super::*;
use std::mem::{size_of, zeroed};
use windows_sys::{
    core::GUID,
    Wdk::System::Registry::{KeyNameInformation, NtDeleteKey, NtQueryKey},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{
            EqualSid, GetSecurityDescriptorOwner, GetTokenInformation, IsValidSecurityDescriptor,
            IsValidSid, TokenOwner, OWNER_SECURITY_INFORMATION, TOKEN_OWNER, TOKEN_QUERY,
        },
        Storage::FileSystem::DELETE,
        System::{
            Com::CoCreateGuid,
            Registry::{
                RegCreateKeyExW, RegGetKeySecurity, RegSetValueExW, KEY_CREATE_LINK,
                KEY_CREATE_SUB_KEY, KEY_READ, KEY_WRITE, REG_CREATED_NEW_KEY, REG_LINK,
                REG_OPTION_CREATE_LINK, REG_OPTION_VOLATILE,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    },
};

struct Token(HANDLE);
impl Drop for Token {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn hosted_windows_only() {
    assert!(
        std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
            && std::env::var("RUNNER_OS").as_deref() == Ok("Windows")
            && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted")
            && std::env::var("DFU_APPLICATION_FIXTURE").as_deref() == Ok("hosted-registry-v1"),
        "fixture refused outside the dedicated GitHub-hosted Windows runner"
    );
}

fn private_name() -> String {
    let mut guid: GUID = unsafe { zeroed() };
    assert!(
        unsafe { CoCreateGuid(&mut guid) } >= 0,
        "GUID fixture unavailable"
    );
    format!(
        "DiskForge-QA-{:08x}{:04x}{:04x}{}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

fn physical_name(key: &Key) -> Option<String> {
    // KEY_NAME_INFORMATION: ULONG byte length + UTF-16 data. Bounded,
    // initialized and aligned local memory; no other registry values read.
    let mut buffer = [0u32; 1024];
    let mut returned = 0;
    let status = unsafe {
        NtQueryKey(
            key.0,
            KeyNameInformation,
            buffer.as_mut_ptr().cast(),
            size_of::<[u32; 1024]>() as u32,
            &mut returned,
        )
    };
    if status < 0 || returned < 4 || returned as usize > size_of::<[u32; 1024]>() {
        return None;
    }
    let bytes = buffer[0] as usize;
    if bytes == 0 || bytes % 2 != 0 || bytes > (returned as usize - 4) {
        return None;
    }
    // SAFETY: initialized output, name begins after the first DWORD, and
    // validated byte count is within the returned buffer.
    let name =
        unsafe { std::slice::from_raw_parts(buffer.as_ptr().add(1).cast::<u16>(), bytes / 2) };
    if name.contains(&0) {
        return None;
    }
    String::from_utf16(name).ok()
}

fn owned_by_token(key: &Key) -> bool {
    let mut handle = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) } == 0
        || handle.is_null()
    {
        return false;
    }
    let token = Token(handle);
    // Pointer-aligned fixed buffers. The OS supplies SID pointers inside
    // these validated descriptors. Never log or expose the SID.
    let mut info = [0usize; 128];
    let mut info_len = 0;
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenOwner,
            info.as_mut_ptr().cast(),
            size_of::<[usize; 128]>() as u32,
            &mut info_len,
        )
    } == 0
        || info_len < size_of::<TOKEN_OWNER>() as u32
        || info_len as usize > size_of::<[usize; 128]>()
    {
        return false;
    }
    let owner = unsafe { (*info.as_ptr().cast::<TOKEN_OWNER>()).Owner };
    let mut descriptor = [0usize; 512];
    let mut descriptor_len = size_of::<[usize; 512]>() as u32;
    if unsafe {
        RegGetKeySecurity(
            key.0,
            OWNER_SECURITY_INFORMATION,
            descriptor.as_mut_ptr().cast(),
            &mut descriptor_len,
        )
    } != ERROR_SUCCESS
        || descriptor_len as usize > size_of::<[usize; 512]>()
    {
        return false;
    }
    let ptr = descriptor.as_mut_ptr().cast();
    if unsafe { IsValidSecurityDescriptor(ptr) } == 0 {
        return false;
    }
    let mut actual = null_mut();
    // Win32 writes this mandatory BOOL when the descriptor has an owner.
    // Passing NULL here can raise STATUS_ACCESS_VIOLATION.
    let mut owner_defaulted = 0;
    if unsafe { GetSecurityDescriptorOwner(ptr, &mut actual, &mut owner_defaulted) } == 0 {
        return false;
    }
    fn inside(ptr: *mut core::ffi::c_void, start: usize, len: usize) -> bool {
        let address = ptr as usize;
        let Some(limit) = start.checked_add(len) else {
            return false;
        };
        if ptr.is_null()
            || address < start
            || !address.checked_add(8).is_some_and(|end| end <= limit)
        {
            return false;
        }
        // SID has an 8-byte header and a bounded sub-authority count.
        // Validate the entire SID lies within the initialized OS output
        // before passing it to IsValidSid / EqualSid.
        let count = unsafe { *ptr.cast::<u8>().add(1) } as usize;
        count <= 15
            && address
                .checked_add(8 + 4 * count)
                .is_some_and(|end| end <= limit)
    }
    inside(owner, info.as_ptr() as usize, info_len as usize)
        && inside(
            actual,
            descriptor.as_ptr() as usize,
            descriptor_len as usize,
        )
        && unsafe { IsValidSid(owner) } != 0
        && unsafe { IsValidSid(actual) } != 0
        && unsafe { EqualSid(owner, actual) } != 0
}

/// Delete only the exact newly created key handles, never a path/tree
/// supplied by data. NtDeleteKey acts on the source handle for a link.
struct CreatedKey(Key);
impl CreatedKey {
    fn new(parent: &Key, name: &str, options: u32, create_link_parent: bool) -> Result<Self, ()> {
        if !safe_subkey(name) {
            return Err(());
        }
        let mut handle = null_mut();
        let mut disposition = 0;
        let name_w = wide(name);
        let rc = unsafe {
            RegCreateKeyExW(
                parent.0,
                name_w.as_ptr(),
                0,
                null(),
                options,
                KEY_READ
                    | KEY_WRITE
                    | DELETE
                    | KEY_WOW64_64KEY
                    | if create_link_parent {
                        KEY_CREATE_LINK
                    } else {
                        0
                    },
                null(),
                &mut handle,
                &mut disposition,
            )
        };
        if rc != ERROR_SUCCESS || handle.is_null() {
            return Err(());
        }
        let key = Key(handle);
        // Never delete/open an existing fixture-like key.
        if disposition != REG_CREATED_NEW_KEY {
            return Err(());
        }
        Ok(Self(key))
    }
    fn delete(self) -> bool {
        (unsafe { NtDeleteKey(self.0 .0) }) >= 0
    }
}
struct Fixture {
    root: Option<CreatedKey>,
    children: Vec<CreatedKey>,
    parent_path: String,
    root_name: String,
}
impl Fixture {
    fn root(&self) -> &Key {
        &self.root.as_ref().expect("fixture root").0
    }
    fn create_child(&mut self, name: &str, options: u32) -> &Key {
        let expected = format!("{}\\{}\\{}", self.parent_path, self.root_name, name);
        let child =
            CreatedKey::new(self.root(), name, options, false).expect("private fixture child");
        self.children.push(child); // guard before checking owner/path
        let child = &self.children.last().unwrap().0;
        assert!(
            physical_name(child).is_some_and(|p| p.eq_ignore_ascii_case(&expected)),
            "fixture path mismatch"
        );
        assert!(owned_by_token(child), "fixture child owner mismatch");
        child
    }
    fn cleanup(&mut self) -> bool {
        let mut ok = true;
        while let Some(child) = self.children.pop() {
            ok &= child.delete();
        }
        if let Some(root) = self.root.take() {
            // Never recurse into an unexpected or undeleted child.
            if ok {
                ok &= root.delete();
            } else {
                drop(root);
            }
        }
        ok
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

fn fixture_root() -> Fixture {
    // Only the fixed current-user Software parent. OPEN_LINK + marker probe
    // before creating our single volatile, randomly named fixture.
    let mut software = null_mut();
    let path = wide("Software");
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            REG_OPTION_OPEN_LINK,
            READ_ACCESS | KEY_CREATE_SUB_KEY | KEY_WOW64_64KEY,
            &mut software,
        )
    };
    assert!(
        status == ERROR_SUCCESS && !software.is_null(),
        "fixture parent unavailable"
    );
    let software = Key(software);
    let marker = wide("SymbolicLinkValue");
    let mut size = 0;
    assert!(
        unsafe {
            RegQueryValueExW(
                software.0,
                marker.as_ptr(),
                null(),
                null_mut(),
                null_mut(),
                &mut size,
            )
        } == ERROR_FILE_NOT_FOUND,
        "fixture parent link refused"
    );
    let parent_path = physical_name(&software).expect("fixture parent path");
    let lower = parent_path.to_ascii_lowercase();
    assert!(
        lower.starts_with("\\registry\\user\\")
            && lower.ends_with("\\software")
            && lower.split('\\').count() == 5,
        "fixture root outside current-user software"
    );
    let root_name = private_name();
    assert!(root_name.starts_with("DiskForge-QA-") && root_name.len() == 45);
    let root = CreatedKey::new(&software, &root_name, REG_OPTION_VOLATILE, true)
        .expect("private volatile fixture creation failed");
    let fixture = Fixture {
        root: Some(root),
        children: Vec::new(),
        parent_path,
        root_name,
    };
    let expected = format!("{}\\{}", fixture.parent_path, fixture.root_name);
    assert!(
        physical_name(fixture.root()).is_some_and(|p| p.eq_ignore_ascii_case(&expected)),
        "fixture path mismatch"
    );
    assert!(owned_by_token(fixture.root()), "fixture owner mismatch");
    fixture
}

fn write_value(key: &Key, name: &str, kind: u32, data: &[u8]) {
    let name = wide(name);
    assert_eq!(
        unsafe {
            RegSetValueExW(
                key.0,
                name.as_ptr(),
                0,
                kind,
                data.as_ptr(),
                data.len() as u32,
            )
        },
        ERROR_SUCCESS
    );
}
fn write_text(key: &Key, name: &str, text: &str) {
    let data: Vec<_> = wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    write_value(key, name, REG_SZ, &data);
}

#[test]
#[ignore = "explicit GitHub-hosted Windows volatile HKCU fixture only"]
fn actual_readonly_registry_fixture_refuses_link_and_never_uses_commands() {
    hosted_windows_only();
    eprintln!("fixture: hosted runner guard passed");
    let mut fixture = fixture_root();
    eprintln!("fixture: owned volatile root verified");
    {
        let app = fixture.create_child("fixture-app", REG_OPTION_VOLATILE);
        write_text(app, "DisplayName", "Application fictive");
        write_value(app, "EstimatedSize", REG_DWORD, &3u32.to_le_bytes());
        write_text(
            app,
            "UninstallString",
            "fixture-command-never-read-or-executed",
        );
    }
    eprintln!("fixture: synthetic app created");
    let target_path = {
        let target = fixture.create_child("fixture-target", REG_OPTION_VOLATILE);
        physical_name(target).expect("private fixture target path")
    };
    {
        let link =
            fixture.create_child("fixture-link", REG_OPTION_VOLATILE | REG_OPTION_CREATE_LINK);
        // REG_LINK target is exactly the fixture sibling, excluding NUL.
        let data: Vec<_> = target_path
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        write_value(link, "SymbolicLinkValue", REG_LINK, &data);
    }
    eprintln!("fixture: synthetic link created");
    assert!(matches!(
        open_child(fixture.root().0, "fixture-link", KEY_WOW64_64KEY),
        Err(OpenFailure::Refused | OpenFailure::Denied)
    ));
    eprintln!("fixture: link refused");
    let cancel = CancellationToken::default();
    let (batch, omitted) = read_root(
        USER64,
        fixture.root(),
        KEY_WOW64_64KEY,
        &mut Budget::new(&cancel),
    );
    assert_eq!(batch.status, SourceStatus::Partial);
    assert_eq!(omitted, 2); // link refused + target has no DisplayName
    let report = project(normalize_inventory(vec![batch]).unwrap(), omitted);
    assert_eq!(report.apps.len(), 1);
    assert_eq!(report.apps[0].estimated_bytes, Some(3072));
    let json = serde_json::to_string(&report).unwrap();
    assert!(
        !json.contains("fixture-app")
            && !json.contains("fixture-command")
            && !json.contains("DiskForge-QA-")
    );
    // Same observed registry value remains unchanged.
    let app = open_child(fixture.root().0, "fixture-app", KEY_WOW64_64KEY).unwrap();
    assert_eq!(
        decode_dword(value(&app, Field::EstimatedSize).unwrap().unwrap()),
        Ok(3)
    );
    drop(app);
    assert!(fixture.cleanup(), "fixture cleanup failed");
    eprintln!("fixture: read-only projection and exact-handle cleanup verified");
}
