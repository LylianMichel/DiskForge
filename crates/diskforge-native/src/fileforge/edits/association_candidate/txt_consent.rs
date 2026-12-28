//! Dedicated, dormant consent for a bounded TXT read. No runtime caller.
use super::*;
use crate::fileforge_live::{NativeFileForgeState, NativeTxtChoices, NativeTxtSelection};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    System::Threading::{GetCurrentProcessId, GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetForegroundWindow, GetWindowRect,
        GetWindowThreadProcessId, IsWindowVisible, MessageBoxW, TrackPopupMenuEx, HMENU, IDYES,
        MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD,
    },
};

const TXT_CONSENT_RUNTIME_ALLOWED: bool = false;
const TXT_CONSENT_LIFETIME: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Eq, PartialEq)]
struct OwnerStamp {
    window: usize,
    process: u32,
    thread: u32,
    generation: u64,
}

trait TxtOwner {
    fn current(&self) -> Option<OwnerStamp>;
    fn confirm_read(&self, owner: OwnerStamp, name: &str, size: u64) -> bool;
}

fn native_owner_stamp(hwnd: HWND, generation: u64) -> Option<OwnerStamp> {
    if hwnd.is_null() || generation == 0 {
        return None;
    }
    let mut process = 0;
    // SAFETY: the native host supplies the HWND; the PID output is local.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    if thread == 0
        || process != unsafe { GetCurrentProcessId() }
        || thread != unsafe { GetCurrentThreadId() }
        || unsafe { IsWindowVisible(hwnd) } == 0
        || unsafe { GetForegroundWindow() } != hwnd
    {
        return None;
    }
    Some(OwnerStamp {
        window: hwnd as usize,
        process,
        thread,
        generation,
    })
}

// Read-only native HWND verification for the future native selector. Not a
// consent or authority; the existing checks are repeated for the modal.
pub(crate) fn owner_thread_is_current(handle: usize) -> bool {
    native_owner_stamp(handle as HWND, 1).is_some()
}

// No source or catalogue is involved in this neutral invitation. The
// native gate stays closed until an independently approved interactive QA.
pub(crate) fn invite_txt_choice_on_owner_thread(handle: usize) -> bool {
    if !TXT_CONSENT_RUNTIME_ALLOWED || !owner_thread_is_current(handle) {
        return false;
    }
    let message: Vec<u16> =
        "Commencer une sélection de texte FileForge ? Aucun fichier ne sera lu à cette étape."
            .encode_utf16()
            .chain(Some(0))
            .collect();
    let title: Vec<u16> = "FileForge — Invitation"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: checked owner thread/foreground HWND and synchronous NUL strings.
    let answer = unsafe {
        MessageBoxW(
            handle as HWND,
            message.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    answer == IDYES && owner_thread_is_current(handle)
}

struct PrivateMenu(HMENU);
impl Drop for PrivateMenu {
    fn drop(&mut self) {
        // SAFETY: the handle was created by this call, never attached to a window.
        unsafe {
            DestroyMenu(self.0);
        }
    }
}

// Choice IDs are private return values of this synchronous call, never
// global menu messages or renderer data. The caller must consume the
// same NativeTxtChoices and re-check its independent owner lease afterward.
pub(crate) fn pick_txt_index_on_owner_thread(
    handle: usize,
    choices: &NativeTxtChoices,
) -> Option<usize> {
    if !TXT_CONSENT_RUNTIME_ALLOWED || !owner_thread_is_current(handle) {
        return None;
    }
    let count = choices.labels().count();
    if !(1..=64).contains(&count) {
        return None;
    }
    // SAFETY: private menu; every item uses bounded, already validated labels
    // and a private numeric ID. No global command notification is requested.
    let raw = unsafe { CreatePopupMenu() };
    if raw.is_null() {
        return None;
    }
    let menu = PrivateMenu(raw);
    const FIRST_ID: usize = 101;
    for (index, (label, size)) in choices.labels().enumerate() {
        let id = FIRST_ID.checked_add(index)?;
        let text: Vec<u16> = format!("{label} ({size} octets)")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        if unsafe { AppendMenuW(menu.0, MF_STRING, id, text.as_ptr()) } == 0 {
            return None;
        }
    }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(handle as HWND, &mut rect) } == 0 || !owner_thread_is_current(handle)
    {
        return None;
    }
    // SAFETY: owner and menu were just checked. No parent-command dispatch;
    // a zero return is either cancellation or failure, both refuse.
    let selected = unsafe {
        TrackPopupMenuEx(
            menu.0,
            TPM_RETURNCMD | TPM_NONOTIFY,
            rect.left.checked_add(16)?,
            rect.top.checked_add(48)?,
            handle as HWND,
            std::ptr::null_mut(),
        )
    };
    if !owner_thread_is_current(handle) {
        return None;
    }
    let index = usize::try_from(selected).ok()?.checked_sub(FIRST_ID)?;
    (index < count).then_some(index)
}

// No caller supplies this callback today. A future native host must obtain
// the HWND and a fresh document generation from its trusted lifecycle, on
// the owning UI thread. Both are sampled again after the modal.
struct NativeTxtOwner<F>(F);
impl<F: Fn() -> Option<(HWND, u64)>> TxtOwner for NativeTxtOwner<F> {
    fn current(&self) -> Option<OwnerStamp> {
        let (hwnd, generation) = (self.0)()?;
        native_owner_stamp(hwnd, generation)
    }

    fn confirm_read(&self, owner: OwnerStamp, name: &str, size: u64) -> bool {
        if !TXT_CONSENT_RUNTIME_ALLOWED || self.current() != Some(owner) {
            return false;
        }
        // The basename was already validated by the shared source policy.
        let message: Vec<u16> = format!(
            "Lire « {name} » ({size} octets) pour vérifier le texte ? Aucun programme externe ne sera ouvert."
        ).encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "FileForge — Vérification TXT"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: synchronously borrowed NUL-terminated text and checked owner.
        let choice = unsafe {
            MessageBoxW(
                owner.window as HWND,
                message.as_ptr(),
                title.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        choice == IDYES
    }
}

// Private and neither cloneable nor serializable. Consuming the slot removes
// the capability even when validation subsequently fails.
struct TxtConsent {
    owner: OwnerStamp,
    expires: Instant,
    source: PreparedTxt,
}

fn request_consent(
    state: &NativeFileForgeState,
    selection: &NativeTxtSelection,
    owner: &impl TxtOwner,
) -> Result<TxtConsent, Refusal> {
    let stamp = owner.current().ok_or("owner unavailable")?;
    let expires = Instant::now()
        .checked_add(TXT_CONSENT_LIFETIME)
        .ok_or("consent expired")?;
    let source = state
        .with_txt_selection(selection, |catalog| {
            Ok(prepare_txt(catalog, selection.entry()))
        })
        .map_err(|_| "entry unavailable")??;
    // No catalogue/session mutex is held while the modal pumps messages.
    if owner.current() != Some(stamp) || Instant::now() >= expires {
        return Err("owner changed or consent expired");
    }
    if !owner.confirm_read(stamp, &source.initial.basename, source.initial.length) {
        return Err("cancelled");
    }
    if owner.current() != Some(stamp) || Instant::now() >= expires {
        return Err("owner changed or consent expired");
    }
    Ok(TxtConsent {
        owner: stamp,
        expires,
        source,
    })
}

fn consume_consent(
    state: &NativeFileForgeState,
    selection: &NativeTxtSelection,
    owner: &impl TxtOwner,
    slot: &mut Option<TxtConsent>,
) -> Result<OpenPreflight, Refusal> {
    let consent = slot.take().ok_or("consent consumed")?;
    if &consent.source.selection.entry != selection.entry() {
        return Err("entry changed");
    }
    if owner.current() != Some(consent.owner) || Instant::now() >= consent.expires {
        return Err("owner changed or consent expired");
    }
    state
        .with_txt_selection(selection, |catalog| {
            if owner.current() != Some(consent.owner) || Instant::now() >= consent.expires {
                return Ok(Err("owner changed or consent expired"));
            }
            Ok(read_prepared_txt(catalog, consent.source))
        })
        .map_err(|_| "entry unavailable")?
}

fn service(
    state: &NativeFileForgeState,
    selection: &NativeTxtSelection,
    owner: &impl TxtOwner,
) -> Result<OpenPreflight, Refusal> {
    let mut consent = Some(request_consent(state, selection, owner)?);
    consume_consent(state, selection, owner, &mut consent)
}

fn native_candidate(
    state: &NativeFileForgeState,
    selection: &NativeTxtSelection,
    owner: &NativeTxtOwner<impl Fn() -> Option<(HWND, u64)>>,
) -> Result<OpenPreflight, Refusal> {
    if !TXT_CONSENT_RUNTIME_ALLOWED {
        return Err("TXT consent unavailable");
    }
    service(state, selection, owner)
}

// Rust-only bridge for a trusted desktop host. The gate is checked before
// reading the reference, sampling ownership, or calling the modal.
pub(crate) fn run_from_desktop(
    state: &NativeFileForgeState,
    selection: NativeTxtSelection,
    current_owner: impl Fn() -> Option<(usize, u64)>,
) -> &'static str {
    let owner =
        NativeTxtOwner(|| current_owner().map(|(handle, generation)| (handle as HWND, generation)));
    match native_candidate(state, &selection, &owner) {
        Ok(OpenPreflight::BlockedUntilNativeAssociationProof) => "txt_verified_open_blocked",
        Err("TXT consent unavailable") => "txt_consent_unavailable",
        Err("cancelled") => "txt_consent_declined",
        Err(_) => "txt_source_or_owner_refused",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fileforge_live::PageRequest;
    use std::{
        cell::Cell,
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("df-consent-{}-{nonce}", std::process::id()));
            fs::create_dir(&path).unwrap();
            fs::write(path.join("source.txt"), b"fixture TXT").unwrap();
            fs::write(path.join("other.txt"), b"another TXT").unwrap();
            Self(path)
        }
        fn select(&self, state: &NativeFileForgeState) -> NativeTxtSelection {
            let selection = state
                .begin_selection()
                .unwrap()
                .finish(&self.0, None, &crate::NativeScanState::default())
                .unwrap();
            state
                .list(PageRequest {
                    root_id: selection.root_id,
                    parent: None,
                    offset: 0,
                    limit: 10,
                })
                .unwrap();
            let choices = state.observed_txt_choices().unwrap();
            let index = choices
                .labels()
                .position(|(name, _)| name == "source.txt")
                .unwrap();
            state.select_observed_txt(choices, index).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("source.txt"));
            let _ = fs::remove_file(self.0.join("other.txt"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    struct FakeOwner<F> {
        generation: Cell<u64>,
        dialogue: F,
    }
    impl<F: Fn()> TxtOwner for FakeOwner<F> {
        fn current(&self) -> Option<OwnerStamp> {
            Some(OwnerStamp {
                window: 1,
                process: 2,
                thread: 3,
                generation: self.generation.get(),
            })
        }
        fn confirm_read(&self, _: OwnerStamp, name: &str, size: u64) -> bool {
            assert_eq!(name, "source.txt");
            assert_eq!(size, 11);
            (self.dialogue)();
            true
        }
    }

    #[test]
    fn txt_consent_exact_entry_reads_once_and_stays_blocked() {
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let source = fixture.select(&state);
        let foreign = NativeFileForgeState::default();
        let other = fixture.select(&foreign);
        let owner = FakeOwner {
            generation: Cell::new(1),
            dialogue: || READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0)),
        };
        let mut consent = Some(request_consent(&state, &source, &owner).unwrap());
        assert_eq!(
            consume_consent(&state, &other, &owner, &mut consent),
            Err("entry changed")
        );
        assert_eq!(
            consume_consent(&state, &source, &owner, &mut consent),
            Err("consent consumed")
        );
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0));

        assert_eq!(
            service(&state, &source, &owner),
            Ok(OpenPreflight::BlockedUntilNativeAssociationProof)
        );
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 1));
    }

    #[test]
    fn txt_consent_late_owner_expiry_and_reselection_refuse_before_read() {
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let source = fixture.select(&state);
        let owner = FakeOwner {
            generation: Cell::new(1),
            dialogue: || {},
        };
        let mut expired = request_consent(&state, &source, &owner).unwrap();
        expired.expires = Instant::now();
        assert_eq!(
            consume_consent(&state, &source, &owner, &mut Some(expired)),
            Err("owner changed or consent expired")
        );
        let mut consent = Some(request_consent(&state, &source, &owner).unwrap());
        owner.generation.set(2);
        assert_eq!(
            consume_consent(&state, &source, &owner, &mut consent),
            Err("owner changed or consent expired")
        );

        let reselection = FakeOwner {
            generation: Cell::new(2),
            dialogue: || {
                fixture.select(&state);
            },
        };
        assert_eq!(
            service(&state, &source, &reselection),
            Err("entry unavailable")
        );
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0));
    }

    #[test]
    fn txt_consent_cancelled_reselection_revokes_same_root_before_read() {
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let source = fixture.select(&state);
        let owner = FakeOwner {
            generation: Cell::new(1),
            dialogue: || drop(state.begin_selection().unwrap()),
        };
        assert_eq!(service(&state, &source, &owner), Err("entry unavailable"));
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0));
    }

    #[test]
    fn txt_invitation_and_private_menu_are_dormant() {
        assert!(!TXT_CONSENT_RUNTIME_ALLOWED);
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let _source = fixture.select(&state);
        let choices = state.observed_txt_choices().unwrap();
        assert_eq!(choices.labels().count(), 2);
        assert!(!invite_txt_choice_on_owner_thread(0));
        assert!(pick_txt_index_on_owner_thread(0, &choices).is_none());
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0));
    }

    #[test]
    fn txt_consent_desktop_bridge_is_closed_before_owner_lookup() {
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let selection = fixture.select(&state);
        assert_eq!(
            state.confirm_txt_source_on_owner_thread(selection, || panic!("guard must run first")),
            "txt_consent_unavailable"
        );
    }
    #[test]
    fn txt_consent_dormant_and_declined_paths_never_read() {
        struct Declines;
        impl TxtOwner for Declines {
            fn current(&self) -> Option<OwnerStamp> {
                Some(OwnerStamp {
                    window: 1,
                    process: 2,
                    thread: 3,
                    generation: 4,
                })
            }
            fn confirm_read(&self, _: OwnerStamp, _: &str, _: u64) -> bool {
                false
            }
        }
        let fixture = Fixture::new();
        let state = NativeFileForgeState::default();
        let source = fixture.select(&state);
        let native = NativeTxtOwner(|| panic!("the guarded path must not query native ownership"));
        assert_eq!(
            native_candidate(&state, &source, &native),
            Err("TXT consent unavailable")
        );
        assert_eq!(service(&state, &source, &Declines), Err("cancelled"));
        READ_ATTEMPTS.with(|count| assert_eq!(count.get(), 0));
    }
}
