//! #116 Pure exclusion/rename/purge model using an abstract parent graph.
//! No filesystem traversal, DB, IPC or operation. All observations synthetic.
use crate::{
    index::{valid_id, FixtureSnapshot, IndexError, MetadataRow, ScopeIndex},
    request::{Provenance, ScopeStamp},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryRef {
    pub id: String,
    pub root_id: String,
    pub parent: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visit {
    Allowed,
    Excluded,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyError {
    InvalidGraph,
    WrongScope,
    UnknownParent,
    Unconfirmed,
    UnknownEntry,
    Index(IndexError),
}
impl From<IndexError> for PolicyError {
    fn from(e: IndexError) -> Self {
        Self::Index(e)
    }
}

#[derive(Clone)]
pub struct ExclusionPolicy {
    scope: ScopeStamp,
    dirs: BTreeMap<String, DirectoryRef>,
    excluded: BTreeSet<String>,
}
impl ExclusionPolicy {
    pub fn new_fixture(
        scope: ScopeStamp,
        dirs: Vec<DirectoryRef>,
        excluded: Vec<String>,
    ) -> Result<Self, PolicyError> {
        if !scope.valid() {
            return Err(PolicyError::WrongScope);
        }
        let mut map = BTreeMap::new();
        for d in dirs {
            if d.root_id != scope.root_id
                || !valid_id(&d.id)
                || d.parent
                    .as_ref()
                    .is_some_and(|p| !valid_id(p) || p == &d.id)
                || map.insert(d.id.clone(), d).is_some()
            {
                return Err(PolicyError::InvalidGraph);
            }
        }
        let count = excluded.len();
        let ex: BTreeSet<_> = excluded.into_iter().collect();
        if ex.len() != count || ex.iter().any(|e| !map.contains_key(e)) {
            return Err(PolicyError::InvalidGraph);
        }
        // Validate abstract graph only; no child directory is opened or read.
        for id in map.keys() {
            let mut cursor = Some(id.as_str());
            let mut seen = BTreeSet::new();
            while let Some(c) = cursor {
                if !seen.insert(c) || seen.len() > 128 {
                    return Err(PolicyError::InvalidGraph);
                }
                let n = map.get(c).ok_or(PolicyError::InvalidGraph)?;
                cursor = n.parent.as_deref();
            }
        }
        Ok(Self {
            scope,
            dirs: map,
            excluded: ex,
        })
    }
    pub fn visit_directory(&self, scope: &ScopeStamp, id: &str) -> Visit {
        if scope != &self.scope {
            return Visit::Unknown;
        }
        let mut cursor = Some(id);
        while let Some(c) = cursor {
            let Some(d) = self.dirs.get(c) else {
                return Visit::Unknown;
            };
            if self.excluded.contains(c) {
                return Visit::Excluded;
            }
            cursor = d.parent.as_deref();
        }
        Visit::Allowed
    }
    pub fn include_row(&self, scope: &ScopeStamp, row: &MetadataRow) -> Visit {
        if scope != &self.scope || row.root_id != scope.root_id {
            return Visit::Unknown;
        }
        row.parent_id
            .as_deref()
            .map_or(Visit::Allowed, |p| self.visit_directory(scope, p))
    }
    /// Fake enumeration trace; descendants of excluded IDs never enter
    /// visited trace. In production policy must run before OS directory open.
    pub fn fixture_visit_trace(&self) -> Vec<String> {
        let mut pending: Vec<_> = self
            .dirs
            .values()
            .filter(|n| n.parent.is_none())
            .map(|n| n.id.clone())
            .collect();
        let mut visited = Vec::new();
        while let Some(id) = pending.pop() {
            if self.visit_directory(&self.scope, &id) != Visit::Allowed {
                continue;
            }
            pending.extend(
                self.dirs
                    .values()
                    .filter(|n| n.parent.as_deref() == Some(&id))
                    .map(|n| n.id.clone()),
            );
            visited.push(id);
        }
        visited.sort();
        visited
    }
}

pub struct ScopedProjection {
    index: ScopeIndex,
    policy: ExclusionPolicy,
}
impl ScopedProjection {
    pub fn new_fixture(policy: ExclusionPolicy) -> Result<Self, PolicyError> {
        Ok(Self {
            index: ScopeIndex::new_fixture(policy.scope.clone())?,
            policy,
        })
    }
    pub fn enable_fixture(&mut self, scope: &ScopeStamp) -> Result<(), PolicyError> {
        Ok(self.index.enable_fixture(scope)?)
    }
    pub fn read_fixture(
        &self,
        scope: &ScopeStamp,
    ) -> Result<Option<&FixtureSnapshot>, PolicyError> {
        Ok(self.index.read_fixture(scope)?)
    }
    pub fn install_fixture(&mut self, mut snapshot: FixtureSnapshot) -> Result<(), PolicyError> {
        if snapshot.scope != self.policy.scope {
            return Err(PolicyError::WrongScope);
        }
        // For fixture integrity, unknown parents are not silently treated as excluded.
        if snapshot
            .rows
            .iter()
            .any(|row| self.policy.include_row(&snapshot.scope, row) == Visit::Unknown)
        {
            return Err(PolicyError::UnknownParent);
        }
        snapshot
            .rows
            .retain(|row| self.policy.include_row(&snapshot.scope, row) == Visit::Allowed);
        Ok(self.index.install_fixture(snapshot)?)
    }
    /// Synthetic policy revision change revokes old visibility. No auto-rebuild.
    pub fn replace_policy_fixture(&mut self, policy: ExclusionPolicy) -> Result<(), PolicyError> {
        if policy.scope.exclusion_revision <= self.policy.scope.exclusion_revision {
            return Err(PolicyError::WrongScope);
        }
        self.index.advance_fixture(policy.scope.clone())?;
        self.policy = policy;
        Ok(())
    }
    /// Synthetic purge: erase rows and disable, advance version so late callbacks
    /// cannot resurrect it. No actual FS/DB operation.
    pub fn purge_fixture(&mut self, next: ScopeStamp) -> Result<(), PolicyError> {
        if next.generation <= self.policy.scope.generation {
            return Err(PolicyError::WrongScope);
        }
        self.index.advance_fixture(next.clone())?;
        self.policy.scope = next;
        Ok(())
    }
    /// Synthetic observation of file rename only, not a way to rename. The
    /// marker is a fixture claim; production needs trusted #113 evidence.
    /// Directory/unknown-parent changes should invalidate/reconcile, not inspect.
    pub fn observe_rename_fixture(
        &mut self,
        old: &ScopeStamp,
        next: ScopeStamp,
        entry_id: &str,
        new_row: MetadataRow,
        published_fixture: bool,
    ) -> Result<(), PolicyError> {
        if !published_fixture {
            return Err(PolicyError::Unconfirmed);
        }
        if old != &self.policy.scope
            || next.root_id != old.root_id
            || next.generation <= old.generation
            || next.exclusion_revision != old.exclusion_revision
            || !next.valid()
        {
            return Err(PolicyError::WrongScope);
        }
        let Some(snapshot) = self.index.read_fixture(old)?.cloned() else {
            return Err(PolicyError::UnknownEntry);
        };
        // Cached/partial metadata cannot be mutated as if live.
        if snapshot.provenance != Provenance::Live || !snapshot.complete {
            return Err(PolicyError::Unconfirmed);
        }
        if new_row.entry_id != entry_id
            || !new_row.valid(&next)
            || !snapshot.rows.iter().any(|r| {
                r.entry_id == entry_id && r.size == new_row.size && r.mtime == new_row.mtime
            })
        {
            self.purge_fixture(next)?;
            return Err(PolicyError::UnknownEntry);
        }
        let mut staged_policy = self.policy.clone();
        staged_policy.scope = next.clone();
        let mut rows = snapshot.rows;
        rows.retain(|r| r.entry_id != entry_id);
        match staged_policy.include_row(&next, &new_row) {
            Visit::Unknown => {
                self.purge_fixture(next)?;
                return Err(PolicyError::UnknownParent);
            }
            Visit::Allowed => rows.push(new_row),
            Visit::Excluded => {} // do not inspect destination to reconstruct metadata.
        }
        let mut staged = ScopeIndex::new_fixture(next.clone())?;
        staged.enable_fixture(&next)?;
        if let Err(e) = staged.install_fixture(FixtureSnapshot {
            scope: next.clone(),
            provenance: Provenance::Live,
            complete: true,
            rows,
        }) {
            self.purge_fixture(next)?;
            return Err(e.into());
        }
        self.index = staged;
        self.policy = staged_policy;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(g: u64, x: u64) -> ScopeStamp {
        ScopeStamp {
            root_id: "R1".into(),
            generation: g,
            exclusion_revision: x,
        }
    }
    fn dir(id: &str, parent: Option<&str>) -> DirectoryRef {
        DirectoryRef {
            id: id.into(),
            root_id: "R1".into(),
            parent: parent.map(str::to_owned),
        }
    }
    fn dirs() -> Vec<DirectoryRef> {
        vec![
            dir("Private", None),
            dir("PrivateChild", Some("Private")),
            dir("PrivateOld", None),
            dir("Docs", None),
        ]
    }
    fn row(id: &str, parent: &str) -> MetadataRow {
        MetadataRow {
            root_id: "R1".into(),
            entry_id: id.into(),
            parent_id: Some(parent.into()),
            display_name: "a.txt".into(),
            extension: Some("txt".into()),
            size: Some(3),
            mtime: None,
        }
    }
    fn snap(s: ScopeStamp, rows: Vec<MetadataRow>) -> FixtureSnapshot {
        FixtureSnapshot {
            scope: s,
            provenance: Provenance::Live,
            complete: true,
            rows,
        }
    }
    fn policy(s: ScopeStamp, ex: Vec<String>) -> ExclusionPolicy {
        ExclusionPolicy::new_fixture(s, dirs(), ex).unwrap()
    }
    #[test]
    fn prune_excluded_subtree_before_fake_visit_and_not_name_prefix() {
        let s = scope(1, 1);
        let p = policy(s.clone(), vec!["Private".into()]);
        assert_eq!(p.fixture_visit_trace(), vec!["Docs", "PrivateOld"]);
        assert_eq!(p.visit_directory(&s, "PrivateChild"), Visit::Excluded);
        assert_eq!(p.visit_directory(&s, "PrivateOld"), Visit::Allowed);
        assert_eq!(p.visit_directory(&s, "Unknown"), Visit::Unknown);
        assert_eq!(p.visit_directory(&scope(2, 1), "Docs"), Visit::Unknown);
    }
    #[test]
    fn reject_cycles_wrong_roots_unknown_exclusions() {
        let s = scope(1, 1);
        assert!(ExclusionPolicy::new_fixture(
            s.clone(),
            vec![dir("a", Some("b")), dir("b", Some("a"))],
            vec![]
        )
        .is_err());
        let mut wrong = dir("b", None);
        wrong.root_id = "R2".into();
        assert!(ExclusionPolicy::new_fixture(s.clone(), vec![wrong], vec![]).is_err());
        assert!(ExclusionPolicy::new_fixture(s, dirs(), vec!["unknown".into()]).is_err());
    }
    #[test]
    fn exclusions_revision_and_purge_invalidate_old_rows_and_callbacks() {
        let s = scope(1, 1);
        let mut m =
            ScopedProjection::new_fixture(policy(s.clone(), vec!["Private".into()])).unwrap();
        m.enable_fixture(&s).unwrap();
        m.install_fixture(snap(
            s.clone(),
            vec![row("a", "PrivateChild"), row("b", "PrivateOld")],
        ))
        .unwrap();
        assert_eq!(
            m.read_fixture(&s)
                .unwrap()
                .unwrap()
                .rows
                .iter()
                .map(|r| r.entry_id.as_str())
                .collect::<Vec<_>>(),
            vec!["b"]
        );
        let s2 = scope(2, 2);
        m.replace_policy_fixture(policy(s2.clone(), vec!["PrivateOld".into()]))
            .unwrap();
        assert!(m
            .install_fixture(snap(s.clone(), vec![row("a", "Docs")]))
            .is_err());
        assert_eq!(
            m.read_fixture(&s2),
            Err(PolicyError::Index(IndexError::OptInOff))
        );
        m.enable_fixture(&s2).unwrap();
        let s3 = scope(3, 2);
        m.purge_fixture(s3.clone()).unwrap();
        m.enable_fixture(&s3).unwrap();
        assert!(m.install_fixture(snap(s2, vec![row("b", "Docs")])).is_err());
        assert_eq!(m.read_fixture(&s3), Ok(None));
    }
    #[test]
    fn confirmed_rename_same_id_revision_and_excluded_destination() {
        let s = scope(1, 1);
        let mut m =
            ScopedProjection::new_fixture(policy(s.clone(), vec!["Private".into()])).unwrap();
        m.enable_fixture(&s).unwrap();
        m.install_fixture(snap(s.clone(), vec![row("a", "Docs")]))
            .unwrap();
        let s2 = scope(2, 1);
        let mut renamed = row("a", "Docs");
        renamed.display_name = "b.txt".into();
        assert_eq!(
            m.observe_rename_fixture(&s, s2.clone(), "a", renamed.clone(), false),
            Err(PolicyError::Unconfirmed)
        );
        assert_eq!(
            m.read_fixture(&s).unwrap().unwrap().rows[0].display_name,
            "a.txt"
        );
        m.observe_rename_fixture(&s, s2.clone(), "a", renamed, true)
            .unwrap();
        assert!(m.read_fixture(&s).is_err());
        assert_eq!(
            m.read_fixture(&s2).unwrap().unwrap().rows[0].display_name,
            "b.txt"
        );
        let s3 = scope(3, 1);
        m.observe_rename_fixture(&s2, s3.clone(), "a", row("a", "PrivateChild"), true)
            .unwrap();
        assert!(m.read_fixture(&s3).unwrap().unwrap().rows.is_empty());
    }
    #[test]
    fn changed_metadata_on_rename_invalidates_scope() {
        let s = scope(1, 1);
        let mut m = ScopedProjection::new_fixture(policy(s.clone(), vec![])).unwrap();
        m.enable_fixture(&s).unwrap();
        m.install_fixture(snap(s.clone(), vec![row("a", "Docs")]))
            .unwrap();
        let mut changed = row("a", "Docs");
        changed.size = Some(4);
        let next = scope(2, 1);
        assert_eq!(
            m.observe_rename_fixture(&s, next.clone(), "a", changed, true),
            Err(PolicyError::UnknownEntry)
        );
        assert!(m.read_fixture(&s).is_err());
        assert_eq!(
            m.read_fixture(&next),
            Err(PolicyError::Index(IndexError::OptInOff))
        );
    }
    #[test]
    fn unknown_destination_invalidates_instead_of_showing_old_name() {
        let s = scope(1, 1);
        let mut m = ScopedProjection::new_fixture(policy(s.clone(), vec![])).unwrap();
        m.enable_fixture(&s).unwrap();
        m.install_fixture(snap(s.clone(), vec![row("a", "Docs")]))
            .unwrap();
        let s2 = scope(2, 1);
        assert_eq!(
            m.observe_rename_fixture(&s, s2.clone(), "a", row("a", "Unknown"), true),
            Err(PolicyError::UnknownParent)
        );
        assert!(m.read_fixture(&s).is_err());
        assert!(m.read_fixture(&s2).is_err());
    }
}
