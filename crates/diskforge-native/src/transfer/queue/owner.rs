//! Native owner of the queued picker/dispatch lifecycle. The webview's epoch
//! and observation are stale-action fences, NOT credentials or file authority.
//! No paths or native confirmation values are accepted from the renderer.
use super::{NativeCopyQueue, QueueId, QueuePhase, QueueSnapshot};
use crate::transfer::{NativeTransferState, PreparedTransfer};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

const STALE: &str = "Observation de file expirée ; actualisez la file de copies.";
const BUSY: &str = "Une sélection ou une commande de file est déjà en cours.";
const UNAVAILABLE: &str = "File de copies native indisponible.";

#[derive(Clone, Debug, Serialize)]
pub struct QueueView {
    pub epoch: u64,
    pub revision: u64,
    pub rows: Vec<QueueSnapshot>,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Pick,
    Dispatch(u64),
    Cancel(u64),
}
struct Inner {
    ready: bool,
    // Never wrap/reuse a fence, even after shutdown or page reload.
    epoch: u64,
    revision: u64,
    observed: Vec<QueueSnapshot>,
    queue: Option<NativeCopyQueue>,
}
impl Inner {
    fn invalidate(&mut self, ready: bool) {
        self.ready = false;
        self.observed.clear();
        if let Some(queue) = self.queue.as_mut() {
            queue.revoke_pending();
        }
        if let Some(next) = self.epoch.checked_add(1).filter(|n| *n <= crate::JS_MAX) {
            self.epoch = next;
            self.revision = 0;
            self.ready = ready;
        }
        // If a lease owns the queue, it will revoke its pending plans before
        // returning it. No operation can subsequently use the previous epoch.
    }
    fn check(&self, trusted: bool, epoch: u64) -> Result<(), String> {
        if !trusted || !self.ready || epoch != self.epoch {
            return Err(STALE.into());
        }
        Ok(())
    }
    fn next_revision(&mut self) -> Result<u64, String> {
        self.observed.clear();
        self.revision = self
            .revision
            .checked_add(1)
            .filter(|n| *n <= crate::JS_MAX)
            .ok_or(UNAVAILABLE)?;
        Ok(self.revision)
    }
    fn view(&mut self) -> Result<QueueView, String> {
        let revision = self.next_revision()?;
        let rows = self.queue.as_mut().ok_or(BUSY)?.snapshots()?;
        self.observed = rows.clone();
        Ok(QueueView {
            epoch: self.epoch,
            revision,
            rows,
        })
    }
}

/// Must be constructed with the exact transfer state managed by Tauri. A
/// separate lease serializes the whole native dialogue transaction without
/// holding the lifecycle mutex during a modal or blocking the page-load hook.
#[derive(Clone)]
pub struct QueueOwner(Arc<Mutex<Inner>>);
impl QueueOwner {
    pub fn new(state: NativeTransferState) -> Self {
        Self(Arc::new(Mutex::new(Inner {
            ready: false,
            epoch: 0,
            revision: 0,
            observed: vec![],
            queue: Some(NativeCopyQueue::new(state)),
        })))
    }
    fn lock(&self) -> Result<MutexGuard<'_, Inner>, String> {
        self.0.lock().map_err(|_| UNAVAILABLE.into())
    }
    pub fn page_load(&self, label: &str, finished: bool, trusted: bool) {
        if label == "main" {
            if let Ok(mut inner) = self.lock() {
                inner.invalidate(finished && trusted);
            }
        }
    }
    pub fn close(&self, label: &str) {
        if label == "main" {
            if let Ok(mut inner) = self.lock() {
                inner.invalidate(false);
            }
        }
    }
    pub fn snapshot(&self, trusted: bool) -> Result<QueueView, String> {
        let mut inner = self.lock()?;
        inner.check(trusted, inner.epoch)?;
        if inner.queue.is_none() {
            return Err(BUSY.into());
        }
        inner.view()
    }
    /// Observe first and act only once on that exact document observation.
    /// Validate control ids against the *current* native list as well. A
    /// stale head never dispatches its successor after expiry or cancellation.
    pub fn begin(
        &self,
        trusted: bool,
        epoch: u64,
        revision: u64,
        action: Action,
    ) -> Result<QueueLease, String> {
        let mut inner = self.lock()?;
        inner.check(trusted, epoch)?;
        if inner.queue.is_none() {
            return Err(BUSY.into());
        }
        if revision == 0 || revision != inner.revision {
            return Err(STALE.into());
        }
        let observed = std::mem::take(&mut inner.observed);
        inner.next_revision()?;
        let fresh = inner.queue.as_mut().expect("queue present").snapshots()?;
        if !observed
            .iter()
            .map(|r| (r.id, r.phase))
            .eq(fresh.iter().map(|r| (r.id, r.phase)))
        {
            return Err(STALE.into());
        }
        let id = match action {
            Action::Pick => {
                if fresh
                    .iter()
                    .filter(|row| row.phase == QueuePhase::WaitingForConfirmation)
                    .count()
                    >= super::MAX_PENDING
                {
                    return Err("File de copies pleine.".into());
                }
                None
            }
            Action::Dispatch(id) => {
                if fresh
                    .iter()
                    .any(|r| matches!(r.phase, QueuePhase::Running | QueuePhase::CancelRequested))
                {
                    return Err(BUSY.into());
                }
                let head = fresh
                    .iter()
                    .find(|r| r.phase == QueuePhase::WaitingForConfirmation)
                    .ok_or(STALE)?;
                if id != head.id.get() {
                    return Err(STALE.into());
                }
                Some(head.id)
            }
            Action::Cancel(id) => Some(
                fresh
                    .iter()
                    .find(|r| {
                        r.id.get() == id
                            && matches!(
                                r.phase,
                                QueuePhase::WaitingForConfirmation | QueuePhase::Running
                            )
                    })
                    .ok_or(STALE)?
                    .id,
            ),
        };
        Ok(QueueLease {
            owner: self.clone(),
            epoch,
            action,
            id,
            queue: inner.queue.take(),
        })
    }
}

/// The native caller owns a single-use lease. Drop always returns the same
/// queue, including active observation, but drops pending caps if revoked.
/// No renderer argument can manufacture this lease or a PreparedTransfer.
pub struct QueueLease {
    owner: QueueOwner,
    epoch: u64,
    action: Action,
    id: Option<QueueId>,
    queue: Option<NativeCopyQueue>,
}
impl QueueLease {
    pub fn check(&self, trusted: bool) -> Result<(), String> {
        self.owner.lock()?.check(trusted, self.epoch)
    }
    pub fn enqueue(mut self, plan: PreparedTransfer, trusted: bool) -> Result<QueueView, String> {
        if self.action != Action::Pick {
            return Err(STALE.into());
        }
        {
            let guard = self.owner.lock()?;
            guard.check(trusted, self.epoch)?;
            self.queue
                .as_mut()
                .ok_or(UNAVAILABLE)?
                .enqueue_selected_copy(plan)?;
        }
        self.finish(trusted)
    }
    pub fn dispatch(
        mut self,
        journal: &Path,
        trusted_before: bool,
        confirm: impl FnOnce(&str) -> bool,
        trusted_after: impl FnOnce() -> bool,
    ) -> Result<QueueView, String> {
        if !matches!(self.action, Action::Dispatch(_)) {
            return Err(STALE.into());
        }
        self.check(trusted_before)?;
        let queue = self.queue.as_mut().ok_or(UNAVAILABLE)?;
        // Time may have passed since checkout. Never start the next job if
        // the intended head expired before the actual selection operation.
        if queue
            .snapshots()?
            .iter()
            .find(|r| r.phase == QueuePhase::WaitingForConfirmation)
            .map(|r| r.id)
            != self.id
        {
            return Err(STALE.into());
        }
        // The confirmation callback may pump/reload the WebView, so never
        // hold the lifecycle lock while waiting for the native dialog. If
        // confirmed and still current, HOLD the lock through permit.start.
        // No Tauri or window operation is called under that lock.
        let owner = self.owner.clone();
        let epoch = self.epoch;
        let mut gate = None;
        let mut after = false;
        queue.dispatch_expected_with_native_confirmation(
            self.id.ok_or(STALE)?,
            journal,
            |preview| {
                let Ok(before) = owner.lock() else {
                    return false;
                };
                if before.check(trusted_before, epoch).is_err() {
                    return false;
                }
                drop(before);
                let accepted = confirm(preview);
                after = trusted_after();
                if let Ok(guard) = owner.lock() {
                    if guard.check(after, epoch).is_ok() {
                        gate = Some(guard);
                        return accepted;
                    }
                }
                false
            },
        )?;
        drop(gate);
        self.finish(after)
    }
    pub fn cancel(mut self, trusted: bool) -> Result<QueueView, String> {
        if !matches!(self.action, Action::Cancel(_)) {
            return Err(STALE.into());
        }
        {
            let guard = self.owner.lock()?;
            guard.check(trusted, self.epoch)?;
            self.queue
                .as_mut()
                .ok_or(UNAVAILABLE)?
                .cancel(self.id.ok_or(STALE)?)?;
        }
        self.finish(trusted)
    }
    pub fn finish(mut self, trusted: bool) -> Result<QueueView, String> {
        let mut inner = self.owner.lock()?;
        let mut queue = self.queue.take().ok_or(UNAVAILABLE)?;
        if inner.check(trusted, self.epoch).is_err() {
            queue.revoke_pending();
            inner.queue = Some(queue);
            return Err(STALE.into());
        }
        inner.queue = Some(queue);
        inner.view()
    }
}
impl Drop for QueueLease {
    fn drop(&mut self) {
        let Some(mut queue) = self.queue.take() else {
            return;
        };
        if let Ok(mut inner) = self.owner.lock() {
            if inner.check(true, self.epoch).is_err() {
                queue.revoke_pending();
            }
            inner.observed.clear();
            inner.queue = Some(queue);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_use_observation_no_replay_after_failure_or_reload() {
        let owner = QueueOwner::new(NativeTransferState::default());
        assert!(owner.snapshot(true).is_err());
        owner.page_load("main", true, true);
        let first = owner.snapshot(true).unwrap();
        let lease = owner
            .begin(true, first.epoch, first.revision, Action::Pick)
            .unwrap();
        assert!(owner.snapshot(true).is_err());
        assert!(owner
            .begin(true, first.epoch, first.revision, Action::Pick)
            .is_err());
        owner.page_load("main", false, true);
        assert!(lease.check(true).is_err());
        owner.page_load("main", true, true);
        assert!(lease.finish(true).is_err());
        let second = owner.snapshot(true).unwrap();
        assert_ne!(first.epoch, second.epoch);
        assert!(second.rows.is_empty());
        assert!(owner
            .begin(true, first.epoch, first.revision, Action::Pick)
            .is_err());
        assert!(owner
            .begin(true, second.epoch, second.revision, Action::Dispatch(1))
            .is_err());
        assert!(owner
            .begin(true, second.epoch, second.revision, Action::Pick)
            .is_err());
        owner.close("main");
        assert!(owner.snapshot(true).is_err());
    }
    #[test]
    fn untrusted_or_secondary_documents_do_not_authorize() {
        let owner = QueueOwner::new(NativeTransferState::default());
        owner.page_load("secondary", true, true);
        assert!(owner.snapshot(true).is_err());
        owner.page_load("main", true, false);
        assert!(owner.snapshot(true).is_err());
        owner.page_load("main", true, true);
        assert!(owner.snapshot(false).is_err());
        let view = owner.snapshot(true).unwrap();
        assert!(owner
            .begin(false, view.epoch, view.revision, Action::Pick)
            .is_err());
        let lease = owner
            .begin(true, view.epoch, view.revision, Action::Pick)
            .unwrap();
        drop(lease);
        assert!(owner
            .begin(true, view.epoch, view.revision, Action::Pick)
            .is_err());
        let next = owner.snapshot(true).unwrap();
        assert_ne!(view.revision, next.revision);
    }
}
