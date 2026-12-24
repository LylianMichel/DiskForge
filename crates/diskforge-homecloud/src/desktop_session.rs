//! Native-only volatile state for a future desktop integration. Not IPC.
use crate::explorer_bridge::{ExplorerError, ExplorerPage, HomeCloudExplorer};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionStatus {
    Disconnected,
    Authenticated,
    ReadOnly,
    Offline,
    ReauthenticationRequired,
    TrustRefused,
    RequestRefused,
    UnconfirmedLogout,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub status: SessionStatus,
    pub page: Option<ExplorerPage>,
}
/// Owns the client session, never returns it to a renderer, never persists.
pub struct DesktopSession {
    explorer: Option<HomeCloudExplorer>,
    view: SessionView,
}
impl Default for DesktopSession {
    fn default() -> Self {
        Self {
            explorer: None,
            view: SessionView {
                status: SessionStatus::Disconnected,
                page: None,
            },
        }
    }
}
impl DesktopSession {
    /// Trusted Rust only; no secret/endpoint arguments or renderer grant.
    pub fn from_authenticated(explorer: HomeCloudExplorer) -> Result<Self, ExplorerError> {
        if !explorer.has_session() {
            return Err(ExplorerError::Disconnected);
        }
        Ok(Self {
            explorer: Some(explorer),
            view: SessionView {
                status: SessionStatus::Authenticated,
                page: None,
            },
        })
    }

    pub fn view(&self) -> &SessionView {
        &self.view
    }

    /// The native host may retain the session after a read only when the
    /// existing transport still owns a bearer. Neither this boolean nor
    /// SessionView is a new authentication grant.
    pub fn has_session(&self) -> bool {
        self.explorer.as_ref().is_some_and(|e| e.has_session())
    }

    fn failure(&mut self, error: ExplorerError) {
        let session = self.explorer.as_ref().is_some_and(|e| e.has_session());
        self.view = SessionView {
            status: match error {
                ExplorerError::Offline => SessionStatus::Offline,
                ExplorerError::Trust => SessionStatus::TrustRefused,
                ExplorerError::Disconnected => SessionStatus::Disconnected,
                ExplorerError::Refused if !session => SessionStatus::ReauthenticationRequired,
                _ if !session => SessionStatus::ReauthenticationRequired,
                _ => SessionStatus::RequestRefused,
            },
            page: None,
        };
        if !session {
            self.explorer = None;
        }
    }

    fn publish(&mut self, page: ExplorerPage) {
        self.view = SessionView {
            status: SessionStatus::ReadOnly,
            page: Some(page),
        };
    }

    /// Clear the previous projection *before* awaits; cancel/error cannot
    /// leave old results visible as the current snapshot.
    fn begin_read(&mut self) -> bool {
        self.view.page = None;
        if self.explorer.is_none() {
            // Preserve a specific offline/refused/log-out status so callers
            // cannot imply reconnection without an explicit new session.
            return false;
        }
        self.view.status = SessionStatus::Authenticated;
        true
    }

    pub async fn roots(&mut self) -> &SessionView {
        if self.begin_read() {
            let result = self.explorer.as_mut().expect("checked above").roots().await;
            match result {
                Ok(page) => self.publish(page),
                Err(error) => self.failure(error),
            }
        }
        &self.view
    }

    pub async fn open_root(&mut self, revision: &str, slot: usize) -> &SessionView {
        if self.begin_read() {
            let result = self
                .explorer
                .as_mut()
                .expect("checked above")
                .open_root(revision, slot)
                .await;
            match result {
                Ok(page) => self.publish(page),
                Err(error) => self.failure(error),
            }
        }
        &self.view
    }

    pub async fn disconnect(&mut self) -> &SessionView {
        let previous = self.explorer.take();
        // Clear immediately: cancellation cannot resurrect the view or token.
        self.view = SessionView {
            status: if previous.is_some() {
                SessionStatus::UnconfirmedLogout
            } else {
                self.view.status
            },
            page: None,
        };
        if let Some(explorer) = previous {
            if explorer.disconnect().await.is_ok() {
                self.view.status = SessionStatus::Disconnected;
            }
        }
        &self.view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusal_and_offline_cannot_create_session_or_catalogue() {
        let mut session = DesktopSession::default();
        for (error, expected) in [
            (
                ExplorerError::Refused,
                SessionStatus::ReauthenticationRequired,
            ),
            (ExplorerError::Trust, SessionStatus::TrustRefused),
            (ExplorerError::Offline, SessionStatus::Offline),
        ] {
            session.failure(error);
            assert_eq!(session.view().status, expected);
            assert!(session.view().page.is_none());
            assert!(session.explorer.is_none());
        }
    }
}
