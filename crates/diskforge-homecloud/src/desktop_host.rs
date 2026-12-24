//! Candidate native host adapter. It is not registered, started or wired
//! to Tauri. A future host must authenticate the owning native window
//! for every command and invalidate this state on close/reload/navigation.
use crate::{
    desktop_session::DesktopSession,
    host_session::{HostError, HostSession, HostView, Operation},
};

#[derive(Default)]
pub struct DesktopHost {
    state: HostSession<DesktopSession>,
}
impl DesktopHost {
    pub fn snapshot(&self) -> Result<HostView, HostError> {
        self.state.snapshot()
    }
    pub fn invalidate_native_owner(&self) -> Result<(), HostError> {
        self.state.invalidate()
    }

    pub async fn list_roots(&self, epoch: &str) -> Result<HostView, HostError> {
        let mut lease = self.state.begin_observed(epoch, Operation::Read)?;
        let session = lease.session_mut()?;
        let view = session.roots().await.clone();
        let has_session = session.has_session();
        lease.read_complete(view, has_session)
    }
    pub async fn open_root(
        &self,
        epoch: &str,
        revision: &str,
        slot: u16,
    ) -> Result<HostView, HostError> {
        // Only a current opaque 128-bit revision and bounded display slot.
        // No remote IDs, path, address or credential arguments.
        if !valid_selection(revision, slot) {
            return Err(HostError::Refused);
        }
        let mut lease = self.state.begin_observed(epoch, Operation::Read)?;
        let session = lease.session_mut()?;
        let view = session.open_root(revision, slot as usize).await.clone();
        let has_session = session.has_session();
        lease.read_complete(view, has_session)
    }
    pub async fn disconnect(&self, epoch: &str) -> Result<HostView, HostError> {
        let mut lease = self.state.begin_observed(epoch, Operation::Disconnect)?;
        let view = lease.session_mut()?.disconnect().await.clone();
        lease.disconnected(view)
    }
}

fn valid_selection(revision: &str, slot: u16) -> bool {
    slot < 128
        && revision.len() == 32
        && revision
            .bytes()
            .all(|value| value.is_ascii_digit() || (b'a'..=b'f').contains(&value))
}

#[cfg(all(windows, feature = "native-windows-login"))]
mod native {
    use super::*;
    use crate::{
        desktop_session::SessionStatus,
        explorer_bridge::ExplorerError,
        host_session::{Fence, Phase},
        windows_login::{ConfirmedTarget, NativeLoginError, PromptedLogin, VerifiedTarget},
    };
    use std::future::Future;

    /// Trusted Rust host only. The dispatcher must send these closures
    /// onto the native main window owning thread, acquire/revalidate HWND
    /// within their execution, call the native prompts there, and drop the
    /// fence *before* handing each result back through a oneshot. A check
    /// fence travels with the native callback so cancellation cannot permit
    /// overlapping dialogs. The user must independently supply the CA and
    /// expected fingerprint via native selection; no WebView fallback.
    /// No implementation is registered by this crate.
    pub trait NativeDialogs: Sync {
        fn select_and_confirm(
            &self,
            fence: Fence<DesktopSession>,
        ) -> impl Future<Output = Result<ConfirmedTarget, NativeLoginError>> + Send;
        fn prompt_verified(
            &self,
            verified: VerifiedTarget,
            fence: Fence<DesktopSession>,
        ) -> impl Future<Output = Result<PromptedLogin, NativeLoginError>> + Send;
    }

    fn failure(error: NativeLoginError) -> SessionStatus {
        match error {
            NativeLoginError::Cancelled => SessionStatus::Disconnected,
            NativeLoginError::Refused | NativeLoginError::Unavailable => {
                SessionStatus::RequestRefused
            }
            NativeLoginError::Trust => SessionStatus::TrustRefused,
        }
    }

    impl DesktopHost {
        /// Invoked only after an explicit user action in a trusted host.
        /// Not started on startup, tab navigation, reload or by this crate.
        pub async fn connect<D: NativeDialogs>(
            &self,
            epoch: &str,
            dialogs: &D,
        ) -> Result<HostView, HostError> {
            let lease = self.state.begin_observed(epoch, Operation::Connect)?;
            let confirmed = match dialogs.select_and_confirm(lease.fence()?).await {
                Ok(confirmed) => confirmed,
                Err(error) => {
                    return lease.connect_failed(failure(error));
                }
            };
            lease.phase(Phase::VerifyingTls)?;
            let verified = match confirmed.verify().await {
                Ok(verified) => verified,
                Err(error) => {
                    return lease.connect_failed(match error {
                        ExplorerError::Trust => SessionStatus::TrustRefused,
                        ExplorerError::Offline => SessionStatus::Offline,
                        _ => SessionStatus::RequestRefused,
                    });
                }
            };
            lease.phase(Phase::Prompting)?;
            let login = match dialogs.prompt_verified(verified, lease.fence()?).await {
                Ok(login) => login,
                Err(error) => {
                    return lease.connect_failed(failure(error));
                }
            };
            lease.phase(Phase::Authenticating)?;
            let session = match login.authenticate().await {
                Ok(session) => session,
                // A failed/lost response may have created a remote session;
                // never claim logged out in that case.
                Err(_) => {
                    return lease.connect_failed(SessionStatus::UnconfirmedLogout);
                }
            };
            let view = session.view().clone();
            lease.connected(session, view)
        }
    }
}

#[cfg(all(windows, feature = "native-windows-login"))]
pub use native::NativeDialogs;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop_session::SessionStatus;
    #[tokio::test]
    async fn disconnected_adapter_refuses_all_requests_without_transport() {
        let host = DesktopHost::default();
        assert_eq!(host.snapshot().unwrap().status, SessionStatus::Disconnected);
        let epoch = host.snapshot().unwrap().epoch;
        assert!(matches!(
            host.list_roots(&epoch).await,
            Err(HostError::Refused)
        ));
        assert!(matches!(
            host.open_root(&epoch, &"0".repeat(32), 0).await,
            Err(HostError::Refused)
        ));
        assert!(matches!(
            host.disconnect(&epoch).await,
            Err(HostError::Refused)
        ));
        host.invalidate_native_owner().unwrap();
        assert!(host.snapshot().unwrap().page.is_none());
        assert_eq!(host.list_roots(&epoch).await, Err(HostError::Invalidated));
        assert_eq!(host.disconnect(&epoch).await, Err(HostError::Invalidated));
        assert_eq!(
            host.open_root(&epoch, &"0".repeat(32), 0).await,
            Err(HostError::Invalidated)
        );
        let serialized = serde_json::to_value(host.snapshot().unwrap()).unwrap();
        let fields = serialized.as_object().unwrap();
        assert_eq!(fields.len(), 6);
        for key in [
            "epoch",
            "phase",
            "busy",
            "status",
            "page",
            "priorRevocationUnconfirmed",
        ] {
            assert!(fields.contains_key(key));
        }
    }
    #[test]
    fn only_lowercase_hex_revision_and_bounded_slot_are_valid() {
        assert!(valid_selection(&"ab12".repeat(8), 127));
        for value in [
            "",
            "/",
            "https://127.0.0.1",
            "C:\\folder",
            &"G".repeat(32),
            &"A".repeat(32),
            &"0".repeat(33),
        ] {
            assert!(!valid_selection(value, 0));
        }
        assert!(!valid_selection(&"0".repeat(32), 128));
    }
}
