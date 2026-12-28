//! Candidate optional Windows-only HomeCloud host. No WebView file APIs,
//! automatic connection, credential or arbitrary endpoint parameters.
use super::homecloud_guard::{OwnerLifecycle, trusted_origin};
use diskforge_homecloud::{
    desktop_host::{DesktopHost, NativeDialogs},
    desktop_session::DesktopSession,
    host_session::{Fence, HostError, HostView},
    windows_ca::{SelectedCaError, read_selected_public_ca},
    windows_login::{
        ConfirmedTarget, NativeLoginError, PromptedLogin, VerifiedTarget, prompt_loopback_trust,
    },
};
use diskforge_native::transfer::remote_restore::OwnerRevocations;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{Manager, Url, WebviewWindow};
use tokio::sync::oneshot;
use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::{GetCurrentProcessId, GetCurrentThreadId},
    UI::{
        Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EX_NOPLACESBAR,
            OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
            OFN_NODEREFERENCELINKS, OFN_NONETWORKBUTTON, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        WindowsAndMessaging::GetWindowThreadProcessId,
    },
};
use zeroize::Zeroizing;

// This candidate is compile/test only. Even explicit feature-on must
// open no modal and perform no TLS before a separately approved GUI recipe.
// Never enable this gate in the ordinary desktop build.
const HOST_RUNTIME_ALLOWED: bool = false;

pub(crate) trait RevokeOwnerAttempts {
    fn revoke_all(&self) -> bool;
}

impl RevokeOwnerAttempts for OwnerRevocations {
    fn revoke_all(&self) -> bool {
        OwnerRevocations::revoke_all(self)
    }
}

pub(crate) type HomeCloudState = HomeCloudStateInner<OwnerRevocations>;

#[derive(Default)]
pub(crate) struct HomeCloudStateInner<R> {
    host: DesktopHost,
    lifecycle: Mutex<OwnerLifecycle>,
    attempts: R,
}
pub(crate) fn local_origin(label: &str, url: &Url) -> bool {
    trusted_origin(
        label,
        url.scheme(),
        url.host_str(),
        url.port(),
        url.username(),
        url.password().is_some(),
        tauri::is_dev() && cfg!(debug_assertions),
    )
}
impl<R: RevokeOwnerAttempts> HomeCloudStateInner<R> {
    fn invalidate_owner(&self) -> bool {
        let revoked = self.attempts.revoke_all();
        let disconnected = self.host.invalidate_native_owner().is_ok();
        revoked && disconnected
    }

    pub(crate) fn page_load(&self, label: &str, finished: bool, url: &Url) {
        if label != "main" {
            return;
        }
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            lifecycle.page_load(label, finished, local_origin(label, url), || {
                self.invalidate_owner()
            });
        } else {
            // A poisoned owner must still revoke every registered attempt.
            self.invalidate_owner();
        }
    }

    pub(crate) fn close(&self, label: &str) {
        if label != "main" {
            return;
        }
        if let Ok(mut lifecycle) = self.lifecycle.lock() {
            lifecycle.close(label, || {
                self.invalidate_owner();
            });
        } else {
            self.invalidate_owner();
        }
    }
}

impl HomeCloudStateInner<OwnerRevocations> {
    pub(crate) fn authorize(&self, window: &WebviewWindow) -> Result<(), HostError> {
        let url = window.url().map_err(|_| HostError::Refused)?;
        let lifecycle = self.lifecycle.lock().map_err(|_| HostError::Unavailable)?;
        if !lifecycle.permits(window.label(), local_origin(window.label(), &url)) {
            return Err(HostError::Refused);
        }
        Ok(())
    }
    pub(crate) fn snapshot(&self, window: &WebviewWindow) -> Result<HostView, HostError> {
        let url = window.url().map_err(|_| HostError::Refused)?;
        let lifecycle = self.lifecycle.lock().map_err(|_| HostError::Unavailable)?;
        if !lifecycle.permits(window.label(), local_origin(window.label(), &url)) {
            return Err(HostError::Refused);
        }
        // Snapshot and lifecycle validation are atomic: a new page cannot
        // observe a previous document's native session during invalidation.
        self.host.snapshot()
    }
    pub(crate) async fn connect(
        &self,
        window: WebviewWindow,
        epoch: &str,
    ) -> Result<HostView, HostError> {
        self.authorize(&window)?;
        let dialogs = NativeWindowDialogs { window };
        let outcome = self.host.connect(epoch, &dialogs).await?;
        self.current_outcome(&dialogs.window, outcome)
    }
    pub(crate) async fn roots(
        &self,
        window: &WebviewWindow,
        epoch: &str,
    ) -> Result<HostView, HostError> {
        self.authorize(window)?;
        let outcome = self.host.list_roots(epoch).await?;
        self.current_outcome(window, outcome)
    }
    pub(crate) async fn open_root(
        &self,
        window: &WebviewWindow,
        epoch: &str,
        revision: &str,
        slot: u16,
    ) -> Result<HostView, HostError> {
        self.authorize(window)?;
        let outcome = self.host.open_root(epoch, revision, slot).await?;
        self.current_outcome(window, outcome)
    }
    pub(crate) async fn disconnect(
        &self,
        window: &WebviewWindow,
        epoch: &str,
    ) -> Result<HostView, HostError> {
        self.authorize(window)?;
        let outcome = self.host.disconnect(epoch).await?;
        self.current_outcome(window, outcome)
    }
    fn current_outcome(
        &self,
        window: &WebviewWindow,
        outcome: HostView,
    ) -> Result<HostView, HostError> {
        let current = self.snapshot(window)?;
        if current.epoch != outcome.epoch {
            return Err(HostError::Invalidated);
        }
        Ok(current)
    }
}

struct NativeWindowDialogs {
    window: WebviewWindow,
}
type NativeResult<T> = Result<T, NativeLoginError>;
type NativeFence = Fence<DesktopSession>;

fn verify_fence(fence: &NativeFence) -> NativeResult<()> {
    fence.check().map_err(|_| NativeLoginError::Refused)
}

/// Called on the native main thread only. HWND originates from Tauri,
/// not an invoke argument. Verify process, thread, document and fence.
fn owner(window: &WebviewWindow, fence: &NativeFence) -> NativeResult<HWND> {
    verify_fence(fence)?;
    let state = window
        .try_state::<HomeCloudState>()
        .ok_or(NativeLoginError::Unavailable)?;
    state
        .authorize(window)
        .map_err(|_| NativeLoginError::Refused)?;
    let handle = window.hwnd().map_err(|_| NativeLoginError::Unavailable)?;
    let hwnd: HWND = handle.0.cast();
    if hwnd.is_null() {
        return Err(NativeLoginError::Refused);
    }
    let mut pid = 0;
    // SAFETY: HWND from Tauri; output points to a local initialized u32.
    let tid = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if tid == 0 || pid != unsafe { GetCurrentProcessId() } || tid != unsafe { GetCurrentThreadId() }
    {
        return Err(NativeLoginError::Refused);
    }
    Ok(hwnd)
}

impl NativeWindowDialogs {
    async fn on_owner<T: Send + 'static, F>(
        &self,
        fence: NativeFence,
        action: F,
    ) -> NativeResult<(NativeFence, T)>
    where
        F: FnOnce(HWND) -> NativeResult<T> + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        let window = self.window.clone();
        self.window
            .run_on_main_thread(move || {
                // The fence remains owned by this callback even if its async
                // recipient vanishes. No HWND leaves this closure.
                let result = (|| {
                    let hwnd = owner(&window, &fence)?;
                    let value = action(hwnd)?;
                    if owner(&window, &fence)? != hwnd {
                        return Err(NativeLoginError::Refused);
                    }
                    Ok(value)
                })();
                let _ = tx.send((fence, result));
            })
            .map_err(|_| NativeLoginError::Unavailable)?;
        let (fence, result) = rx.await.map_err(|_| NativeLoginError::Unavailable)?;
        verify_fence(&fence)?;
        Ok((fence, result?))
    }
}

impl NativeDialogs for NativeWindowDialogs {
    async fn select_and_confirm(&self, fence: NativeFence) -> NativeResult<ConfirmedTarget> {
        if !HOST_RUNTIME_ALLOWED {
            return Err(NativeLoginError::Unavailable);
        }
        let (fence, trust) = self.on_owner(fence, prompt_loopback_trust).await?;
        let (fence, selected_file) = self.on_owner(fence, select_public_ca_file).await?;
        let (fence, selected) = tauri::async_runtime::spawn_blocking(move || {
            verify_fence(&fence)?;
            let mut bytes = read_public_ca(&selected_file)?;
            verify_fence(&fence)?;
            // Transfer allocation to SelectedLoopback's Zeroizing wrapper;
            // no extra copy nor file path presented to the renderer.
            let selected = trust.select_public_ca(std::mem::take(&mut *bytes))?;
            Ok::<_, NativeLoginError>((fence, selected))
        })
        .await
        .map_err(|_| NativeLoginError::Unavailable)??;
        let (fence, confirmed) = self
            .on_owner(fence, move |hwnd| selected.confirm(hwnd))
            .await?;
        drop(fence); // release callback reservation before DesktopHost phase advance
        Ok(confirmed)
    }
    async fn prompt_verified(
        &self,
        verified: VerifiedTarget,
        fence: NativeFence,
    ) -> NativeResult<PromptedLogin> {
        if !HOST_RUNTIME_ALLOWED {
            return Err(NativeLoginError::Unavailable);
        }
        let (fence, prompted) = self
            .on_owner(fence, move |hwnd| verified.prompt(hwnd))
            .await?;
        drop(fence);
        Ok(prompted)
    }
}

fn ca_error(error: SelectedCaError) -> NativeLoginError {
    match error {
        SelectedCaError::Unavailable => NativeLoginError::Unavailable,
        SelectedCaError::Refused | SelectedCaError::TooLarge | SelectedCaError::NotCertificate => {
            NativeLoginError::Trust
        }
    }
}

fn read_public_ca(path: &Path) -> NativeResult<Zeroizing<Vec<u8>>> {
    // The local path comes strictly from the owner-thread picker. The
    // independently validated #495 reader owns each handle and verifies
    // NTFS identity, bounds and certificate-only bytes; no fallback.
    read_selected_public_ca(path).map_err(ca_error)
}

/// The actual Windows common dialog is owned by the native UI thread.
/// The selected path is never a grant: the future bounded handle reader
/// must independently reject nonlocal/reparse/ambiguous targets.
fn select_public_ca_file(hwnd: HWND) -> NativeResult<PathBuf> {
    let title: Vec<u16> = "DiskForge — Certificat CA public HomeCloud"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let filter: Vec<u16> = "Certificat CA PEM public (*.pem)\0*.pem\0\0"
        .encode_utf16()
        .collect();
    let mut file = vec![0u16; 32_768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS
            | OFN_NONETWORKBUTTON
            | OFN_HIDEREADONLY,
        FlagsEx: OFN_EX_NOPLACESBAR,
        ..Default::default()
    };
    // SAFETY: valid owning HWND and live NUL-terminated buffers; the dialog
    // is modal, with one selection and no callback from foreign pointers.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return Err(if unsafe { CommDlgExtendedError() } == 0 {
            NativeLoginError::Cancelled
        } else {
            NativeLoginError::Unavailable
        });
    }
    let end = file
        .iter()
        .position(|ch| *ch == 0)
        .ok_or(NativeLoginError::Refused)?;
    if end == 0 {
        return Err(NativeLoginError::Refused);
    }
    Ok(PathBuf::from(OsString::from_wide(&file[..end])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TwoAttempts {
        first_visited: AtomicBool,
        sibling_visited: AtomicBool,
        first_can_revoke: bool,
    }

    impl RevokeOwnerAttempts for TwoAttempts {
        fn revoke_all(&self) -> bool {
            self.first_visited.store(true, Ordering::Relaxed);
            self.sibling_visited.store(true, Ordering::Relaxed);
            self.first_can_revoke
        }
    }

    #[test]
    fn owner_callbacks_revoke_attempts_only_for_main_and_keep_failed_owner_closed() {
        let trusted = Url::parse("tauri://localhost").unwrap();
        let owner = HomeCloudStateInner {
            host: DesktopHost::default(),
            lifecycle: Mutex::new(OwnerLifecycle::default()),
            attempts: TwoAttempts {
                first_visited: AtomicBool::new(false),
                sibling_visited: AtomicBool::new(false),
                first_can_revoke: false,
            },
        };
        let permits = || owner.lifecycle.lock().unwrap().permits("main", true);
        // Establish prior readiness without visiting pending fixture attempts.
        owner
            .lifecycle
            .lock()
            .unwrap()
            .page_load("main", true, true, || true);
        assert!(permits());
        owner.page_load("secondary", true, &trusted);
        owner.close("secondary");
        assert!(permits());
        assert!(!owner.attempts.first_visited.load(Ordering::Relaxed));
        assert!(!owner.attempts.sibling_visited.load(Ordering::Relaxed));

        owner.close("main");
        assert!(!permits());
        assert!(owner.attempts.first_visited.load(Ordering::Relaxed));
        assert!(owner.attempts.sibling_visited.load(Ordering::Relaxed));

        owner.attempts.first_visited.store(false, Ordering::Relaxed);
        owner
            .attempts
            .sibling_visited
            .store(false, Ordering::Relaxed);
        owner.page_load("main", true, &trusted);
        assert!(!permits());
        assert!(owner.attempts.first_visited.load(Ordering::Relaxed));
        assert!(owner.attempts.sibling_visited.load(Ordering::Relaxed));
    }

    #[test]
    fn runtime_gate_closed_and_ca_errors_static() {
        assert!(!HOST_RUNTIME_ALLOWED);
        assert_eq!(
            ca_error(SelectedCaError::Unavailable),
            NativeLoginError::Unavailable
        );
        for error in [
            SelectedCaError::Refused,
            SelectedCaError::TooLarge,
            SelectedCaError::NotCertificate,
        ] {
            assert_eq!(ca_error(error), NativeLoginError::Trust);
        }
    }
}
