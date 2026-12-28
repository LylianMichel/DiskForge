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
use tauri::{State, Url, WebviewWindow};

// Keep closed until the exact Tauri/WebView2 callback ordering and owner
// identity are exercised with a dedicated interactive QA authorization.
pub(crate) const TXT_COMMAND_ALLOWED: bool = false;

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
    lease: owner::TxtOwnerLease,
    choices: diskforge_native::fileforge_live::NativeTxtChoices,
}
pub(crate) struct NativeTxtOwnerSelection {
    window: WebviewWindow,
    lease: owner::TxtOwnerLease,
    selection: NativeTxtSelection,
}

fn current_choice_owner(window: &WebviewWindow, lease: &owner::TxtOwnerLease) -> Option<u64> {
    let url = window.url().ok()?;
    let hwnd = window.hwnd().ok()?;
    if !NativeFileForgeState::txt_owner_window_current(hwnd.0 as usize) {
        return None;
    }
    lease.current(window.label(), trusted_document(window.label(), &url))
}

pub(crate) fn begin_native_txt_choice(
    window: WebviewWindow,
    catalogue: &NativeFileForgeState,
    owner: &TxtOwnerState,
) -> Result<NativeTxtOwnerChoices, String> {
    if !TXT_COMMAND_ALLOWED {
        return Err("txt_consent_unavailable".into());
    }
    let url = window.url().map_err(|_| "txt_owner_refused")?;
    let lease = owner
        .begin(window.label(), trusted_document(window.label(), &url))
        .ok_or("txt_owner_refused")?;
    current_choice_owner(&window, &lease).ok_or("txt_owner_refused")?;
    let choices = catalogue.observed_txt_choices()?;
    current_choice_owner(&window, &lease).ok_or("txt_owner_refused")?;
    Ok(NativeTxtOwnerChoices {
        window,
        lease,
        choices,
    })
}

impl NativeTxtOwnerChoices {
    pub(crate) fn labels(&self) -> impl Iterator<Item = (&str, u64)> {
        self.choices.labels()
    }

    pub(crate) fn select(
        self,
        catalogue: &NativeFileForgeState,
        index: usize,
    ) -> Result<NativeTxtOwnerSelection, String> {
        current_choice_owner(&self.window, &self.lease).ok_or("txt_owner_refused")?;
        let selection = catalogue.select_observed_txt(self.choices, index)?;
        current_choice_owner(&self.window, &self.lease).ok_or("txt_owner_refused")?;
        Ok(NativeTxtOwnerSelection {
            window: self.window,
            lease: self.lease,
            selection,
        })
    }
}

pub(crate) async fn fileforge_confirm_txt_source(
    chosen: NativeTxtOwnerSelection,
    catalogue: State<'_, NativeFileForgeState>,
) -> Result<String, String> {
    if !TXT_COMMAND_ALLOWED {
        return Ok("txt_consent_unavailable".into());
    }
    let NativeTxtOwnerSelection {
        window,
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
    let catalogue = catalogue.inner().clone();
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
                let hwnd = callback_window.hwnd().ok()?;
                Some((hwnd.0 as usize, generation))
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
