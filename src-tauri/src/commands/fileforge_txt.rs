//! Dormant internal TXT consent bridge, never exposed as IPC. It never returns file content,
//! filesystem paths, handler commands, or authority to open anything.
#[path = "fileforge_txt_owner.rs"]
mod owner;

use diskforge_native::fileforge_live::{NativeFileForgeState, NativeTxtSelection};
pub(crate) use owner::TxtOwnerState;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use tauri::{AppHandle, Manager, Url, WebviewWindow};

// Keep closed until the exact Tauri/WebView2 callback ordering and owner
// identity are exercised with a dedicated interactive QA authorization.
pub(crate) const TXT_COMMAND_ALLOWED: bool = false;
pub(crate) const TXT_MENU_SIGNAL_ID: &str = "fileforge-txt-invitation";

fn trusted_document(label: &str, url: &Url) -> bool {
    label == "main"
        && matches!(
            (url.scheme(), url.host_str(), url.port()),
            ("http", Some("tauri.localhost"), None) | ("tauri", Some("localhost"), None)
        )
        && matches!(url.path(), "/" | "/index.html")
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
}

pub(crate) fn page_load(state: &TxtOwnerState, label: &str, finished: bool, url: &Url) {
    state.page_load(label, finished, trusted_document(label, url));
}

pub(crate) fn close(state: &TxtOwnerState, label: &str) {
    state.close(label);
}

struct Invocation(Arc<AtomicBool>);

impl Drop for Invocation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

// The future native-only UI acquires this lease before presenting choices.
// Neither the choices nor the selected token can originate from IPC. A menu
// event alone is not proof of origin; the owner window must be established
// by the native host, on its UI thread, before calling this function.
pub(crate) struct NativeTxtOwnerChoices {
    window: WebviewWindow,
    owner_handle: usize,
    lease: owner::TxtOwnerLease,
    choices: diskforge_native::fileforge_live::NativeTxtChoices,
}
pub(crate) struct NativeTxtOwnerSelection {
    window: WebviewWindow,
    owner_handle: usize,
    lease: owner::TxtOwnerLease,
    selection: NativeTxtSelection,
}

fn current_choice_owner(
    window: &WebviewWindow,
    lease: &owner::TxtOwnerLease,
    owner_handle: usize,
) -> Option<u64> {
    let url = window.url().ok()?;
    let hwnd = window.hwnd().ok()?.0 as usize;
    if hwnd != owner_handle || !NativeFileForgeState::txt_owner_window_current(hwnd) {
        return None;
    }
    lease.current(window.label(), trusted_document(window.label(), &url))
}

fn begin_native_txt_choice(
    window: WebviewWindow,
    catalogue: &NativeFileForgeState,
    lease: owner::TxtOwnerLease,
    owner_handle: usize,
) -> Result<NativeTxtOwnerChoices, String> {
    if !TXT_COMMAND_ALLOWED {
        return Err("txt_consent_unavailable".into());
    }
    current_choice_owner(&window, &lease, owner_handle).ok_or("txt_owner_refused")?;
    let choices = catalogue.observed_txt_choices()?;
    current_choice_owner(&window, &lease, owner_handle).ok_or("txt_owner_refused")?;
    Ok(NativeTxtOwnerChoices {
        window,
        owner_handle,
        lease,
        choices,
    })
}

impl NativeTxtOwnerChoices {
    fn private_menu_index(&self) -> Option<usize> {
        current_choice_owner(&self.window, &self.lease, self.owner_handle)?;
        let index =
            NativeFileForgeState::pick_txt_index_on_owner_thread(self.owner_handle, &self.choices)?;
        current_choice_owner(&self.window, &self.lease, self.owner_handle)?;
        Some(index)
    }

    fn select(self, catalogue: &NativeFileForgeState) -> Result<NativeTxtOwnerSelection, String> {
        let index = self.private_menu_index().ok_or("txt_choice_refused")?;
        current_choice_owner(&self.window, &self.lease, self.owner_handle)
            .ok_or("txt_owner_refused")?;
        let selection = catalogue.select_observed_txt(self.choices, index)?;
        current_choice_owner(&self.window, &self.lease, self.owner_handle)
            .ok_or("txt_owner_refused")?;
        Ok(NativeTxtOwnerSelection {
            window: self.window,
            owner_handle: self.owner_handle,
            lease: self.lease,
            selection,
        })
    }
}

fn current_offer_owner(window: &WebviewWindow, offer: &owner::TxtOwnerOffer) -> Option<usize> {
    let url = window.url().ok()?;
    let hwnd = window.hwnd().ok()?.0 as usize;
    (offer.current(window.label(), trusted_document(window.label(), &url))
        && NativeFileForgeState::txt_owner_window_current(hwnd))
    .then_some(hwnd)
}

// This is the single transition to catalogue lookup and selection. The
// callback is never invoked by a signal, refusal or invalidated invitation.
fn after_native_invitation<T>(
    offer: owner::TxtOwnerOffer,
    accepted: bool,
    label: &str,
    trusted: bool,
    next: impl FnOnce(owner::TxtOwnerLease) -> T,
) -> Option<T> {
    offer.accept(accepted, label, trusted).map(next)
}

// Tauri menu events are global (another window/tray may emit the same ID).
// This only reserves a neutral invitation; it is not proof of origin,
// consent, a selected reference or authority to access a catalogue.
pub(crate) fn menu_signal(app: &AppHandle) {
    if !TXT_COMMAND_ALLOWED {
        return;
    }
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Some(owner) = app.try_state::<TxtOwnerState>() else {
        return;
    };
    let Some(offer) = owner.reserve_offer() else {
        return;
    };
    let callback_window = window.clone();
    // The reservation is held across queueing and the native modal, without
    // holding any mutex. Re-entry and delayed callbacks fail closed.
    let _ = window.run_on_main_thread(move || {
        let Some(hwnd) = current_offer_owner(&callback_window, &offer) else {
            return;
        };
        let approved = NativeFileForgeState::invite_txt_choice_on_owner_thread(hwnd);
        if !approved || current_offer_owner(&callback_window, &offer) != Some(hwnd) {
            return;
        }
        let Ok(url) = callback_window.url() else {
            return;
        };
        let trusted = trusted_document(callback_window.label(), &url);
        // Only a fresh independent native Yes can mint the lease. No
        // catalogue state is even looked up before that transition.
        let _ =
            after_native_invitation(offer, approved, callback_window.label(), trusted, |lease| {
                let Some(state) = callback_window.try_state::<NativeFileForgeState>() else {
                    return;
                };
                let catalogue = state.inner().clone();
                let Ok(choices) =
                    begin_native_txt_choice(callback_window.clone(), &catalogue, lease, hwnd)
                else {
                    return;
                };
                let Ok(chosen) = choices.select(&catalogue) else {
                    return;
                };
                // The selected token retains the lease during async dispatch.
                // No raw reference, path, command, or response to the renderer.
                let _ = tauri::async_runtime::spawn(async move {
                    let _ = fileforge_confirm_txt_source(chosen, catalogue).await;
                });
            });
    });
}

pub(crate) async fn fileforge_confirm_txt_source(
    chosen: NativeTxtOwnerSelection,
    catalogue: NativeFileForgeState,
) -> Result<String, String> {
    if !TXT_COMMAND_ALLOWED {
        return Ok("txt_consent_unavailable".into());
    }
    let NativeTxtOwnerSelection {
        window,
        owner_handle,
        lease,
        selection,
    } = chosen;
    let Ok(url) = window.url() else {
        return Ok("txt_owner_refused".into());
    };
    if lease
        .current(window.label(), trusted_document(window.label(), &url))
        .is_none()
    {
        return Ok("txt_owner_refused".into());
    }
    let invocation = Invocation(Arc::new(AtomicBool::new(true)));
    let current = Arc::clone(&invocation.0);
    let callback_window = window.clone();
    let (send, receive) = mpsc::sync_channel(1);
    if window
        .run_on_main_thread(move || {
            let result = catalogue.confirm_txt_source_on_owner_thread(selection, || {
                if !current.load(Ordering::Acquire) {
                    return None;
                }
                let url = callback_window.url().ok()?;
                let label = callback_window.label();
                let generation = lease.current(label, trusted_document(label, &url))?;
                let hwnd = callback_window.hwnd().ok()?.0 as usize;
                if hwnd != owner_handle {
                    return None;
                }
                Some((hwnd, generation))
            });
            let _ = send.send(result);
        })
        .is_err()
    {
        return Ok("txt_owner_refused".into());
    }
    // The modal pumps messages on the owning thread. This caller holds no
    // lifecycle or catalogue mutex while waiting for the callback.
    let reason =
        tauri::async_runtime::spawn_blocking(move || receive.recv().unwrap_or("txt_owner_refused"))
            .await
            .unwrap_or("txt_owner_refused");
    Ok(reason.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_invitation_only_native_acceptance_reaches_next_stage() {
        assert!(!TXT_COMMAND_ALLOWED);
        use std::cell::Cell;
        let ready = || {
            let state = TxtOwnerState::default();
            let url = Url::parse("http://tauri.localhost/").unwrap();
            page_load(&state, "main", false, &url);
            page_load(&state, "main", true, &url);
            state
        };
        let calls = Cell::new(0);
        let next = |_| calls.set(calls.get() + 1);
        for (accepted, label, trusted) in [
            (false, "main", true),
            (true, "secondary", true),
            (true, "main", false),
        ] {
            let state = ready();
            let offer = state.reserve_offer().unwrap();
            assert!(after_native_invitation(offer, accepted, label, trusted, next).is_none());
        }
        let state = ready();
        let offer = state.reserve_offer().unwrap();
        close(&state, "main");
        assert!(after_native_invitation(offer, true, "main", true, next).is_none());
        assert_eq!(calls.get(), 0);
        let state = ready();
        let offer = state.reserve_offer().unwrap();
        assert!(after_native_invitation(offer, true, "main", true, next).is_some());
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn dropping_the_invocation_invalidates_a_queued_callback() {
        let live = Arc::new(AtomicBool::new(true));
        let invocation = Invocation(Arc::clone(&live));
        assert!(live.load(Ordering::Acquire));
        drop(invocation);
        assert!(!live.load(Ordering::Acquire));
    }
    #[test]
    fn packaged_main_document_only_and_initial_lifecycle() {
        let local = Url::parse("http://tauri.localhost/index.html#/explorateur").unwrap();
        assert!(!TXT_COMMAND_ALLOWED);
        assert!(trusted_document("main", &local));
        for (label, url) in [
            ("secondary", local.as_str()),
            ("main", "https://tauri.localhost/"),
            ("main", "http://tauri.localhost:1420/"),
            ("main", "http://tauri.localhost/other"),
            ("main", "http://tauri.localhost/?param=1"),
            ("main", "http://user@tauri.localhost/"),
        ] {
            assert!(!trusted_document(label, &Url::parse(url).unwrap()));
        }
        let state = TxtOwnerState::default();
        page_load(&state, "main", false, &local);
        page_load(&state, "main", true, &local);
        let lease = state.begin("main", true).unwrap();
        assert!(lease.current("main", true).is_some());
        close(&state, "secondary");
        assert!(lease.current("main", true).is_some());
        page_load(&state, "main", false, &local);
        page_load(&state, "main", true, &local);
        assert!(lease.current("main", true).is_none());
        assert!(state.begin("main", true).is_none());
    }
}
