//! P14-011: in-memory version history of complete synthetic observations.
//! No DB, file/contents persistence, automatic deletion, or synchronization.
use super::{
    fixture_scope::{FixtureObservation, FixtureShareScope, Side},
    index_observation::{
        FixtureScanSnapshot, IndexError, ObservedEntry, MAX_FIXTURE_FILE_BYTES,
        MAX_FIXTURE_SCAN_BYTES,
    },
    sync_contract::{EntryKind, FileVersion, Identifier, Manifest, MAX_SAFE_INTEGER},
};
use std::collections::BTreeSet;

pub const MAX_FIXTURE_HISTORY: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredVersion {
    pub version: FileVersion,
    pub object_id: Identifier,
    pub modified_utc: Option<i64>,
    pub observed_revision: u64,
}
impl StoredVersion {
    fn matches(&self, sample: &ObservedEntry) -> bool {
        self.version.name() == sample.name()
            && self.version.kind() == sample.metadata().kind
            && self.version.size_bytes() == sample.metadata().size_bytes
            && self.version.hash() == sample.hash()
            && self.object_id == sample.metadata().object_id
            && self.modified_utc == sample.metadata().modified_utc
    }
}

/// A plain in-memory export of metadata. Not a wire payload, DB image, grant,
/// disk proof, or file content. Import validates complete lineage and scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureVersionState {
    pub scope: FixtureObservation,
    pub history: Vec<StoredVersion>,
    pub current: Option<Manifest>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureVersionStore {
    state: FixtureVersionState,
}

fn version_id(index: usize) -> Result<Identifier, IndexError> {
    Ok(Identifier::new(&format!("v-{}", index + 1))?)
}

impl FixtureVersionStore {
    pub fn new(scope: &FixtureShareScope, side: Side) -> Self {
        Self {
            state: FixtureVersionState {
                scope: scope.observation_for(side),
                history: Vec::new(),
                current: None,
            },
        }
    }

    pub fn last_scan_revision(&self) -> u64 {
        self.state.current.as_ref().map_or(0, Manifest::generation)
    }

    pub fn observation(&self) -> &FixtureObservation {
        &self.state.scope
    }

    pub fn current(&self) -> Option<&Manifest> {
        self.state.current.as_ref()
    }

    pub fn history(&self) -> &[StoredVersion] {
        &self.state.history
    }

    pub fn export_fixture(&self) -> FixtureVersionState {
        self.state.clone()
    }

    /// Check/rebuild state in memory only. Neither import nor export proves
    /// that actual files exist, or gives permission to read them.
    pub fn import_fixture(
        scope: &FixtureShareScope,
        side: Side,
        state: FixtureVersionState,
    ) -> Result<Self, IndexError> {
        if !scope.permits_observation(side, &state.scope) || scope.can_apply() {
            return Err(IndexError::Scope);
        }
        if state.history.len() > MAX_FIXTURE_HISTORY {
            return Err(IndexError::Limit);
        }
        // IDs deterministic within a single local fixture store, not global
        // identities; lineage parent must already exist and match local name.
        let current_revision = state.current.as_ref().map_or(0, Manifest::generation);
        let mut previous_revision = 0u64;
        for (i, record) in state.history.iter().enumerate() {
            let v = &record.version;
            if v.version_id() != &version_id(i)?
                || record.observed_revision == 0
                || record.observed_revision < previous_revision
                || record.observed_revision > current_revision
                || v.size_bytes()
                    .is_some_and(|size| size > MAX_FIXTURE_FILE_BYTES)
                || record
                    .modified_utc
                    .is_some_and(|t| t.unsigned_abs() > MAX_SAFE_INTEGER)
                || (v.kind() == EntryKind::File && (v.size_bytes().is_none() || v.hash().is_none()))
            {
                return Err(IndexError::InvalidHistory);
            }
            previous_revision = record.observed_revision;
            if let Some(base) = v.base_revision() {
                if !state.history[..i].iter().any(|r| {
                    r.version.version_id() == base
                        && r.version.name() == v.name()
                        && r.observed_revision < record.observed_revision
                }) {
                    return Err(IndexError::InvalidHistory);
                }
            }
        }
        if let Some(current) = &state.current {
            if current.share_id() != &state.scope.share_id
                || current.device_id() != &state.scope.device_id
                || !current.complete()
            {
                return Err(IndexError::InvalidHistory);
            }
            let mut active_objects = BTreeSet::new();
            let mut total_bytes = 0u64;
            for entry in current.entries() {
                total_bytes = total_bytes
                    .checked_add(entry.size_bytes().unwrap_or(0))
                    .ok_or(IndexError::Limit)?;
                if total_bytes > MAX_FIXTURE_SCAN_BYTES {
                    return Err(IndexError::Limit);
                }
                let latest = state
                    .history
                    .iter()
                    .rev()
                    .find(|r| r.version.name() == entry.name())
                    .ok_or(IndexError::InvalidHistory)?;
                if latest.version != *entry || !active_objects.insert(latest.object_id.clone()) {
                    return Err(IndexError::InvalidHistory);
                }
            }
        } else if !state.history.is_empty() {
            return Err(IndexError::InvalidHistory);
        }
        Ok(Self { state })
    }

    /// Transactional in-memory replacement: retain the previous store if any
    /// scope, limit, revision or manifest validation fails. A missing entry is
    /// simply absent from this observation; history retained, no tombstone or
    /// permission to erase a local or remote file.
    pub fn reconcile(
        &mut self,
        scope: &FixtureShareScope,
        side: Side,
        snapshot: &FixtureScanSnapshot,
    ) -> Result<&Manifest, IndexError> {
        if !scope.permits_observation(side, snapshot.observation())
            || snapshot.observation() != &self.state.scope
            || scope.can_apply()
        {
            return Err(IndexError::Scope);
        }
        if snapshot.scan_revision() <= self.last_scan_revision() {
            return Err(IndexError::Stale);
        }
        let mut next = self.state.clone();
        let mut active = Vec::with_capacity(snapshot.entries().len());
        for sample in snapshot.entries() {
            let previous = self
                .state
                .current
                .as_ref()
                .and_then(|m| m.entries().iter().find(|r| r.name() == sample.name()));
            if let Some(v) = previous {
                let record = self
                    .state
                    .history
                    .iter()
                    .find(|r| r.version.version_id() == v.version_id())
                    .ok_or(IndexError::InvalidHistory)?;
                if record.matches(sample) {
                    active.push(v.clone());
                    continue;
                }
            }
            if next.history.len() >= MAX_FIXTURE_HISTORY {
                return Err(IndexError::Limit);
            }
            let version = FileVersion::new(
                sample.name().clone(),
                version_id(next.history.len())?,
                previous.map(|v| v.version_id().clone()),
                sample.metadata().kind,
                sample.metadata().size_bytes,
                sample.hash().cloned(),
            )?;
            next.history.push(StoredVersion {
                version: version.clone(),
                object_id: sample.metadata().object_id.clone(),
                modified_utc: sample.metadata().modified_utc,
                observed_revision: snapshot.scan_revision(),
            });
            active.push(version);
        }
        next.current = Some(Manifest::new(
            next.scope.share_id.clone(),
            next.scope.device_id.clone(),
            snapshot.scan_revision(),
            true,
            active,
        )?);
        // Re-import uses the same validation, before exchanging the state.
        let validated = Self::import_fixture(scope, side, next)?;
        self.state = validated.state;
        self.state
            .current
            .as_ref()
            .ok_or(IndexError::InvalidHistory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syncforge::{
        fixture_scope::FixtureEndpoint,
        index_observation::{BoundaryEvidence, FixtureMetadata, LinkObservation},
        sync_contract::{Digest, Direction, FixturePolicy, RelativeName},
    };
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn scope() -> FixtureShareScope {
        FixtureShareScope::new(
            id("share-a"),
            FixtureEndpoint::new(id("device-a"), id("folder-a"), 7).unwrap(),
            FixtureEndpoint::new(id("device-b"), id("folder-b"), 8).unwrap(),
            FixturePolicy::new(Direction::AToB),
        )
        .unwrap()
    }
    fn entry(name: &str, object: &str, hash: char, modified: Option<i64>) -> ObservedEntry {
        ObservedEntry::new(
            RelativeName::new(&[name]).unwrap(),
            FixtureMetadata {
                object_id: id(object),
                kind: EntryKind::File,
                size_bytes: Some(0),
                modified_utc: modified,
                boundary: BoundaryEvidence {
                    inside_selected_root: true,
                    volume_matches: true,
                    ancestors_no_follow: true,
                    ordinary_attributes: true,
                    link: LinkObservation::AbsentVerified,
                    file_link_count: Some(1),
                },
            },
            Some(Digest::new(&hash.to_string().repeat(64)).unwrap()),
        )
        .unwrap()
    }
    fn snap(
        scope: &FixtureShareScope,
        revision: u64,
        entries: Vec<ObservedEntry>,
    ) -> FixtureScanSnapshot {
        FixtureScanSnapshot::new(
            scope,
            Side::A,
            scope.observation_for(Side::A),
            revision,
            entries,
        )
        .unwrap()
    }
    #[test]
    fn unchanged_version_retained_modify_and_history_reimport() {
        let scope = scope();
        let mut store = FixtureVersionStore::new(&scope, Side::A);
        let a = entry("a", "object-a", 'a', None);
        store
            .reconcile(&scope, Side::A, &snap(&scope, 1, vec![a.clone()]))
            .unwrap();
        let v1 = store.current().unwrap().entries()[0].version_id().clone();
        store
            .reconcile(&scope, Side::A, &snap(&scope, 2, vec![a]))
            .unwrap();
        assert_eq!(store.history().len(), 1);
        assert_eq!(store.current().unwrap().entries()[0].version_id(), &v1);
        store
            .reconcile(
                &scope,
                Side::A,
                &snap(&scope, 3, vec![entry("a", "object-a", 'b', Some(5))]),
            )
            .unwrap();
        assert_eq!(store.history().len(), 2);
        let v2 = &store.current().unwrap().entries()[0];
        assert_eq!(v2.base_revision(), Some(&v1));
        assert_eq!(v2.size_bytes(), Some(0));
        assert_eq!(
            FixtureVersionStore::import_fixture(&scope, Side::A, store.export_fixture()).unwrap(),
            store
        );
    }
    #[test]
    fn absence_and_rename_never_delete_history() {
        let scope = scope();
        let mut store = FixtureVersionStore::new(&scope, Side::A);
        store
            .reconcile(
                &scope,
                Side::A,
                &snap(&scope, 1, vec![entry("old", "object-a", 'a', None)]),
            )
            .unwrap();
        store
            .reconcile(
                &scope,
                Side::A,
                &snap(&scope, 2, vec![entry("new", "object-a", 'a', None)]),
            )
            .unwrap();
        assert_eq!(
            store.current().unwrap().entries()[0].name().segments(),
            &["new"]
        );
        assert_eq!(store.current().unwrap().entries()[0].base_revision(), None); // no rename authority
        assert_eq!(store.history().len(), 2);
        store
            .reconcile(&scope, Side::A, &snap(&scope, 3, vec![]))
            .unwrap();
        assert!(store.current().unwrap().entries().is_empty());
        assert_eq!(store.history().len(), 2);
    }
    #[test]
    fn stale_wrong_scope_and_invalid_import_refused_atomically() {
        let scope = scope();
        let mut store = FixtureVersionStore::new(&scope, Side::A);
        let s = snap(&scope, 1, vec![entry("a", "object-a", 'a', None)]);
        store.reconcile(&scope, Side::A, &s).unwrap();
        let initial = store.clone();
        assert_eq!(store.reconcile(&scope, Side::A, &s), Err(IndexError::Stale));
        assert_eq!(store.reconcile(&scope, Side::B, &s), Err(IndexError::Scope));
        assert_eq!(store, initial);
        let mut invalid_revision = store.export_fixture();
        invalid_revision.history[0].observed_revision = 2;
        assert_eq!(
            FixtureVersionStore::import_fixture(&scope, Side::A, invalid_revision),
            Err(IndexError::InvalidHistory)
        );
        let mut state = store.export_fixture();
        state.history[0].version = FileVersion::new(
            RelativeName::new(&["a"]).unwrap(),
            id("v-1"),
            Some(id("missing")),
            EntryKind::File,
            Some(0),
            Some(Digest::new(&"a".repeat(64)).unwrap()),
        )
        .unwrap();
        assert_eq!(
            FixtureVersionStore::import_fixture(&scope, Side::A, state),
            Err(IndexError::InvalidHistory)
        );
        assert_eq!(
            FixtureVersionStore::import_fixture(&scope, Side::B, store.export_fixture()),
            Err(IndexError::Scope)
        );
    }
}
