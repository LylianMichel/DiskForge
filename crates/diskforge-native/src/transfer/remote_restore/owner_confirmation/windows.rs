//! No callable desktop command. A private native picker and confirmation
//! candidate; no file creation, transfer, network, or publication here.
//! The real Tauri owner still has to connect its document/lifecycle
//! generation and route invalidation into this gate before any activation.
use super::{Gate, OwnerStamp, Phase, PlanBinding, Refusal, RootIdentity};
use crate::transfer::{journal, windows as ntfs, SPACE_MARGIN};
use cap_std::fs::Dir;
use diskforge_domain::homecloud::contract::DisplayName;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        Threading::{GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::{
        Shell::{
            Common::ITEMIDLIST, SHBrowseForFolderW, SHGetPathFromIDListEx, BIF_NEWDIALOGSTYLE,
            BIF_NONEWFOLDERBUTTON, BIF_RETURNONLYFSDIRS, BROWSEINFOW, GPFIDL_DEFAULT,
        },
        WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, MessageBoxW, IDYES,
            MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
        },
    },
};

const MAX_PATH_PREVIEW: usize = 240;

// Native identity is obtained directly from Win32 on the owning UI thread.
// A modal pumps messages: repeat before AND after each modal. The foreground
// check is intentionally conservative; do not activate or force focus.
fn observed_owner(hwnd: HWND, generation: u64) -> Result<OwnerStamp, Refusal> {
    if hwnd.is_null() || generation == 0 {
        return Err(Refusal::Refused);
    }
    let mut pid = 0;
    // SAFETY: HWND originates from the trusted native window, never IPC.
    // Win32 validates the handle, PID output points to a local u32.
    let tid = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if tid == 0
        || pid != unsafe { GetCurrentProcessId() }
        || tid != unsafe { GetCurrentThreadId() }
        || unsafe { IsWindowVisible(hwnd) } == 0
        || unsafe { GetForegroundWindow() } != hwnd
    {
        return Err(Refusal::Refused);
    }
    Ok(OwnerStamp {
        process: pid,
        thread: tid,
        window_key: hwnd as usize,
        generation,
    })
}

fn same_owner(hwnd: HWND, gate: &Gate) -> Result<OwnerStamp, Refusal> {
    let owner = observed_owner(hwnd, gate.owner.generation)?;
    gate.exact(owner, gate.plan)?;
    Ok(owner)
}

fn begin_owner(hwnd: HWND, generation: u64, plan: PlanBinding) -> Result<Gate, Refusal> {
    // The generation must come from the future native host lifecycle.
    // No exposure to a renderer, path, request DTO or remote peer.
    Gate::new(observed_owner(hwnd, generation)?, plan)
}

struct Sta;
impl Sta {
    fn enter() -> Result<Self, Refusal> {
        // SAFETY: owned native UI thread; balance every successful call
        // (including S_FALSE). A conflicting MTA fails closed.
        let result = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        if result < 0 {
            Err(Refusal::Unavailable)
        } else {
            Ok(Self)
        }
    }
}
impl Drop for Sta {
    fn drop(&mut self) {
        // SAFETY: exactly balances successful CoInitializeEx on this thread.
        unsafe { CoUninitialize() };
    }
}

struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: allocation returned by SHBrowseForFolderW; freed once
        // before leaving the same synchronous native call.
        unsafe { CoTaskMemFree(self.0.cast()) };
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

// The shell selector may return cancellation or non-filesystem items.
// No "create directory" control, entered path or default path; accept
// only its actual existing-folder result. No fallback to a renderer.
fn pick_folder(hwnd: HWND) -> Result<PathBuf, Refusal> {
    let _sta = Sta::enter()?;
    let title = wide("DiskForge SyncForge : choisissez un dossier local vide et distinct");
    let mut display = [0u16; 260];
    let request = BROWSEINFOW {
        hwndOwner: hwnd,
        pidlRoot: null_mut(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_NONEWFOLDERBUTTON,
        lpfn: None,
        lParam: 0,
        iImage: 0,
    };
    // SAFETY: synchronous native modal; initialized structures and
    // owned NUL-terminated title/display buffer span the call.
    let pointer = unsafe { SHBrowseForFolderW(&request) };
    if pointer.is_null() {
        return Err(Refusal::Cancelled);
    }
    let pidl = Pidl(pointer);
    let mut path = vec![0u16; 32768];
    // SAFETY: shell-issued PIDL and initialized bounded writable buffer.
    if unsafe {
        SHGetPathFromIDListEx(pidl.0, path.as_mut_ptr(), path.len() as u32, GPFIDL_DEFAULT)
    } == 0
    {
        return Err(Refusal::Refused);
    }
    let end = path.iter().position(|v| *v == 0).ok_or(Refusal::Refused)?;
    if end == 0 || end > MAX_PATH_PREVIEW {
        return Err(Refusal::Refused);
    }
    Ok(PathBuf::from(OsString::from_wide(&path[..end])))
}

fn strict_path(path: &Path) -> bool {
    if !journal::safe_display_path(path)
        || path
            .to_str()
            .is_none_or(|raw| raw.encode_utf16().count() > MAX_PATH_PREVIEW)
        || crate::path_policy::conservative_subfolder_syntax(path).is_err()
    {
        return false;
    }
    let mut components = path.components();
    // The shell picker yields a DOS drive path. Refuse even a verbatim
    // prefix, device, UNC, ADS, tilde alias or ambiguous parent component.
    if !matches!(
        components.next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    ) || !matches!(components.next(), Some(Component::RootDir))
    {
        return false;
    }
    components.all(|part| {
        matches!(
            part, Component::Normal(name) if name.to_str().is_some_and(journal::safe_name)
        )
    })
}

fn name_matches(plan: PlanBinding, filename: &DisplayName) -> bool {
    let digest: [u8; 32] = Sha256::digest(filename.as_str().as_bytes()).into();
    journal::safe_name(filename.as_str()) && digest == plan.output_name_digest
}

// Observation is NOT consent. This helper is used only after the actual
// selector (or in isolated NTFS test fixtures); it never manufactures a
// confirmed capability. No writes or ambient re-open for publication.
struct ObservedRoot {
    dir: Dir,
    path: PathBuf,
    identity: RootIdentity,
}
impl ObservedRoot {
    fn inspect(path: PathBuf) -> Result<Self, Refusal> {
        if !strict_path(&path) {
            return Err(Refusal::Refused);
        }
        let dir = ntfs::open_destination(&path).map_err(|_| Refusal::Refused)?;
        let (volume, index) = ntfs::file_id(dir.as_raw_handle()).map_err(|_| Refusal::Refused)?;
        let result = Self {
            dir,
            path,
            identity: RootIdentity(volume, index),
        };
        result.empty()?;
        Ok(result)
    }

    fn empty(&self) -> Result<(), Refusal> {
        let mut entries = self.dir.entries().map_err(|_| Refusal::Refused)?;
        if entries.next().is_some() {
            return Err(Refusal::Refused);
        }
        Ok(())
    }

    fn recheck(&self, plan: PlanBinding, filename: &DisplayName) -> Result<(), Refusal> {
        if !name_matches(plan, filename) || !strict_path(&self.path) {
            return Err(Refusal::Refused);
        }
        // available reopens the exact chosen path with the existing
        // local-NTFS/no-follow policy and compares the held file identity.
        let free = ntfs::available(&self.dir, &self.path).map_err(|_| Refusal::WrongRoot)?;
        let (volume, index) =
            ntfs::file_id(self.dir.as_raw_handle()).map_err(|_| Refusal::Refused)?;
        if self.identity != RootIdentity(volume, index) {
            return Err(Refusal::WrongRoot);
        }
        if plan
            .total
            .checked_add(SPACE_MARGIN)
            .is_none_or(|required| required > free)
        {
            return Err(Refusal::Capacity);
        }
        self.empty()?;
        journal::require_absent(&self.dir, filename.as_str()).map_err(|_| Refusal::Refused)
    }
}

// Drop invalidates this exact attempt if either native modal fails or its
// owner/generation changes. Reserving Choosing BEFORE the first modal
// prevents reentrant duplicate picker invocation while it pumps messages.
struct DialogAttempt<'a> {
    gate: &'a Gate,
    returned: bool,
}
impl Drop for DialogAttempt<'_> {
    fn drop(&mut self) {
        if !self.returned {
            let _ = self.gate.revoke();
        }
    }
}

// Nonclone, no public constructor, path/boolean deserialization or raw
// publisher. Keeps the exact root handle and local committed preview.
// Dropping an unused capability revokes only its own attempt. No path or
// permission can cross IPC. No staging until a later *live* TLS lease
// and ancestor/part/journal boundary are integrated and reviewed.
struct NativeConfirmedRoot<'a> {
    gate: &'a Gate,
    root: ObservedRoot,
    filename: DisplayName,
}
impl Drop for NativeConfirmedRoot<'_> {
    fn drop(&mut self) {
        let _ = self.gate.revoke();
    }
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn select_and_confirm<'a>(
    gate: &'a Gate,
    hwnd: HWND,
    filename: DisplayName,
) -> Result<NativeConfirmedRoot<'a>, Refusal> {
    let owner = same_owner(hwnd, gate)?;
    let plan = gate.plan;
    if !name_matches(plan, &filename) {
        return Err(Refusal::Refused);
    }
    gate.reserve_picker(owner, plan)?;
    let mut attempt = DialogAttempt {
        gate,
        returned: false,
    };
    gate.require_phase(same_owner(hwnd, gate)?, plan, Phase::Choosing)?;
    let path = pick_folder(hwnd)?;
    let owner = same_owner(hwnd, gate)?;
    gate.require_phase(owner, plan, Phase::Choosing)?;
    let root = ObservedRoot::inspect(path)?;
    root.recheck(plan, &filename)?;
    gate.select(owner, plan, root.identity)?;

    let destination = root.path.join(filename.as_str());
    let displayed = destination.to_str().ok_or(Refusal::Refused)?;
    if displayed.encode_utf16().count() > MAX_PATH_PREVIEW
        || !journal::safe_display_path(&destination)
    {
        return Err(Refusal::Refused);
    }
    let message = wide(&format!(
        "Réception SyncForge : {} octets, quota {} octets. Aucun remplacement.\n\nDossier et fichier :\n{}\n\nSource : {} (version {})\nSHA-256 du contenu : {}\nEmpreinte appareil distant : {}\nEmpreinte portée : {}\nEmpreinte plan : {}\n\nConfirmer cette sélection locale distincte ?",
        plan.total, plan.quota, displayed, hex(&plan.source), plan.version,
        hex(&plan.whole_sha256), hex(&plan.peer_pin), hex(&plan.scope_digest), hex(&plan.plan_digest)
    ));
    let title = wide("DiskForge — Confirmation locale SyncForge");
    // Never force foreground. Before and after the synchronous modal,
    // revalidate thread, PID, HWND and generation/plan fence.
    gate.require_phase(same_owner(hwnd, gate)?, plan, Phase::Selected)?;
    // SAFETY: owned NUL-terminated text and caption, valid checked owner.
    // Default NO; no fallback or affirmative result from a callback.
    if unsafe {
        MessageBoxW(
            hwnd,
            message.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    } != IDYES
    {
        return Err(Refusal::Cancelled);
    }
    gate.require_phase(same_owner(hwnd, gate)?, plan, Phase::Selected)?;
    root.recheck(plan, &filename)?;
    gate.confirm(same_owner(hwnd, gate)?, plan, root.identity)?;
    attempt.returned = true;
    Ok(NativeConfirmedRoot {
        gate,
        root,
        filename,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            // Test setup only: the OS may expose its temporary directory
            // under a DOS short alias. Obtain the actual full local path.
            let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
            let text = temp.to_str().unwrap();
            let full = PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text));
            assert!(strict_path(&full));
            let path = full.join(format!(
                "df-native-owner-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_plan() -> PlanBinding {
        PlanBinding {
            pairing_nonce: [1; 32],
            local_pin: [2; 32],
            peer_pin: [3; 32],
            scope_digest: [4; 32],
            source: [5; 32],
            version: 1,
            plan_digest: [6; 32],
            whole_sha256: [7; 32],
            output_name_digest: Sha256::digest(b"synthetic.txt").into(),
            total: 3,
            quota: 4,
            revocation_epoch: 1,
        }
    }

    #[test]
    fn null_window_cannot_reserve_picker_or_confirm() {
        assert!(matches!(
            begin_owner(null_mut(), 1, fixture_plan()),
            Err(Refusal::Refused)
        ));
    }

    #[test]
    fn ntfs_root_observation_and_name_are_distinct_from_consent() {
        let fixture = Fixture::new();
        let directory = fixture.0.join("empty");
        fs::create_dir(&directory).unwrap();
        let root = ObservedRoot::inspect(directory.clone()).unwrap();
        let plan = fixture_plan();
        let filename = DisplayName::new("synthetic.txt").unwrap();
        root.recheck(plan, &filename).unwrap();
        assert_eq!(
            root.recheck(plan, &DisplayName::new("wrong.txt").unwrap()),
            Err(Refusal::Refused)
        );
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        fs::write(directory.join("collision.txt"), b"keep").unwrap();
        assert_eq!(root.recheck(plan, &filename), Err(Refusal::Refused));
        assert_eq!(fs::read(directory.join("collision.txt")).unwrap(), b"keep");
        assert!(ObservedRoot::inspect(directory.clone()).is_err());
    }

    #[test]
    fn raw_aliases_and_protected_paths_never_enter_observation() {
        for raw in [
            r"C:\",
            r"C:\Temp\..\Windows",
            r"C:\Temp\FOLDER~1",
            r"C:\Temp\nested\name:stream",
            r"C:\Temp\abc.",
            r"\\server\share\folder",
            r"\\?\C:\Temp",
        ] {
            assert!(!strict_path(Path::new(raw)), "{raw:?}");
        }
        let fixture = Fixture::new();
        assert!(ObservedRoot::inspect(fixture.0.join("missing")).is_err());
    }

    #[test]
    fn held_root_cannot_be_substituted_after_observation() {
        let fixture = Fixture::new();
        let original = fixture.0.join("root");
        let retained = fixture.0.join("retained");
        fs::create_dir(&original).unwrap();
        let root = ObservedRoot::inspect(original.clone()).unwrap();
        let name = DisplayName::new("synthetic.txt").unwrap();
        match fs::rename(&original, &retained) {
            Ok(()) => {
                fs::create_dir(&original).unwrap();
                assert_eq!(root.recheck(fixture_plan(), &name), Err(Refusal::WrongRoot));
                assert_eq!(fs::read_dir(&retained).unwrap().count(), 0);
                assert_eq!(fs::read_dir(&original).unwrap().count(), 0);
            }
            Err(error) => {
                // Refusal must be an actual sharing violation; not an
                // unrelated failure misreported as an identity guarantee.
                assert_eq!(error.raw_os_error(), Some(32));
                root.recheck(fixture_plan(), &name).unwrap();
                assert_eq!(fs::read_dir(&original).unwrap().count(), 0);
                assert!(!retained.exists());
            }
        }
    }
    #[test]
    fn actual_ntfs_junction_is_not_a_selected_root_or_ancestor() {
        use std::{os::windows::fs::MetadataExt, process::Command};
        let fixture = Fixture::new();
        let outside = fixture.0.join("outside");
        let nested = outside.join("nested");
        let selected = fixture.0.join("selected");
        fs::create_dir(&outside).unwrap();
        fs::create_dir(&nested).unwrap();
        fs::create_dir(&selected).unwrap();
        let link = selected.join("alias");
        let sentinel = nested.join("keep.txt");
        fs::write(&sentinel, b"synthetic outside witness").unwrap();
        // Same opt-free junction primitive as existing native Windows
        // tests, with only private generated fixture paths in env vars.
        let result = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:DF_LINK -Target $env:DF_TARGET | Out-Null"])
            .env("DF_LINK", &link)
            .env("DF_TARGET", &outside)
            .output()
            .unwrap();
        assert!(result.status.success());
        struct Junction(PathBuf);
        impl Drop for Junction {
            fn drop(&mut self) {
                let _ = fs::remove_dir(&self.0);
            }
        }
        let guard = Junction(link.clone());
        assert_eq!(
            fs::symlink_metadata(&link).unwrap().file_attributes() & 0x410,
            0x410
        );
        assert!(ObservedRoot::inspect(link.clone()).is_err());
        assert!(ObservedRoot::inspect(link.join("nested")).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"synthetic outside witness");
        drop(guard);
        assert!(!link.exists());
    }
}
