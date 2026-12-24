//! DFU-018: compose the offline observation index, versions and watcher reducer.
//! No scheduler, live watcher, scan service, file/network operation or authority.
use super::{
    fixture_scope::{FixtureShareScope, Side},
    index_observation::{FixtureScanSnapshot, IndexError},
    sync_contract::Manifest,
    version_store::{FixtureVersionStore, StoredVersion},
    watcher::{FixtureEvent, FixtureWatcher, ReconcileTicket, RescanReason},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureIndexSession {
    scope: FixtureShareScope,
    side: Side,
    versions: FixtureVersionStore,
    watcher: FixtureWatcher,
}
impl FixtureIndexSession {
    pub fn new(scope: FixtureShareScope, side: Side) -> Self {
        Self {
            versions: FixtureVersionStore::new(&scope, side),
            watcher: FixtureWatcher::new(&scope, side),
            scope,
            side,
        }
    }
    pub fn observe(&mut self, event: &FixtureEvent) -> Result<(), IndexError> {
        self.watcher.observe(event)
    }
    pub fn periodic_tick(&mut self) -> Result<(), IndexError> {
        self.watcher.periodic_tick()
    }
    pub fn request_rescan(&mut self) -> Result<Option<ReconcileTicket>, IndexError> {
        self.watcher.request_rescan()
    }
    pub fn dirty_reason(&self) -> Option<RescanReason> {
        self.watcher.dirty_reason()
    }
    pub fn history(&self) -> &[StoredVersion] {
        self.versions.history()
    }
    /// Fresh, reconciled manifest for a local fixture comparison only.
    /// Historical observations must never masquerade as currently complete.
    pub fn reconciled_manifest(&self) -> Result<&Manifest, IndexError> {
        if self.watcher.dirty_reason().is_some()
            || self.watcher.last_scan_revision() != self.versions.last_scan_revision()
        {
            return Err(IndexError::Stale);
        }
        self.versions.current().ok_or(IndexError::Stale)
    }
    /// Historical metadata for diagnosis, explicitly not a current manifest.
    /// The caller must display dirty_reason/last observed revision.
    pub fn last_observed_manifest(&self) -> Option<&Manifest> {
        self.versions.current()
    }
    /// Atomic replacement of both in-memory states after validation. If the
    /// watcher ticket became stale or a version cannot be retained, no index or
    /// history changes and the dirty state is preserved. No file is deleted.
    pub fn reconcile(
        &mut self,
        ticket: &ReconcileTicket,
        snapshot: &FixtureScanSnapshot,
    ) -> Result<(), IndexError> {
        if self.watcher.last_scan_revision() != self.versions.last_scan_revision() {
            return Err(IndexError::InvalidHistory);
        }
        self.watcher.validate_reconciliation(ticket, snapshot)?;
        let mut candidate_versions = self.versions.clone();
        let mut candidate_watcher = self.watcher.clone();
        candidate_versions.reconcile(&self.scope, self.side, snapshot)?;
        candidate_watcher.complete_reconciliation(ticket, snapshot)?;
        if candidate_watcher.last_scan_revision() != candidate_versions.last_scan_revision() {
            return Err(IndexError::InvalidHistory);
        }
        self.versions = candidate_versions;
        self.watcher = candidate_watcher;
        Ok(())
    }
    pub fn can_apply(&self) -> bool {
        false
    }
}
