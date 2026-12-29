//! Native-only bounded queue of independently selected ordinary copy plans.
//! Not an IPC API, no path arguments, no timer or second worker/journal.
//! A trusted desktop owner must supply a fresh native modal confirmation
//! for EACH dispatch. Pending entries are not transfers and never grant
//! FileForge catalogue/renderer authority. This module is not wired to UI.
pub mod owner;

use super::{
    operations::{active_operation, Observation, OperationSnapshot, OperationStatus},
    NativeTransferState, PreparedTransfer,
};
use std::{
    collections::VecDeque,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

const MAX_PENDING: usize = 16;
const MAX_RECENT: usize = 16;
const TTL: Duration = Duration::from_secs(120);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Session-only queue identity. Deliberately not a journal ID or IPC contract.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(transparent)]
pub struct QueueId(u64);
impl QueueId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QueuePhase {
    WaitingForConfirmation,
    Running,
    CancelRequested,
    CopyPublished,
    CancelledBeforeStart,
    Declined,
    Expired,
    Refused,
    Interrupted,
    Failed,
    VerifiedUnpublished,
    Uncertain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
pub struct QueueSnapshot {
    pub id: QueueId,
    pub phase: QueuePhase,
    pub total_bytes: u64,
    pub copied_bytes: Option<u64>,
}

struct Waiting<T> {
    id: QueueId,
    plan: T,
    total: u64,
    entered: Instant,
}
impl<T> Waiting<T> {
    fn view(&self, phase: QueuePhase) -> QueueSnapshot {
        QueueSnapshot {
            id: self.id,
            phase,
            total_bytes: self.total,
            copied_bytes: Some(0),
        }
    }
    fn expired(&self, now: Instant) -> bool {
        now.checked_duration_since(self.entered)
            .is_none_or(|elapsed| elapsed >= TTL)
    }
}

/// Internal FIFO is pure over owned plans. Terminal observations never carry
/// a plan or handles, and IDs are never reused during this process.
struct Pending<T> {
    waiting: VecDeque<Waiting<T>>,
    recent: VecDeque<QueueSnapshot>,
}
impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            recent: VecDeque::new(),
        }
    }
}
impl<T> Pending<T> {
    fn record(&mut self, snapshot: QueueSnapshot) {
        if self.recent.len() == MAX_RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(snapshot);
    }
    fn reap(&mut self, now: Instant) {
        // Bound by MAX_PENDING. Remove all expired plans, even the ones
        // behind currently blocked jobs. Dropping closes their handles.
        let mut i = 0;
        while i < self.waiting.len() {
            if self.waiting[i].expired(now) {
                let expired = self.waiting.remove(i).expect("index from queue length");
                self.record(expired.view(QueuePhase::Expired));
            } else {
                i += 1;
            }
        }
    }
    fn enqueue(
        &mut self,
        plan: T,
        total: u64,
        selected_at: Instant,
        now: Instant,
    ) -> Result<QueueId, String> {
        self.reap(now);
        if self.waiting.len() >= MAX_PENDING
            || total > crate::JS_MAX
            || now
                .checked_duration_since(selected_at)
                .is_none_or(|elapsed| elapsed >= TTL)
        {
            return Err("File de copies pleine ou mesure invalide.".into());
        }
        let mut candidate = NEXT_ID.load(Ordering::Relaxed);
        let id = loop {
            if candidate > crate::JS_MAX {
                return Err("Identifiants de file épuisés.".into());
            }
            match NEXT_ID.compare_exchange_weak(
                candidate,
                candidate + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break QueueId(candidate),
                Err(actual) => candidate = actual,
            }
        };
        self.waiting.push_back(Waiting {
            id,
            plan,
            total,
            entered: selected_at,
        });
        Ok(id)
    }
    fn require_head(&self, expected: QueueId) -> Result<(), String> {
        if self.waiting.front().map(|row| row.id) != Some(expected) {
            return Err("Copie en attente inconnue ou expirée.".into());
        }
        Ok(())
    }
    fn cancel(&mut self, id: QueueId, now: Instant) -> Result<(), String> {
        self.reap(now);
        let index = self
            .waiting
            .iter()
            .position(|row| row.id == id)
            .ok_or("Copie en attente inconnue ou expirée.")?;
        let row = self.waiting.remove(index).expect("index from queue");
        self.record(row.view(QueuePhase::CancelledBeforeStart));
        Ok(())
    }
}

struct Binding {
    operation_id: u64,
    view: QueueSnapshot,
}
impl Binding {
    fn observe(&mut self, observed: Option<OperationSnapshot>) -> QueuePhase {
        let phase = match observed.filter(|v| {
            v.observation == Observation::Live
                && v.journal_id == self.operation_id
                && v.total_bytes == self.view.total_bytes
                && v.observed_copied_bytes <= v.total_bytes
                && match v.status {
                    OperationStatus::CopyPublished => {
                        v.observed_copied_bytes == v.total_bytes
                            && !v.manual_review_required
                            && !v.partial_recorded
                    }
                    OperationStatus::VerifiedUnpublished => {
                        v.observed_copied_bytes == v.total_bytes
                            && v.manual_review_required
                            && v.partial_recorded
                    }
                    OperationStatus::Running => !v.manual_review_required,
                    _ => true,
                }
                && self
                    .view
                    .copied_bytes
                    .is_some_and(|prior| v.observed_copied_bytes >= prior)
        }) {
            Some(row) => {
                self.view.copied_bytes = Some(row.observed_copied_bytes);
                match row.status {
                    OperationStatus::Running => {
                        if self.view.phase == QueuePhase::CancelRequested {
                            QueuePhase::CancelRequested
                        } else {
                            QueuePhase::Running
                        }
                    }
                    OperationStatus::CopyPublished => QueuePhase::CopyPublished,
                    OperationStatus::Interrupted => QueuePhase::Interrupted,
                    OperationStatus::Failed => QueuePhase::Failed,
                    OperationStatus::VerifiedUnpublished => QueuePhase::VerifiedUnpublished,
                    OperationStatus::NeedsReview => QueuePhase::Uncertain,
                }
            }
            None => {
                self.view.copied_bytes = None;
                QueuePhase::Uncertain
            }
        };
        self.view.phase = phase;
        phase
    }
}

/// Queue owner is native-only and takes the exact existing transfer state.
/// There is at most one queue-owned active job, always the common worker.
/// If another workflow supersedes the shared snapshot before polling, the
/// result is uncertain, not fabricated from bytes or historical IDs.
pub struct NativeCopyQueue {
    state: NativeTransferState,
    pending: Pending<PreparedTransfer>,
    active: Option<Binding>,
}
impl NativeCopyQueue {
    pub fn new(state: NativeTransferState) -> Self {
        Self {
            state,
            pending: Pending::default(),
            active: None,
        }
    }

    /// Only call with a plan created by independent trusted native pickers.
    /// No copy starts here. Neither a FileForge EntryRef nor a cached path
    /// constructs a plan. At dispatch, confirm the preview again and let
    /// SelectionPermit::start revalidate handles, free space and collision.
    pub fn enqueue_selected_copy(&mut self, plan: PreparedTransfer) -> Result<QueueId, String> {
        let (total, selected_at) = plan.queue_copy_info()?;
        self.pending
            .enqueue(plan, total, selected_at, Instant::now())
    }

    fn reconcile(&mut self) -> Result<(), String> {
        let Some(binding) = self.active.as_mut() else {
            return Ok(());
        };
        let observed = active_operation(&self.state)?;
        let phase = binding.observe(observed);
        if !matches!(phase, QueuePhase::Running | QueuePhase::CancelRequested) {
            let done = self.active.take().expect("binding already observed");
            self.pending.record(done.view);
        }
        Ok(())
    }

    /// No implicit dispatch from polling. An idle worker alone grants nothing.
    pub fn snapshots(&mut self) -> Result<Vec<QueueSnapshot>, String> {
        self.pending.reap(Instant::now());
        self.reconcile()?;
        Ok(self
            .pending
            .recent
            .iter()
            .copied()
            .chain(self.active.iter().map(|b| b.view))
            .chain(
                self.pending
                    .waiting
                    .iter()
                    .map(|row| row.view(QueuePhase::WaitingForConfirmation)),
            )
            .collect())
    }

    /// The caller must implement a TRUSTED blocking native confirmation
    /// dialog, not a renderer bool. The callback sees only the existing
    /// native preview; the opaque original plan stays in this module.
    /// Decline, expired plans, collisions and preflight errors are terminal.
    /// Busy external workers leave pending plans intact. No automatic retry.
    pub fn dispatch_next_with_native_confirmation(
        &mut self,
        journal_path: &Path,
        confirm_native: impl FnOnce(&str) -> bool,
    ) -> Result<Option<QueueSnapshot>, String> {
        self.dispatch_selected(journal_path, None, confirm_native)
    }

    /// Native owner must never dispatch a different head than the observed id.
    pub(crate) fn dispatch_expected_with_native_confirmation(
        &mut self,
        id: QueueId,
        journal_path: &Path,
        confirm_native: impl FnOnce(&str) -> bool,
    ) -> Result<Option<QueueSnapshot>, String> {
        self.dispatch_selected(journal_path, Some(id), confirm_native)
    }

    fn dispatch_selected(
        &mut self,
        journal_path: &Path,
        expected: Option<QueueId>,
        confirm_native: impl FnOnce(&str) -> bool,
    ) -> Result<Option<QueueSnapshot>, String> {
        self.pending.reap(Instant::now());
        self.reconcile()?;
        if self.active.is_some() {
            return Err("Une copie de la file est déjà active.".into());
        }
        if let Some(id) = expected {
            self.pending.require_head(id)?;
        }
        if self.pending.waiting.is_empty() {
            return Ok(None);
        }
        // Atomically reserve the sole worker before taking the pending plan.
        // Another report/transfer/selection may still own it.
        let permit = self.state.begin_selection()?;
        let row = self.pending.waiting.pop_front().expect("queue nonempty");
        let preview = row.plan.preview();
        let confirmed =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| confirm_native(&preview)));
        if confirmed.is_err() {
            let snapshot = row.view(QueuePhase::Refused);
            self.pending.record(snapshot);
            return Ok(Some(snapshot));
        }
        let terminal = if row.expired(Instant::now()) {
            Some(QueuePhase::Expired)
        } else if !matches!(confirmed, Ok(true)) {
            Some(QueuePhase::Declined)
        } else {
            None
        };
        if let Some(phase) = terminal {
            let snapshot = row.view(phase);
            self.pending.record(snapshot);
            return Ok(Some(snapshot));
        }
        let mut snapshot = row.view(QueuePhase::Running);
        match permit.start(row.plan, journal_path) {
            Ok(record) => {
                self.active = Some(Binding {
                    operation_id: record.id,
                    view: snapshot,
                });
                Ok(Some(snapshot))
            }
            Err(_) => {
                // start may fail after journalling, but never start a second
                // worker. A refused start is not a successful publish.
                snapshot.phase = QueuePhase::Refused;
                snapshot.copied_bytes = None;
                self.pending.record(snapshot);
                Ok(Some(snapshot))
            }
        }
    }

    /// Queued cancellation consumes only an owned pending plan. Active
    /// cancellation delegates to the worker's existing atomic publication
    /// barrier and is only a request until observed terminal.
    pub fn cancel(&mut self, id: QueueId) -> Result<(), String> {
        // Pending revocation remains available even if the worker's mutex or
        // live projection becomes unavailable.
        self.pending.reap(Instant::now());
        if self.pending.waiting.iter().any(|row| row.id == id) {
            return self.pending.cancel(id, Instant::now());
        }
        self.reconcile()?;
        if let Some(binding) = self.active.as_mut().filter(|b| b.view.id == id) {
            self.state.cancel(binding.operation_id)?;
            binding.view.phase = QueuePhase::CancelRequested;
            return Ok(());
        }
        self.pending.cancel(id, Instant::now())
    }

    /// Owner/session revocation drops all pending capabilities. DOES NOT
    /// cancel, undo or mutate the active copy; its native journal remains.
    pub fn revoke_pending(&mut self) {
        while let Some(row) = self.pending.waiting.pop_front() {
            self.pending
                .record(row.view(QueuePhase::CancelledBeforeStart));
        }
    }
}

#[cfg(test)]
pub(super) fn fixture_live_phase(snapshot: OperationSnapshot) -> QueuePhase {
    let mut binding = Binding {
        operation_id: snapshot.journal_id,
        view: QueueSnapshot {
            id: QueueId(1),
            phase: QueuePhase::Running,
            total_bytes: snapshot.total_bytes,
            copied_bytes: Some(0),
        },
    };
    binding.observe(Some(snapshot))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fifo_unique_cancellation_expiry_and_no_replay() {
        let now = Instant::now();
        let mut pending = Pending::default();
        let ids: Vec<_> = (0..MAX_PENDING)
            .map(|i| pending.enqueue(i, i as u64, now, now).unwrap())
            .collect();
        assert!(pending.enqueue(100, 1, now, now).is_err());
        assert!(pending.enqueue(100, crate::JS_MAX + 1, now, now).is_err());
        pending.cancel(ids[1], now).unwrap();
        assert!(pending.cancel(ids[1], now).is_err());
        let next = pending.waiting.pop_front().unwrap();
        assert_eq!(next.id, ids[0]);
        assert_eq!(next.plan, 0);
        let replacement = pending
            .enqueue(
                9,
                0,
                now + Duration::from_secs(1),
                now + Duration::from_secs(1),
            )
            .unwrap();
        assert!(!ids.contains(&replacement));
        pending.reap(now + TTL);
        assert_eq!(pending.waiting.len(), 1);
        assert_eq!(pending.waiting[0].id, replacement);
        assert_eq!(pending.recent.len(), MAX_PENDING - 1);
        assert_eq!(pending.recent[0].phase, QueuePhase::CancelledBeforeStart);
        assert!(pending
            .recent
            .iter()
            .skip(1)
            .all(|row| row.phase == QueuePhase::Expired));
        pending.reap(now + TTL + Duration::from_secs(1));
        assert!(pending.waiting.is_empty());
        assert_eq!(pending.recent.len(), MAX_PENDING);
        assert!(pending.enqueue(9, 1, now, now + TTL).is_err());
        assert!(pending.enqueue(9, 1, now + TTL, now).is_err());
    }

    #[test]
    fn expired_expected_head_never_authorizes_successor() {
        let now = Instant::now();
        let mut pending = Pending::default();
        let first = pending.enqueue("first", 1, now, now).unwrap();
        let later = now + Duration::from_secs(1);
        let second = pending.enqueue("second", 1, later, later).unwrap();
        assert!(pending.require_head(first).is_ok());
        assert!(pending.require_head(second).is_err());
        pending.reap(now + TTL);
        assert!(pending.require_head(first).is_err());
        assert_eq!(pending.waiting.front().unwrap().id, second);
        assert!(pending.require_head(second).is_ok());
        assert_eq!(pending.recent.front().unwrap().phase, QueuePhase::Expired);
    }

    fn binding() -> Binding {
        Binding {
            operation_id: 17,
            view: QueueSnapshot {
                id: QueueId(3),
                phase: QueuePhase::Running,
                total_bytes: 10,
                copied_bytes: Some(0),
            },
        }
    }

    fn observed(bytes: u64, status: OperationStatus) -> OperationSnapshot {
        OperationSnapshot {
            journal_id: 17,
            observation: Observation::Live,
            status,
            total_bytes: 10,
            observed_copied_bytes: bytes,
            partial_recorded: false,
            manual_review_required: false,
        }
    }

    #[test]
    fn active_progress_completion_and_cancel_request_are_distinct() {
        let mut active = binding();
        assert_eq!(
            active.observe(Some(observed(5, OperationStatus::Running))),
            QueuePhase::Running
        );
        assert_eq!(active.view.copied_bytes, Some(5));
        assert_eq!(
            active.observe(Some(observed(10, OperationStatus::Running))),
            QueuePhase::Running
        );
        active.view.phase = QueuePhase::CancelRequested;
        assert_eq!(
            active.observe(Some(observed(10, OperationStatus::Running))),
            QueuePhase::CancelRequested
        );
        assert_eq!(
            active.observe(Some(observed(10, OperationStatus::Interrupted))),
            QueuePhase::Interrupted
        );
        let mut published = binding();
        assert_eq!(
            published.observe(Some(observed(10, OperationStatus::CopyPublished))),
            QueuePhase::CopyPublished
        );
    }

    #[test]
    fn history_replacement_regression_and_invalid_measures_never_complete() {
        let mut wrong_id = observed(10, OperationStatus::CopyPublished);
        wrong_id.journal_id = 18;
        let mut historical = observed(10, OperationStatus::CopyPublished);
        historical.observation = Observation::Journal;
        for row in [
            wrong_id,
            historical,
            observed(11, OperationStatus::Running),
            observed(9, OperationStatus::CopyPublished),
        ] {
            let mut active = binding();
            assert_eq!(active.observe(Some(row)), QueuePhase::Uncertain);
            assert_eq!(active.view.copied_bytes, None);
        }
        let mut active = binding();
        active.observe(Some(observed(9, OperationStatus::Running)));
        assert_eq!(
            active.observe(Some(observed(8, OperationStatus::Running))),
            QueuePhase::Uncertain
        );
        assert_eq!(binding().observe(None), QueuePhase::Uncertain);
    }

    #[test]
    fn queue_without_plans_cannot_start_or_cancel_worker() {
        let state = NativeTransferState::default();
        let mut queue = NativeCopyQueue::new(state.clone());
        assert!(queue.snapshots().unwrap().is_empty());
        assert!(queue
            .dispatch_next_with_native_confirmation(Path::new("unused"), |_| panic!("no plan"))
            .unwrap()
            .is_none());
        assert!(queue.cancel(QueueId(0)).is_err());
        assert!(state.snapshot().unwrap().is_none());
        let permit = state.begin_selection().unwrap();
        assert!(queue.snapshots().unwrap().is_empty());
        drop(permit);
        assert!(state.begin_selection().is_ok());
    }
}
