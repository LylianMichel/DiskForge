//! Native host coordination. No IPC, IO or persisted credentials here.
//! A generation fences modal reentrancy, window replacement and late replies;
//! a reservation stays busy until its original owner returns or is dropped.
use crate::desktop_session::{SessionStatus, SessionView};
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    SelectingTrust,
    VerifyingTls,
    Prompting,
    Authenticating,
    Reading,
    Disconnecting,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    /// Opaque local observation fence, not an authentication grant.
    /// Changes before every operation and on native owner invalidation.
    pub epoch: String,
    pub phase: Phase,
    pub busy: bool,
    pub status: SessionStatus,
    /// Sticky uncertainty from a previously lost local token: a later
    /// successful login/logout cannot prove that older remote token revoked.
    pub prior_revocation_unconfirmed: bool,
    pub page: Option<crate::explorer_bridge::ExplorerPage>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostError {
    Busy,
    Refused,
    Invalidated,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Connect,
    Read,
    Disconnect,
}

struct Inner<S> {
    generation: u64,
    busy: Option<u64>,
    fences: usize,
    lease_ended: bool,
    phase: Phase,
    view: SessionView,
    session: Option<S>,
    exhausted: bool,
    prior_revocation_unconfirmed: bool,
}

impl<S> Inner<S> {
    fn lock(inner: &Mutex<Self>) -> Result<MutexGuard<'_, Self>, HostError> {
        inner.lock().map_err(|_| HostError::Unavailable)
    }

    fn next_generation(&mut self) -> Result<u64, HostError> {
        let Some(next) = self.generation.checked_add(1) else {
            self.exhausted = true;
            self.session = None;
            self.view.page = None;
            self.view.status = SessionStatus::UnconfirmedLogout;
            self.prior_revocation_unconfirmed = true;
            return Err(HostError::Unavailable);
        };
        self.generation = next;
        Ok(next)
    }

    fn projection(&self) -> HostView {
        HostView {
            epoch: format!("{:016x}", self.generation),
            phase: self.phase,
            busy: self.busy.is_some(),
            status: self.view.status,
            prior_revocation_unconfirmed: self.prior_revocation_unconfirmed,
            page: self.view.page.clone(),
        }
    }

    fn may_have_remote_session(&self) -> bool {
        self.session.is_some()
            || matches!(
                self.phase,
                Phase::Authenticating | Phase::Reading | Phase::Disconnecting
            )
            || self.view.status == SessionStatus::UnconfirmedLogout
    }

    fn clear(&mut self, uncertain: bool) {
        self.session = None;
        self.prior_revocation_unconfirmed |= uncertain;
        self.view = SessionView {
            status: if uncertain {
                SessionStatus::UnconfirmedLogout
            } else {
                SessionStatus::Disconnected
            },
            page: None,
        };
    }
}

pub struct HostSession<S> {
    inner: Arc<Mutex<Inner<S>>>,
}

impl<S> Default for HostSession<S> {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                generation: 0,
                busy: None,
                fences: 0,
                lease_ended: false,
                phase: Phase::Idle,
                view: SessionView {
                    status: SessionStatus::Disconnected,
                    page: None,
                },
                session: None,
                exhausted: false,
                prior_revocation_unconfirmed: false,
            })),
        }
    }
}

impl<S> HostSession<S> {
    pub fn snapshot(&self) -> Result<HostView, HostError> {
        let inner = Inner::lock(&self.inner)?;
        Ok(inner.projection())
    }

    /// Called only by the native owner lifecycle. Never accepts a
    /// renderer-supplied generation. A still-open native modal reserves
    /// the slot even when invalidated; otherwise it could overlap another.
    pub fn invalidate(&self) -> Result<(), HostError> {
        let mut inner = Inner::lock(&self.inner)?;
        let uncertain = inner.may_have_remote_session();
        inner.clear(uncertain);
        inner.next_generation()?;
        if inner.busy.is_none() {
            inner.phase = Phase::Idle;
        }
        Ok(())
    }

    #[cfg(test)]
    fn begin(&self, operation: Operation) -> Result<Lease<S>, HostError> {
        let epoch = self.snapshot()?.epoch;
        self.begin_observed(&epoch, operation)
    }

    /// The caller can only echo a current projection epoch. Validate it
    /// atomically with reservation; a queued request from a previous
    /// document/operation cannot touch a new authenticated session.
    pub fn begin_observed(&self, epoch: &str, operation: Operation) -> Result<Lease<S>, HostError> {
        if epoch.len() != 16
            || !epoch
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(HostError::Refused);
        }
        let expected = u64::from_str_radix(epoch, 16).map_err(|_| HostError::Refused)?;
        let mut inner = Inner::lock(&self.inner)?;
        if inner.exhausted {
            return Err(HostError::Unavailable);
        }
        if expected != inner.generation {
            return Err(HostError::Invalidated);
        }
        if inner.busy.is_some() {
            return Err(HostError::Busy);
        }
        match operation {
            Operation::Connect if inner.session.is_some() => return Err(HostError::Refused),
            Operation::Read | Operation::Disconnect if inner.session.is_none() => {
                return Err(HostError::Refused)
            }
            _ => {}
        }
        let generation = inner.next_generation()?;
        let session = inner.session.take();
        inner.busy = Some(generation);
        inner.fences = 0;
        inner.lease_ended = false;
        inner.view.page = None;
        inner.phase = match operation {
            Operation::Connect => Phase::SelectingTrust,
            Operation::Read => Phase::Reading,
            Operation::Disconnect => Phase::Disconnecting,
        };
        if operation == Operation::Disconnect {
            inner.view.status = SessionStatus::UnconfirmedLogout;
        } else if operation == Operation::Read {
            inner.view.status = SessionStatus::Authenticated;
        }
        Ok(Lease {
            inner: Arc::clone(&self.inner),
            generation,
            operation,
            session,
            finished: false,
        })
    }
}

/// A check-only capability for queued *native* UI closures. The lease
/// retains ownership of the reservation and session; fences do not alter
/// state and cannot publish or manufacture a new generation.
pub struct Fence<S> {
    inner: Arc<Mutex<Inner<S>>>,
    generation: u64,
}
impl<S> Fence<S> {
    pub fn check(&self) -> Result<(), HostError> {
        let inner = Inner::lock(&self.inner)?;
        if !inner.exhausted
            && !inner.lease_ended
            && inner.generation == self.generation
            && inner.busy == Some(self.generation)
        {
            Ok(())
        } else {
            Err(HostError::Invalidated)
        }
    }
}
impl<S> Drop for Fence<S> {
    fn drop(&mut self) {
        if let Ok(mut inner) = Inner::lock(&self.inner) {
            if inner.busy == Some(self.generation) && inner.fences > 0 {
                inner.fences -= 1;
                // A cancelled async caller cannot release a still-running
                // native callback until *that* callback drops its fence.
                if inner.fences == 0 && inner.lease_ended {
                    inner.busy = None;
                    inner.phase = Phase::Idle;
                }
            }
        }
    }
}

/// Session ownership lives in this reservation during await/modal, never
/// in a mutex guard or renderer DTO. Dropping the reservation drops the
/// native session and prevents stale projections from being published.
pub struct Lease<S> {
    inner: Arc<Mutex<Inner<S>>>,
    generation: u64,
    operation: Operation,
    session: Option<S>,
    finished: bool,
}
impl<S> Lease<S> {
    fn is_current(&self, inner: &Inner<S>) -> bool {
        !inner.exhausted
            && !inner.lease_ended
            && inner.generation == self.generation
            && inner.busy == Some(self.generation)
    }

    pub fn fence(&self) -> Result<Fence<S>, HostError> {
        let mut inner = Inner::lock(&self.inner)?;
        if !self.is_current(&inner) {
            return Err(HostError::Invalidated);
        }
        // Exactly one queued native UI callback at a time.
        if inner.fences != 0 {
            return Err(HostError::Busy);
        }
        inner.fences = 1;
        Ok(Fence {
            inner: Arc::clone(&self.inner),
            generation: self.generation,
        })
    }

    pub fn check(&self) -> Result<(), HostError> {
        let inner = Inner::lock(&self.inner)?;
        if self.is_current(&inner) {
            Ok(())
        } else {
            Err(HostError::Invalidated)
        }
    }

    pub fn phase(&self, phase: Phase) -> Result<(), HostError> {
        let mut inner = Inner::lock(&self.inner)?;
        if !self.is_current(&inner) {
            return Err(HostError::Invalidated);
        }
        if inner.fences != 0 {
            return Err(HostError::Busy);
        }
        if self.operation != Operation::Connect
            || !matches!(
                (inner.phase, phase),
                (Phase::SelectingTrust, Phase::VerifyingTls)
                    | (Phase::VerifyingTls, Phase::Prompting)
                    | (Phase::Prompting, Phase::Authenticating)
            )
        {
            return Err(HostError::Refused);
        }
        inner.phase = phase;
        Ok(())
    }

    pub fn session_mut(&mut self) -> Result<&mut S, HostError> {
        self.check()?;
        self.session.as_mut().ok_or(HostError::Refused)
    }

    /// Connect must pass all phases and publish only a genuinely
    /// authenticated native session; completion before auth is refused.
    pub fn connected(mut self, session: S, view: SessionView) -> Result<HostView, HostError> {
        if self.operation != Operation::Connect
            || view.status != SessionStatus::Authenticated
            || view.page.is_some()
        {
            return Err(HostError::Refused);
        }
        {
            let inner = Inner::lock(&self.inner)?;
            if !self.is_current(&inner) {
                return Err(HostError::Invalidated);
            }
            if inner.phase != Phase::Authenticating {
                return Err(HostError::Refused);
            }
        }
        self.session = Some(session);
        self.complete(view, true)
    }

    /// Only read-only page snapshots, or a known failure. Caller must
    /// pass retain_session=false when the transport has dropped its token.
    pub fn read_complete(
        self,
        view: SessionView,
        retain_session: bool,
    ) -> Result<HostView, HostError> {
        if self.operation != Operation::Read
            || view.page.is_some() != (view.status == SessionStatus::ReadOnly)
            || (retain_session
                != matches!(
                    view.status,
                    SessionStatus::Authenticated
                        | SessionStatus::ReadOnly
                        | SessionStatus::RequestRefused
                ))
            || matches!(view.status, SessionStatus::UnconfirmedLogout)
        {
            return Err(HostError::Refused);
        }
        self.complete(view, retain_session)
    }

    pub fn disconnected(self, view: SessionView) -> Result<HostView, HostError> {
        if self.operation != Operation::Disconnect
            || !matches!(
                view.status,
                SessionStatus::Disconnected | SessionStatus::UnconfirmedLogout
            )
            || view.page.is_some()
        {
            return Err(HostError::Refused);
        }
        self.complete(view, false)
    }

    pub fn connect_failed(self, status: SessionStatus) -> Result<HostView, HostError> {
        if self.operation != Operation::Connect
            || !matches!(
                status,
                SessionStatus::Disconnected
                    | SessionStatus::Offline
                    | SessionStatus::TrustRefused
                    | SessionStatus::ReauthenticationRequired
                    | SessionStatus::RequestRefused
                    | SessionStatus::UnconfirmedLogout
            )
        {
            return Err(HostError::Refused);
        }
        // Once login was sent, lost/cancelled responses cannot imply a
        // remote revoke; preserve an explicit uncertain status instead.
        {
            let inner = Inner::lock(&self.inner)?;
            if !self.is_current(&inner) {
                return Err(HostError::Invalidated);
            }
            if inner.phase == Phase::Authenticating && status != SessionStatus::UnconfirmedLogout {
                return Err(HostError::Refused);
            }
        }
        self.complete(SessionView { status, page: None }, false)
    }

    fn complete(mut self, view: SessionView, retain_session: bool) -> Result<HostView, HostError> {
        let mut inner = Inner::lock(&self.inner)?;
        if !self.is_current(&inner) {
            return Err(HostError::Invalidated);
        }
        if inner.fences != 0 {
            return Err(HostError::Busy);
        }
        if retain_session && self.session.is_none() {
            return Err(HostError::Refused);
        }
        inner.session = if retain_session {
            self.session.take()
        } else {
            None
        };
        // A read can discard its bearer on transport or permission failure,
        // but that is not evidence that the remote session was revoked.
        inner.prior_revocation_unconfirmed |= view.status == SessionStatus::UnconfirmedLogout
            || (self.operation == Operation::Read && !retain_session);
        inner.view = view;
        inner.phase = Phase::Idle;
        inner.busy = None;
        self.finished = true;
        Ok(inner.projection())
    }
}
impl<S> Drop for Lease<S> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if let Ok(mut inner) = Inner::lock(&self.inner) {
            if inner.busy == Some(self.generation) {
                if self.is_current(&inner) {
                    let uncertain = inner.may_have_remote_session() || self.session.is_some();
                    inner.clear(uncertain);
                }
                // Do not release a newer reservation, nor a queued or
                // running native modal after its async caller disappeared.
                inner.lease_ended = true;
                if inner.fences == 0 {
                    inner.busy = None;
                    inner.phase = Phase::Idle;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fake(Arc<AtomicUsize>);
    impl Drop for Fake {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn view(status: SessionStatus) -> SessionView {
        SessionView { status, page: None }
    }
    fn connect(host: &HostSession<Fake>, drops: &Arc<AtomicUsize>) {
        let lease = host.begin(Operation::Connect).unwrap();
        lease.phase(Phase::VerifyingTls).unwrap();
        lease.phase(Phase::Prompting).unwrap();
        lease.phase(Phase::Authenticating).unwrap();
        lease
            .connected(Fake(Arc::clone(drops)), view(SessionStatus::Authenticated))
            .unwrap();
    }
    #[test]
    fn old_document_or_operation_epoch_cannot_access_new_session() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        let first = host.snapshot().unwrap().epoch;
        connect(&host, &drops);
        let connected = host.snapshot().unwrap().epoch;
        assert_ne!(first, connected);
        assert!(matches!(
            host.begin_observed(&first, Operation::Read),
            Err(HostError::Invalidated)
        ));
        host.invalidate().unwrap();
        connect(&host, &drops);
        assert!(matches!(
            host.begin_observed(&connected, Operation::Read),
            Err(HostError::Invalidated)
        ));
        assert!(matches!(
            host.begin_observed(&connected, Operation::Disconnect),
            Err(HostError::Invalidated)
        ));
        assert!(matches!(
            host.begin_observed("bad", Operation::Read),
            Err(HostError::Refused)
        ));
        let current = host.snapshot().unwrap().epoch;
        let lease = host.begin_observed(&current, Operation::Read).unwrap();
        assert_ne!(host.snapshot().unwrap().epoch, current);
        drop(lease);
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn one_operation_busy_and_stale_modal_does_not_resurrect() {
        let host = HostSession::<Fake>::default();
        let lease = host.begin(Operation::Connect).unwrap();
        assert!(matches!(
            host.begin(Operation::Connect),
            Err(HostError::Busy)
        ));
        host.invalidate().unwrap();
        assert_eq!(lease.check(), Err(HostError::Invalidated));
        assert!(host.snapshot().unwrap().busy);
        assert!(matches!(
            host.begin(Operation::Connect),
            Err(HostError::Busy)
        ));
        drop(lease);
        assert!(!host.snapshot().unwrap().busy);
        assert_eq!(host.snapshot().unwrap().status, SessionStatus::Disconnected);
    }
    #[test]
    fn skipped_trust_and_login_stages_refused() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        let lease = host.begin(Operation::Connect).unwrap();
        assert_eq!(lease.phase(Phase::Authenticating), Err(HostError::Refused));
        assert_eq!(
            lease.connected(Fake(drops.clone()), view(SessionStatus::Authenticated)),
            Err(HostError::Refused)
        );
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert_eq!(host.snapshot().unwrap().status, SessionStatus::Disconnected);
    }
    #[test]
    fn late_success_drops_session_and_reports_uncertain() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        let lease = host.begin(Operation::Connect).unwrap();
        lease.phase(Phase::VerifyingTls).unwrap();
        lease.phase(Phase::Prompting).unwrap();
        lease.phase(Phase::Authenticating).unwrap();
        host.invalidate().unwrap();
        assert_eq!(
            lease.connected(Fake(drops.clone()), view(SessionStatus::Authenticated)),
            Err(HostError::Invalidated)
        );
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert_eq!(
            host.snapshot().unwrap().status,
            SessionStatus::UnconfirmedLogout
        );
        assert!(host.snapshot().unwrap().page.is_none());
    }
    #[test]
    fn aborted_read_discards_native_session_and_never_queues() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        connect(&host, &drops);
        let mut lease = host.begin(Operation::Read).unwrap();
        lease.session_mut().unwrap();
        assert!(host.snapshot().unwrap().page.is_none());
        assert!(matches!(
            host.begin(Operation::Disconnect),
            Err(HostError::Busy)
        ));
        drop(lease);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert_eq!(
            host.snapshot().unwrap().status,
            SessionStatus::UnconfirmedLogout
        );
        assert!(matches!(
            host.begin(Operation::Read),
            Err(HostError::Refused)
        ));
    }
    #[test]
    fn a_previous_page_is_cleared_before_read_and_late_page_rejected() {
        use crate::explorer_bridge::{ExplorerAccess, ExplorerPage, ExplorerSource};
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        connect(&host, &drops);
        let fixture = SessionView {
            status: SessionStatus::ReadOnly,
            page: Some(ExplorerPage {
                revision: "0".repeat(32),
                source: ExplorerSource::HomeCloudLoopback,
                access: ExplorerAccess::ReadOnly,
                folder_label: None,
                entries: Vec::new(),
            }),
        };
        host.begin(Operation::Read)
            .unwrap()
            .read_complete(fixture.clone(), true)
            .unwrap();
        assert_eq!(host.snapshot().unwrap().page, fixture.page);
        let late = host.begin(Operation::Read).unwrap();
        let pending = host.snapshot().unwrap();
        assert_eq!(pending.status, SessionStatus::Authenticated);
        assert!(pending.page.is_none());
        host.invalidate().unwrap();
        assert_eq!(
            late.read_complete(fixture, true),
            Err(HostError::Invalidated)
        );
        assert!(host.snapshot().unwrap().page.is_none());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn confirmed_logout_only_when_transport_returns_disconnected() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        connect(&host, &drops);
        let lease = host.begin(Operation::Disconnect).unwrap();
        assert_eq!(
            host.snapshot().unwrap().status,
            SessionStatus::UnconfirmedLogout
        );
        lease
            .disconnected(view(SessionStatus::Disconnected))
            .unwrap();
        assert_eq!(host.snapshot().unwrap().status, SessionStatus::Disconnected);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }
    #[test]
    fn a_new_session_cannot_claim_prior_lost_token_revoked() {
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        connect(&host, &drops);
        host.invalidate().unwrap();
        assert!(host.snapshot().unwrap().prior_revocation_unconfirmed);
        connect(&host, &drops);
        let lease = host.begin(Operation::Disconnect).unwrap();
        lease
            .disconnected(view(SessionStatus::Disconnected))
            .unwrap();
        let final_view = host.snapshot().unwrap();
        assert_eq!(final_view.status, SessionStatus::Disconnected);
        assert!(final_view.prior_revocation_unconfirmed);
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn lost_read_session_keeps_prior_revocation_uncertainty() {
        for status in [
            SessionStatus::Offline,
            SessionStatus::TrustRefused,
            SessionStatus::ReauthenticationRequired,
            SessionStatus::Disconnected,
        ] {
            let host = HostSession::<Fake>::default();
            let drops = Arc::new(AtomicUsize::new(0));
            connect(&host, &drops);
            assert!(!host.snapshot().unwrap().prior_revocation_unconfirmed);
            let failure = host
                .begin(Operation::Read)
                .unwrap()
                .read_complete(view(status), false)
                .unwrap();
            assert_eq!(failure.status, status);
            assert!(failure.page.is_none());
            assert!(failure.prior_revocation_unconfirmed);
            assert_eq!(drops.load(Ordering::SeqCst), 1);
            assert!(matches!(
                host.begin(Operation::Read),
                Err(HostError::Refused)
            ));
            connect(&host, &drops);
            host.begin(Operation::Disconnect)
                .unwrap()
                .disconnected(view(SessionStatus::Disconnected))
                .unwrap();
            let final_view = host.snapshot().unwrap();
            assert_eq!(final_view.status, SessionStatus::Disconnected);
            assert!(final_view.prior_revocation_unconfirmed);
            assert_eq!(drops.load(Ordering::SeqCst), 2);
        }

        // A refusal that retains the native session does not lose a bearer.
        let host = HostSession::<Fake>::default();
        let drops = Arc::new(AtomicUsize::new(0));
        connect(&host, &drops);
        let refused = host
            .begin(Operation::Read)
            .unwrap()
            .read_complete(view(SessionStatus::RequestRefused), true)
            .unwrap();
        assert_eq!(refused.status, SessionStatus::RequestRefused);
        assert!(refused.page.is_none());
        assert!(!refused.prior_revocation_unconfirmed);
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        host.begin(Operation::Disconnect)
            .unwrap()
            .disconnected(view(SessionStatus::Disconnected))
            .unwrap();
        assert!(!host.snapshot().unwrap().prior_revocation_unconfirmed);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn queued_native_ui_fence_is_invalid_after_lifecycle_or_completion() {
        let host = HostSession::<Fake>::default();
        let lease = host.begin(Operation::Connect).unwrap();
        let fence = lease.fence().unwrap();
        assert_eq!(fence.check(), Ok(()));
        host.invalidate().unwrap();
        assert_eq!(fence.check(), Err(HostError::Invalidated));
        drop(lease);
        assert!(matches!(
            host.begin(Operation::Connect),
            Err(HostError::Busy)
        ));
        assert_eq!(fence.check(), Err(HostError::Invalidated));
        drop(fence);
        let second = host.begin(Operation::Connect).unwrap();
        let current = second.fence().unwrap();
        assert!(matches!(second.fence(), Err(HostError::Busy)));
        assert_eq!(second.phase(Phase::VerifyingTls), Err(HostError::Busy));
        drop(current);
        second.connect_failed(SessionStatus::Disconnected).unwrap();
        assert!(!host.snapshot().unwrap().busy);
    }

    #[test]
    fn failed_trust_never_exposes_native_session() {
        let host = HostSession::<Fake>::default();
        host.begin(Operation::Connect)
            .unwrap()
            .connect_failed(SessionStatus::TrustRefused)
            .unwrap();
        assert_eq!(host.snapshot().unwrap().status, SessionStatus::TrustRefused);
        assert!(matches!(
            host.begin(Operation::Read),
            Err(HostError::Refused)
        ));
    }
}
