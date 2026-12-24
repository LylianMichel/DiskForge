//! P14-012: pure watcher event reducer and reconciliation tickets.
//! No watcher/thread/timer, path resolution, filesystem IO, or inferred delete.
use super::{
    fixture_scope::{FixtureObservation, FixtureShareScope, Side},
    index_observation::{FixtureScanSnapshot, IndexError},
    sync_contract::{RelativeName, MAX_SAFE_INTEGER},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FixtureEventKind {
    Modified(RelativeName),
    Added(RelativeName),
    Removed(RelativeName),
    Renamed {
        from: RelativeName,
        to: RelativeName,
    },
    Overflow,
    Unknown,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureEvent {
    pub observation: FixtureObservation,
    pub sequence: u64,
    pub kind: FixtureEventKind,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RescanReason {
    Initial,
    Changed,
    OverflowOrGap,
    UncertainOrder,
    Periodic,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconcileTicket {
    scope: FixtureObservation,
    epoch: u64,
    minimum_scan_revision: u64,
}
impl ReconcileTicket {
    pub fn minimum_scan_revision(&self) -> u64 {
        self.minimum_scan_revision
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureWatcher {
    scope: FixtureObservation,
    event_sequence: u64,
    change_epoch: u64,
    last_scan_revision: u64,
    dirty: Option<RescanReason>,
    pending: Option<ReconcileTicket>,
}

impl FixtureWatcher {
    pub fn new(scope: &FixtureShareScope, side: Side) -> Self {
        Self {
            scope: scope.observation_for(side),
            event_sequence: 0,
            change_epoch: 1,
            last_scan_revision: 0,
            dirty: Some(RescanReason::Initial),
            pending: None,
        }
    }
    pub fn observation(&self) -> &FixtureObservation {
        &self.scope
    }
    pub fn dirty_reason(&self) -> Option<RescanReason> {
        self.dirty
    }
    pub fn last_scan_revision(&self) -> u64 {
        self.last_scan_revision
    }
    fn mark_dirty(&mut self, reason: RescanReason) -> Result<(), IndexError> {
        // Fail closed permanently for this simulated session on epoch exhaustion.
        self.pending = None;
        self.dirty = Some(reason);
        let epoch = self
            .change_epoch
            .checked_add(1)
            .filter(|n| *n <= MAX_SAFE_INTEGER)
            .ok_or(IndexError::Limit)?;
        self.change_epoch = epoch;
        Ok(())
    }
    pub fn observe(&mut self, event: &FixtureEvent) -> Result<(), IndexError> {
        if event.observation != self.scope {
            return Err(IndexError::Scope);
        }
        if event.sequence == 0
            || event.sequence > MAX_SAFE_INTEGER
            || event.sequence <= self.event_sequence
        {
            self.mark_dirty(RescanReason::UncertainOrder)?;
            return Err(IndexError::Stale);
        }
        let gap = self.event_sequence.checked_add(1) != Some(event.sequence);
        let reason = if gap
            || matches!(
                event.kind,
                FixtureEventKind::Overflow | FixtureEventKind::Unknown
            ) {
            RescanReason::OverflowOrGap
        } else {
            RescanReason::Changed
        };
        self.mark_dirty(reason)?;
        self.event_sequence = event.sequence;
        Ok(())
    }
    /// Explicit synthetic tick, no real timer or automatic rescan.
    pub fn periodic_tick(&mut self) -> Result<(), IndexError> {
        self.mark_dirty(RescanReason::Periodic)
    }
    pub fn request_rescan(&mut self) -> Result<Option<ReconcileTicket>, IndexError> {
        if self.dirty.is_none() {
            return Ok(None);
        }
        // An exhausted epoch cannot issue a potentially reusable ticket.
        if self.change_epoch >= MAX_SAFE_INTEGER {
            return Err(IndexError::Limit);
        }
        let minimum_scan_revision = self
            .last_scan_revision
            .checked_add(1)
            .filter(|n| *n <= MAX_SAFE_INTEGER)
            .ok_or(IndexError::Limit)?;
        let ticket = ReconcileTicket {
            scope: self.scope.clone(),
            epoch: self.change_epoch,
            minimum_scan_revision,
        };
        self.pending = Some(ticket.clone());
        Ok(Some(ticket))
    }
    /// Checks the ticket is still current; new events during scan invalidate it.
    /// The snapshot itself is complete and bounded by the observation contract.
    pub fn validate_reconciliation(
        &self,
        ticket: &ReconcileTicket,
        snapshot: &FixtureScanSnapshot,
    ) -> Result<(), IndexError> {
        if snapshot.observation() != &self.scope || ticket.scope != self.scope {
            return Err(IndexError::Scope);
        }
        if self.dirty.is_none()
            || self.pending.as_ref() != Some(ticket)
            || ticket.epoch != self.change_epoch
            || snapshot.scan_revision() < ticket.minimum_scan_revision
            || snapshot.scan_revision() <= self.last_scan_revision
        {
            return Err(IndexError::Stale);
        }
        Ok(())
    }
    /// Called only after successful replacement of the *fixture* index. DFU-018
    /// composes both state updates transactionally; never deletes an absent path.
    pub fn complete_reconciliation(
        &mut self,
        ticket: &ReconcileTicket,
        snapshot: &FixtureScanSnapshot,
    ) -> Result<(), IndexError> {
        self.validate_reconciliation(ticket, snapshot)?;
        self.last_scan_revision = snapshot.scan_revision();
        self.pending = None;
        self.dirty = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syncforge::{
        fixture_scope::FixtureEndpoint,
        sync_contract::{Direction, FixturePolicy, Identifier},
    };
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn scope() -> FixtureShareScope {
        FixtureShareScope::new(
            id("share"),
            FixtureEndpoint::new(id("a"), id("folder-a"), 1).unwrap(),
            FixtureEndpoint::new(id("b"), id("folder-b"), 1).unwrap(),
            FixturePolicy::new(Direction::Bidirectional),
        )
        .unwrap()
    }
    fn name(s: &str) -> RelativeName {
        RelativeName::new(&[s]).unwrap()
    }
    fn snap(scope: &FixtureShareScope, n: u64) -> FixtureScanSnapshot {
        FixtureScanSnapshot::new(scope, Side::A, scope.observation_for(Side::A), n, vec![]).unwrap()
    }
    #[test]
    fn modification_rename_removal_and_periodic_only_dirty() {
        let scope = scope();
        let mut watcher = FixtureWatcher::new(&scope, Side::A);
        assert_eq!(watcher.dirty_reason(), Some(RescanReason::Initial));
        let t = watcher.request_rescan().unwrap().unwrap();
        watcher
            .complete_reconciliation(&t, &snap(&scope, 1))
            .unwrap();
        assert_eq!(watcher.request_rescan().unwrap(), None);
        for (i, kind) in [
            FixtureEventKind::Modified(name("a")),
            FixtureEventKind::Renamed {
                from: name("a"),
                to: name("b"),
            },
            FixtureEventKind::Removed(name("b")),
        ]
        .into_iter()
        .enumerate()
        {
            watcher
                .observe(&FixtureEvent {
                    observation: scope.observation_for(Side::A),
                    sequence: i as u64 + 1,
                    kind,
                })
                .unwrap();
            assert_eq!(watcher.dirty_reason(), Some(RescanReason::Changed));
        }
        assert_eq!(watcher.last_scan_revision(), 1);
        watcher.periodic_tick().unwrap();
        assert_eq!(watcher.dirty_reason(), Some(RescanReason::Periodic));
    }
    #[test]
    fn overflow_and_event_during_scan_invalidate_ticket() {
        let scope = scope();
        let observed = scope.observation_for(Side::A);
        let mut w = FixtureWatcher::new(&scope, Side::A);
        let old = w.request_rescan().unwrap().unwrap();
        w.observe(&FixtureEvent {
            observation: observed.clone(),
            sequence: 1,
            kind: FixtureEventKind::Overflow,
        })
        .unwrap();
        assert_eq!(w.dirty_reason(), Some(RescanReason::OverflowOrGap));
        assert_eq!(
            w.complete_reconciliation(&old, &snap(&scope, 1)),
            Err(IndexError::Stale)
        );
        let fresh = w.request_rescan().unwrap().unwrap();
        w.observe(&FixtureEvent {
            observation: observed,
            sequence: 3,
            kind: FixtureEventKind::Modified(name("a")),
        })
        .unwrap();
        assert_eq!(w.dirty_reason(), Some(RescanReason::OverflowOrGap));
        assert_eq!(
            w.complete_reconciliation(&fresh, &snap(&scope, 1)),
            Err(IndexError::Stale)
        );
        let final_ticket = w.request_rescan().unwrap().unwrap();
        w.complete_reconciliation(&final_ticket, &snap(&scope, 2))
            .unwrap();
        assert_eq!(w.dirty_reason(), None);
        assert_eq!(w.last_scan_revision(), 2);
    }
    #[test]
    fn foreign_and_stale_events_refused_scope_never_changes() {
        let scope = scope();
        let mut w = FixtureWatcher::new(&scope, Side::A);
        let initial = w.clone();
        assert_eq!(
            w.observe(&FixtureEvent {
                observation: scope.observation_for(Side::B),
                sequence: 1,
                kind: FixtureEventKind::Overflow
            }),
            Err(IndexError::Scope)
        );
        assert_eq!(w, initial);
        let ev = FixtureEvent {
            observation: scope.observation_for(Side::A),
            sequence: 1,
            kind: FixtureEventKind::Added(name("x")),
        };
        w.observe(&ev).unwrap();
        assert_eq!(w.observe(&ev), Err(IndexError::Stale));
        assert_eq!(w.dirty_reason(), Some(RescanReason::UncertainOrder));
    }
}
