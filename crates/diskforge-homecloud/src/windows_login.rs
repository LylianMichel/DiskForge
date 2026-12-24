//! Unregistered Windows-only trust and credential prompt. Called on the
//! native owning UI thread, not from an IPC command with renderer input.
//! No fallback to a WebView, console, saved credentials or arbitrary URL.
use crate::{
    desktop_session::DesktopSession,
    explorer_bridge::{ExplorerError, HomeCloudExplorer},
    remote_client::HomeCloudClient,
};
use diskforge_domain::homecloud::contract::AccountId;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    net::{Ipv4Addr, SocketAddr},
    num::NonZeroU16,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::{
        Controls::{EM_EMPTYUNDOBUFFER, EM_SETLIMITTEXT},
        WindowsAndMessaging::{
            DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetDlgItemTextW, GetWindowTextLengthW,
            GetWindowThreadProcessId, MessageBoxW, SendMessageW, SetDlgItemTextW, BS_DEFPUSHBUTTON,
            DS_CENTER, DS_SETFONT, ES_AUTOHSCROLL, ES_PASSWORD, IDCANCEL, IDOK, IDYES,
            MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
            WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
};
use zeroize::{Zeroize, Zeroizing};

const MAX_CERT: usize = 64 * 1024;
const MAX_WIDE: usize = 129;
const ACCOUNT_EDIT: i32 = 100;
const PASSWORD_EDIT: i32 = 101;
const TRUST_FRESHNESS: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeLoginError {
    Cancelled,
    Refused,
    Unavailable,
    Trust,
}

/// Deliberately opaque native trust input. The public CA file must still
/// be selected by the native host, read under its bounded file policy, and
/// compared to the independently entered digest. No renderer constructor.
pub struct NativeTrustInput {
    port: NonZeroU16,
    fingerprint: [u8; 32],
}
impl NativeTrustInput {
    pub fn select_public_ca(self, ca_pem: Vec<u8>) -> Result<SelectedLoopback, NativeLoginError> {
        SelectedLoopback::from_trusted_selection(self.port, ca_pem, self.fingerprint)
    }
}

fn parse_trust_fields(port: &str, fingerprint: &str) -> Result<NativeTrustInput, NativeLoginError> {
    if port.is_empty()
        || port.len() > 5
        || !port.bytes().all(|b| b.is_ascii_digit())
        || fingerprint.len() != 64
        || !fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(NativeLoginError::Refused);
    }
    let port = port
        .parse::<u16>()
        .ok()
        .and_then(NonZeroU16::new)
        .ok_or(NativeLoginError::Refused)?;
    fn hex(b: u8) -> u8 {
        match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => unreachable!("checked above"),
        }
    }
    let mut digest = [0; 32];
    for (i, pair) in fingerprint.as_bytes().chunks_exact(2).enumerate() {
        digest[i] = hex(pair[0]) << 4 | hex(pair[1]);
    }
    Ok(NativeTrustInput {
        port,
        fingerprint: digest,
    })
}

/// Native owning UI thread only. The first field is a port, never a URL;
/// the second is a digest acquired independently of the selected CA.
pub fn prompt_loopback_trust(owner: HWND) -> Result<NativeTrustInput, NativeLoginError> {
    if !owned_native_window(owner) {
        return Err(NativeLoginError::Refused);
    }
    let (port, fingerprint) = prompt_fields(owner, true)?;
    if !owned_native_window(owner) {
        return Err(NativeLoginError::Refused);
    }
    parse_trust_fields(&port, &fingerprint)
}

/// Native setup must acquire the CA bytes and expected SHA-256 through
/// independent trusted user selection/verification. This constructor does
/// not confer that trust by itself and is deliberately not Deserialize.
pub struct SelectedLoopback {
    address: SocketAddr,
    ca_pem: Zeroizing<Vec<u8>>,
    fingerprint: [u8; 32],
}
impl SelectedLoopback {
    pub fn from_trusted_selection(
        port: NonZeroU16,
        ca_pem: Vec<u8>,
        expected_sha256: [u8; 32],
    ) -> Result<Self, NativeLoginError> {
        let ca_pem = Zeroizing::new(ca_pem);
        if ca_pem.is_empty()
            || ca_pem.len() > MAX_CERT
            || Sha256::digest(&ca_pem)[..] != expected_sha256
        {
            return Err(NativeLoginError::Trust);
        }
        Ok(Self {
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, port.get())),
            ca_pem,
            fingerprint: expected_sha256,
        })
    }

    /// Must be called on the trusted native window's owning UI thread
    /// (the window handle is never supplied by the renderer).
    pub fn confirm(self, owner: HWND) -> Result<ConfirmedTarget, NativeLoginError> {
        if !owned_native_window(owner) {
            return Err(NativeLoginError::Refused);
        }
        // Rustls parses the CA first. This constructs a client but opens no
        // network connection, and never enables a certificate bypass.
        let client = HomeCloudClient::new(self.address, &self.ca_pem, true)
            .map_err(|_| NativeLoginError::Trust)?;
        let digest: String = self
            .fingerprint
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let caption = wide("DiskForge — HomeCloud local");
        let text = wide(&format!(
            "Connexion HomeCloud en lecture seule à {}.\n\nCA PEM SHA-256 :\n{}\n\nComparez cette empreinte avec votre serveur par une source indépendante. N'entrez que le compte HomeCloud dédié, jamais votre mot de passe Windows.\n\nConfirmer cette cible ?",
            self.address, digest
        ));
        // SAFETY: native modal confirmation, owned null-terminated strings
        // live for the duration of synchronous call.
        if unsafe {
            MessageBoxW(
                owner,
                text.as_ptr(),
                caption.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        } != IDYES
        {
            return Err(NativeLoginError::Cancelled);
        }
        // A modal UI pumps events. Revalidate native ownership before
        // constructing the one-shot proof, and never keep a raw HWND
        // across the async TLS health request.
        if !owned_native_window(owner) {
            return Err(NativeLoginError::Refused);
        }
        Ok(ConfirmedTarget {
            client,
            owner_key: owner as usize,
            owner_thread: unsafe { GetCurrentThreadId() },
            confirmed_at: Instant::now(),
        })
    }
}

/// No renderer input or credential. This value can only be obtained
/// through the native confirmation above. Verify the actual TLS endpoint
/// before a password control is even created.
pub struct ConfirmedTarget {
    client: HomeCloudClient,
    owner_key: usize,
    owner_thread: u32,
    confirmed_at: Instant,
}
impl ConfirmedTarget {
    pub async fn verify(mut self) -> Result<VerifiedTarget, ExplorerError> {
        if !fresh_at(Instant::now(), self.confirmed_at) {
            return Err(ExplorerError::Refused);
        }
        self.client.health().await?;
        if !fresh_at(Instant::now(), self.confirmed_at) {
            return Err(ExplorerError::Refused);
        }
        Ok(VerifiedTarget {
            target: self,
            verified_at: Instant::now(),
        })
    }
}

/// One successful fresh health response over authenticated TLS, on the
/// confirmed endpoint. Trusted host must invalidate this capability if
/// its native window is closed/recreated. Not a transferable renderer DTO.
pub struct VerifiedTarget {
    target: ConfirmedTarget,
    verified_at: Instant,
}
impl VerifiedTarget {
    pub fn prompt(self, owner: HWND) -> Result<PromptedLogin, NativeLoginError> {
        if !fresh_at(Instant::now(), self.verified_at)
            || !fresh_at(Instant::now(), self.target.confirmed_at)
            || self.target.owner_key != owner as usize
            || self.target.owner_thread != unsafe { GetCurrentThreadId() }
            || !owned_native_window(owner)
        {
            return Err(NativeLoginError::Refused);
        }
        let (username, password) = prompt_dedicated_account(owner)?;
        // A modal dialog pumps messages; check ownership AND freshness again
        // before consuming the verified target and issuing an auth capability.
        if self.target.owner_key != owner as usize
            || self.target.owner_thread != unsafe { GetCurrentThreadId() }
            || !owned_native_window(owner)
            || !fresh_at(Instant::now(), self.verified_at)
            || !fresh_at(Instant::now(), self.target.confirmed_at)
        {
            return Err(NativeLoginError::Refused);
        }
        let client = self.target.client;
        let account = AccountId::new(&username).map_err(|_| NativeLoginError::Refused)?;
        if !(12..=128).contains(&password.as_bytes().len()) {
            return Err(NativeLoginError::Refused);
        }
        Ok(PromptedLogin {
            client,
            account,
            password,
            issued_at: Instant::now(),
        })
    }
}

/// No HWND or serialization survives the modal dialog. Only Rust may own
/// this one-shot value and pass it to the async TLS authenticator.
pub struct PromptedLogin {
    client: HomeCloudClient,
    account: AccountId,
    password: Zeroizing<String>,
    issued_at: Instant,
}
impl PromptedLogin {
    pub async fn authenticate(mut self) -> Result<DesktopSession, ExplorerError> {
        if !fresh_at(Instant::now(), self.issued_at) {
            return Err(ExplorerError::Refused);
        }
        let result = self
            .client
            .login(&self.account, self.password.as_bytes())
            .await;
        self.password.zeroize();
        result?;
        DesktopSession::from_authenticated(HomeCloudExplorer::from_authenticated(self.client)?)
    }
}

fn fresh_at(now: Instant, issued: Instant) -> bool {
    now.checked_duration_since(issued)
        .is_some_and(|elapsed| elapsed < TRUST_FRESHNESS)
}

fn owned_native_window(owner: HWND) -> bool {
    if owner.is_null() {
        return false;
    }
    let mut pid = 0;
    // SAFETY: HWND from native host; Win32 validates handle; pid output
    // points to a local u32. No renderer-provided HWND.
    let thread = unsafe { GetWindowThreadProcessId(owner, &mut pid) };
    thread != 0
        && pid == unsafe { GetCurrentProcessId() }
        && thread == unsafe { GetCurrentThreadId() }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn utf16_secret(buffer: &[u16]) -> Result<Zeroizing<String>, NativeLoginError> {
    let n = buffer
        .iter()
        .position(|c| *c == 0)
        .ok_or(NativeLoginError::Refused)?;
    // Decode directly into an owned zeroizing allocation, including errors.
    let mut result = Zeroizing::new(String::with_capacity(n * 3));
    for scalar in char::decode_utf16(buffer[..n].iter().copied()) {
        result.push(scalar.map_err(|_| NativeLoginError::Refused)?);
    }
    Ok(result)
}

// A dedicated modal dialog uses two blank standard EDIT controls; no
// Credential Manager, credential provider, OS autofill or saved account.
struct DialogContext {
    window: HWND,
    username: Zeroizing<[u16; MAX_WIDE]>,
    password: Zeroizing<[u16; MAX_WIDE]>,
}
impl Default for DialogContext {
    fn default() -> Self {
        Self {
            window: null_mut(),
            username: Zeroizing::new([0; MAX_WIDE]),
            password: Zeroizing::new([0; MAX_WIDE]),
        }
    }
}
thread_local! {
    static PROMPT: RefCell<Option<DialogContext>> = const { RefCell::new(None) };
}

/// Standard DLGTEMPLATE is a WORD sequence, aligned to DWORD for its header
/// and each DLGITEMTEMPLATE. Copy into u32 storage to guarantee alignment.
fn prompt_template(trust: bool) -> Vec<u32> {
    fn dword(words: &mut Vec<u16>, value: u32) {
        words.extend([value as u16, (value >> 16) as u16]);
    }
    fn text(words: &mut Vec<u16>, value: &str) {
        words.extend(value.encode_utf16().chain(Some(0)));
    }
    fn item(words: &mut Vec<u16>, style: u32, bounds: [u16; 4], id: u16, class: u16, label: &str) {
        if words.len() % 2 != 0 {
            words.push(0);
        }
        dword(words, style);
        dword(words, 0);
        words.extend(bounds);
        words.extend([id, 0xffff, class]);
        text(words, label);
        words.push(0); // no creation data
    }
    let mut words = Vec::new();
    dword(
        &mut words,
        WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_CENTER as u32 | DS_SETFONT as u32,
    );
    dword(&mut words, 0);
    words.extend([7, 0, 0, 235, 119]);
    words.extend([0, 0]); // no menu or custom class
    text(
        &mut words,
        if trust {
            "DiskForge — Confiance HomeCloud"
        } else {
            "DiskForge — Compte HomeCloud"
        },
    );
    words.push(9);
    text(&mut words, "MS Shell Dlg");
    let label = WS_CHILD | WS_VISIBLE;
    let edit = label | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32;
    let button = label | WS_TABSTOP;
    item(
        &mut words,
        label,
        [7, 7, 221, 21],
        0xffff,
        0x82,
        if trust {
            "Saisissez le port local et l’empreinte SHA-256 obtenue indépendamment du fichier CA."
        } else {
            "Saisissez uniquement votre compte HomeCloud dédié. Aucun identifiant Windows."
        },
    );
    item(
        &mut words,
        label,
        [7, 34, 221, 9],
        0xffff,
        0x82,
        if trust {
            "Port local (1 à 65535)"
        } else {
            "Identifiant HomeCloud"
        },
    );
    item(
        &mut words,
        edit,
        [7, 44, 221, 14],
        ACCOUNT_EDIT as u16,
        0x81,
        "",
    );
    item(
        &mut words,
        label,
        [7, 64, 221, 9],
        0xffff,
        0x82,
        if trust {
            "Empreinte SHA-256 du PEM (64 caractères hex.)"
        } else {
            "Mot de passe HomeCloud"
        },
    );
    item(
        &mut words,
        if trust {
            edit
        } else {
            edit | ES_PASSWORD as u32
        },
        [7, 74, 221, 14],
        PASSWORD_EDIT as u16,
        0x81,
        "",
    );
    item(
        &mut words,
        button | BS_DEFPUSHBUTTON as u32,
        [120, 98, 53, 14],
        IDOK as u16,
        0x80,
        if trust { "Continuer" } else { "Connexion" },
    );
    item(
        &mut words,
        button,
        [175, 98, 53, 14],
        IDCANCEL as u16,
        0x80,
        "Annuler",
    );
    if words.len() % 2 != 0 {
        words.push(0);
    }
    words
        .chunks_exact(2)
        .map(|p| p[0] as u32 | ((p[1] as u32) << 16))
        .collect()
}

// Reserve exactly one dialog lifetime per owning UI thread. A drop
// guard releases and zeroizes Rust state on error or unwind, not only
// the normal DialogBox return path.
struct ModalReservation;
impl ModalReservation {
    fn acquire() -> Result<Self, NativeLoginError> {
        let reserved = PROMPT
            .try_with(|slot| {
                let Ok(mut slot) = slot.try_borrow_mut() else {
                    return false;
                };
                if slot.is_some() {
                    return false;
                }
                *slot = Some(DialogContext::default());
                true
            })
            .unwrap_or(false);
        if reserved {
            Ok(Self)
        } else {
            Err(NativeLoginError::Refused)
        }
    }

    fn take(&self) -> Result<DialogContext, NativeLoginError> {
        PROMPT
            .try_with(|slot| slot.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
            .ok()
            .flatten()
            .ok_or(NativeLoginError::Unavailable)
    }
}
impl Drop for ModalReservation {
    fn drop(&mut self) {
        let _ = self.take();
    }
}

fn prompt_dedicated_account(
    owner: HWND,
) -> Result<(Zeroizing<String>, Zeroizing<String>), NativeLoginError> {
    prompt_fields(owner, false)
}

fn prompt_fields(
    owner: HWND,
    trust: bool,
) -> Result<(Zeroizing<String>, Zeroizing<String>), NativeLoginError> {
    if !owned_native_window(owner) {
        return Err(NativeLoginError::Refused);
    }
    let reservation = ModalReservation::acquire()?;
    let template = prompt_template(trust);
    // SAFETY: native module handle and valid parent; DWORD-aligned static
    // Win32 standard dialog template lives through the blocking call.
    // No application pointer is accepted from a window message.
    let result = unsafe {
        let module = GetModuleHandleW(null());
        if module.is_null() {
            -1
        } else {
            DialogBoxIndirectParamW(module, template.as_ptr().cast(), owner, Some(login_proc), 0)
        }
    };
    let context = reservation.take()?;
    match result {
        value if value == IDCANCEL as isize => Err(NativeLoginError::Cancelled),
        value if value == IDOK as isize => Ok((
            utf16_secret(&context.username[..])?,
            utf16_secret(&context.password[..])?,
        )),
        _ => Err(NativeLoginError::Unavailable),
    }
}

/// Win32 may re-enter on SetDlgItemTextW/EndDialog. try_borrow_mut prevents
/// aliasing or panic. Messages outside this one modal session are ignored;
/// no lParam pointer dereference. The caller owns the UI thread.
unsafe extern "system" fn login_proc(window: HWND, message: u32, wparam: usize, _: isize) -> isize {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        PROMPT
            .try_with(|slot| {
                let Ok(mut slot) = slot.try_borrow_mut() else {
                    return 0;
                };
                let Some(context) = slot.as_mut() else {
                    return 0;
                };
                if message == WM_INITDIALOG && context.window.is_null() {
                    context.window = window;
                    for id in [ACCOUNT_EDIT, PASSWORD_EDIT] {
                        // SAFETY: controls belong to the created modal window.
                        let control = unsafe { GetDlgItem(window, id) };
                        if control.is_null() {
                            unsafe { EndDialog(window, -1) };
                            return 1;
                        }
                        unsafe { SendMessageW(control, EM_SETLIMITTEXT, MAX_WIDE - 1, 0) };
                    }
                    return 1; // default dialog manager sets keyboard focus
                }
                if context.window != window {
                    return 0;
                }
                let id = (wparam & 0xffff) as i32;
                if message == WM_CLOSE || (message == WM_COMMAND && id == IDCANCEL) {
                    clear_edits(window);
                    unsafe { EndDialog(window, IDCANCEL as isize) };
                    return 1;
                }
                if message == WM_COMMAND && id == IDOK {
                    let valid = read_edit(window, ACCOUNT_EDIT, &mut context.username)
                        && read_edit(window, PASSWORD_EDIT, &mut context.password);
                    clear_edits(window);
                    unsafe { EndDialog(window, if valid { IDOK as isize } else { -1 }) };
                    return 1;
                }
                0
            })
            .unwrap_or(0)
    }));
    match result {
        Ok(value) => value,
        Err(_) => {
            // Prevent an unwind across the Win32 callback boundary. The
            // modal reservation zeroizes state after EndDialog returns.
            // A panic=abort process cannot guarantee cleanup.
            clear_edits(window);
            unsafe { EndDialog(window, -1) };
            1
        }
    }
}

fn read_edit(window: HWND, id: i32, buffer: &mut [u16; MAX_WIDE]) -> bool {
    buffer.zeroize();
    // SAFETY: fixed writable UTF-16 output, bound in characters includes
    // trailing NUL. Exact observed length prevents truncation.
    unsafe {
        let control = GetDlgItem(window, id);
        if control.is_null() {
            return false;
        }
        let count = GetWindowTextLengthW(control);
        if count <= 0 || count as usize >= MAX_WIDE {
            return false;
        }
        let written = GetDlgItemTextW(window, id, buffer.as_mut_ptr(), MAX_WIDE as i32);
        written == count as u32
            && buffer[count as usize] == 0
            && !buffer[..count as usize].contains(&0)
    }
}
fn clear_edits(window: HWND) {
    // OS control backing buffers are outside Rust ownership; clearing text
    // and undo buffer is best effort, not a guarantee of OS memory erasure.
    let empty = [0u16];
    for id in [ACCOUNT_EDIT, PASSWORD_EDIT] {
        unsafe {
            SetDlgItemTextW(window, id, empty.as_ptr());
            let control = GetDlgItem(window, id);
            if !control.is_null() {
                SendMessageW(control, EM_EMPTYUNDOBUFFER, 0, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trust_port_and_digest_accept_only_bounded_literal_input() {
        let digest = "aB".repeat(32);
        let input = parse_trust_fields("48765", &digest).unwrap();
        assert_eq!(input.port.get(), 48765);
        assert_eq!(input.fingerprint, [0xab; 32]);
        for port in [
            "",
            "0",
            "65536",
            "127.0.0.1:42",
            " 42",
            "+42",
            "https://127.0.0.1",
        ] {
            assert!(parse_trust_fields(port, &digest).is_err());
        }
        for invalid in ["", "abc", &"G".repeat(64), &"1".repeat(65)] {
            assert!(parse_trust_fields("42", invalid).is_err());
        }
        assert!(input
            .select_public_ca(b"mismatched fixture".to_vec())
            .is_err());
        assert!(prompt_loopback_trust(null_mut()).is_err());
    }
    #[test]
    fn exact_trust_requires_matching_fingerprint_and_loopback() {
        let ca = b"fixture not usable as a real certificate".to_vec();
        let digest = Sha256::digest(&ca).into();
        let selected = SelectedLoopback::from_trusted_selection(
            NonZeroU16::new(48765).unwrap(),
            ca.clone(),
            digest,
        )
        .unwrap();
        assert_eq!(selected.address.to_string(), "127.0.0.1:48765");
        assert!(SelectedLoopback::from_trusted_selection(
            NonZeroU16::new(48765).unwrap(),
            ca,
            [0; 32]
        )
        .is_err());
        assert!(selected.confirm(null_mut()).is_err());
        assert!(utf16_secret(&[65, 66]).is_err());
        assert!(utf16_secret(&[0xD800, 0]).is_err());
        assert_eq!(utf16_secret(&[65, 0]).unwrap().as_str(), "A");
    }

    #[test]
    fn template_has_only_blank_account_and_password_edits() {
        let template = prompt_template(false);
        let words: Vec<u16> = template
            .iter()
            .flat_map(|v| [*v as u16, (*v >> 16) as u16])
            .collect();
        assert_eq!(words[4], 7);
        let mut cursor = 11; // header + empty menu/class
        fn skip_string(words: &[u16], cursor: &mut usize) {
            while words[*cursor] != 0 {
                *cursor += 1;
            }
            *cursor += 1;
        }
        skip_string(&words, &mut cursor); // title
        cursor += 1; // point size
        skip_string(&words, &mut cursor); // font
        let mut edits = Vec::new();
        for _ in 0..7 {
            cursor += cursor % 2;
            let style = words[cursor] as u32 | ((words[cursor + 1] as u32) << 16);
            let id = words[cursor + 8] as i32;
            assert_eq!(words[cursor + 9], 0xffff);
            let class = words[cursor + 10];
            cursor += 11;
            let empty = words[cursor] == 0;
            skip_string(&words, &mut cursor);
            assert_eq!(words[cursor], 0);
            cursor += 1;
            if class == 0x81 {
                assert!(empty);
                edits.push((id, style & ES_PASSWORD as u32 != 0));
            }
        }
        assert_eq!(edits, vec![(ACCOUNT_EDIT, false), (PASSWORD_EDIT, true)]);
    }

    #[test]
    fn native_modal_reservation_reentrance_unwind_and_expiry_fail_closed() {
        let now = Instant::now();
        assert!(fresh_at(now, now));
        assert!(!fresh_at(now + TRUST_FRESHNESS, now));
        assert!(!fresh_at(now, now + Duration::from_secs(1)));
        let first = ModalReservation::acquire().unwrap();
        assert!(ModalReservation::acquire().is_err());
        PROMPT.with(|slot| slot.borrow_mut().as_mut().unwrap().password[0] = 65);
        drop(first);
        assert!(PROMPT.with(|slot| slot.borrow().is_none()));
        let _ = std::panic::catch_unwind(|| {
            let _reservation = ModalReservation::acquire().unwrap();
            PROMPT.with(|slot| slot.borrow_mut().as_mut().unwrap().password[0] = 66);
            panic!("synthetic unwind");
        });
        assert!(PROMPT.with(|slot| slot.borrow().is_none()));
        assert!(ModalReservation::acquire().is_ok());
    }
}
