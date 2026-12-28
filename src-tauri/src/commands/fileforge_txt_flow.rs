//! Shared owner-thread invitation sequencing. This module has no catalogue,
//! selected source, content, reader, or launch interface. The surrounding
//! product entry point remains independently guarded.
use super::owner::{self, TxtOwnerState};
use diskforge_native::fileforge_live::NativeFileForgeState;
use tauri::{AppHandle, Manager, Url, WebviewWindow};

pub(super) fn trusted_document(label: &str, url: &Url) -> bool {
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

pub(super) fn current_choice_owner(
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

// The menu ID is only a signal. Only the owning window's independently
// accepted native invitation can reach the opaque-lease continuation.
fn queue_with_native_invite(
    app: &AppHandle,
    invite: fn(usize) -> bool,
    accepted_next: impl FnOnce(WebviewWindow, owner::TxtOwnerLease, usize) + Send + 'static,
) {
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
        let approved = invite(hwnd);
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
                accepted_next(callback_window.clone(), lease, hwnd)
            });
    });
}

// The production path cannot supply a fabricated invitation result.
pub(super) fn queue_native_invitation(
    app: &AppHandle,
    accepted_next: impl FnOnce(WebviewWindow, owner::TxtOwnerLease, usize) + Send + 'static,
) {
    queue_with_native_invite(
        app,
        NativeFileForgeState::invite_txt_choice_on_owner_thread,
        accepted_next,
    );
}

// A separate test target can exercise a harmless native fixture invitation.
// This entry point does not exist in product builds; it must never be exposed
// through a feature, an IPC command, or a runtime setting.
#[cfg(test)]
#[allow(dead_code)]
pub(super) fn queue_native_invitation_for_test(
    app: &AppHandle,
    invite: fn(usize) -> bool,
    accepted_next: impl FnOnce(WebviewWindow, owner::TxtOwnerLease, usize) + Send + 'static,
) {
    queue_with_native_invite(app, invite, accepted_next);
}

#[cfg(test)]
pub(super) fn after_native_invitation_for_test<T>(
    offer: owner::TxtOwnerOffer,
    accepted: bool,
    label: &str,
    trusted: bool,
    next: impl FnOnce(owner::TxtOwnerLease) -> T,
) -> Option<T> {
    after_native_invitation(offer, accepted, label, trusted, next)
}
