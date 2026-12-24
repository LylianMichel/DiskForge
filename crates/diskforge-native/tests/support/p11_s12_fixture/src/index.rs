//! #115 Pure, opt-in per-scope synthetic metadata model.
//! NOT a second DiskForge index, persistence, scanner, filesystem or authority.
use crate::request::{Provenance, ScopeStamp, FIXTURE_ROW_LIMIT};
use std::collections::BTreeSet;

const SAFE: u64 = 9_007_199_254_740_991;
const MAX_DATE: i64 = 253_402_300_800;
const MAX_METADATA_BYTES: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataRow {
    pub root_id: String,
    pub entry_id: String,
    pub parent_id: Option<String>,
    pub display_name: String,
    pub extension: Option<String>,
    pub size: Option<u64>,
    pub mtime: Option<i64>,
}
pub(crate) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub(crate) fn valid_text(s: &str, max: usize) -> bool {
    !s.is_empty()&&s.len()<=max&&!s.chars().any(|c|c.is_control()||matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
impl MetadataRow {
    pub(crate) fn valid(&self, scope: &ScopeStamp) -> bool {
        self.root_id == scope.root_id
            && valid_id(&self.entry_id)
            && self
                .parent_id
                .as_ref()
                .is_none_or(|p| valid_id(p) && p != &self.entry_id)
            && valid_text(&self.display_name, 32768)
            && !self.display_name.contains(['/', '\\'])
            && !matches!(self.display_name.as_str(), "." | "..")
            && self
                .extension
                .as_ref()
                .is_none_or(|e| valid_text(e, 128) && !e.contains(['/', '\\', '.', ':']))
            && self.size.is_none_or(|v| v <= SAFE)
            && self.mtime.is_none_or(|v| (0..=MAX_DATE).contains(&v))
    }
    fn text_bytes(&self) -> usize {
        self.root_id.len()
            + self.entry_id.len()
            + self.parent_id.as_ref().map_or(0, String::len)
            + self.display_name.len()
            + self.extension.as_ref().map_or(0, String::len)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixtureSnapshot {
    pub scope: ScopeStamp,
    pub provenance: Provenance,
    pub complete: bool,
    pub rows: Vec<MetadataRow>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexError {
    InvalidScope,
    Stale,
    OptInOff,
    Partial,
    InvalidRow,
    Duplicate,
    Limit,
}
pub struct ScopeIndex {
    pub(crate) scope: ScopeStamp,
    pub(crate) enabled: bool,
    pub(crate) snapshot: Option<FixtureSnapshot>,
}
impl ScopeIndex {
    pub fn new_fixture(scope: ScopeStamp) -> Result<Self, IndexError> {
        if !scope.valid() {
            return Err(IndexError::InvalidScope);
        }
        Ok(Self {
            scope,
            enabled: false,
            snapshot: None,
        })
    }
    /// Fixture choice only; production requires native opt-in. No write.
    pub fn enable_fixture(&mut self, scope: &ScopeStamp) -> Result<(), IndexError> {
        if scope != &self.scope {
            return Err(IndexError::Stale);
        }
        self.enabled = true;
        Ok(())
    }
    pub fn read_fixture(&self, scope: &ScopeStamp) -> Result<Option<&FixtureSnapshot>, IndexError> {
        if scope != &self.scope {
            return Err(IndexError::Stale);
        }
        if !self.enabled {
            return Err(IndexError::OptInOff);
        }
        Ok(self.snapshot.as_ref())
    }
    /// Validation and replacement in memory only. Cached rows retain
    /// provenance; they do not prove current access or disk content.
    pub fn install_fixture(&mut self, snapshot: FixtureSnapshot) -> Result<(), IndexError> {
        if snapshot.scope != self.scope {
            return Err(IndexError::Stale);
        }
        if !self.enabled {
            return Err(IndexError::OptInOff);
        }
        if !snapshot.complete || snapshot.provenance == Provenance::Partial {
            return Err(IndexError::Partial);
        }
        if snapshot.rows.len() as u64 > FIXTURE_ROW_LIMIT {
            return Err(IndexError::Limit);
        }
        let mut ids = BTreeSet::new();
        let mut bytes = 0usize;
        for row in &snapshot.rows {
            if !row.valid(&self.scope) {
                return Err(IndexError::InvalidRow);
            }
            if !ids.insert(&row.entry_id) {
                return Err(IndexError::Duplicate);
            }
            bytes = bytes
                .checked_add(row.text_bytes())
                .ok_or(IndexError::Limit)?;
            if bytes > MAX_METADATA_BYTES {
                return Err(IndexError::Limit);
            }
        }
        self.snapshot = Some(snapshot);
        Ok(())
    }
    /// Scope change invalidates prior rows/counts; re-enable only as an
    /// explicit fixture choice. No relation to a real root picker.
    pub fn advance_fixture(&mut self, new_scope: ScopeStamp) -> Result<(), IndexError> {
        if !new_scope.valid() || new_scope.root_id != self.scope.root_id {
            return Err(IndexError::InvalidScope);
        }
        if new_scope.generation < self.scope.generation
            || new_scope.exclusion_revision < self.scope.exclusion_revision
            || new_scope == self.scope
        {
            return Err(IndexError::Stale);
        }
        self.scope = new_scope;
        self.snapshot = None;
        self.enabled = false;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(crate) fn scope(root: &str, g: u64) -> ScopeStamp {
        ScopeStamp {
            root_id: root.into(),
            generation: g,
            exclusion_revision: 1,
        }
    }
    pub(crate) fn row(root: &str, id: &str) -> MetadataRow {
        MetadataRow {
            root_id: root.into(),
            entry_id: id.into(),
            parent_id: None,
            display_name: "café.txt".into(),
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
    #[test]
    fn opt_in_default_off_and_scope_isolation() {
        let a = scope("R1", 1);
        let b = scope("R2", 1);
        let mut x = ScopeIndex::new_fixture(a.clone()).unwrap();
        let y = ScopeIndex::new_fixture(b.clone()).unwrap();
        assert_eq!(
            x.install_fixture(snap(a.clone(), vec![row("R1", "a")])),
            Err(IndexError::OptInOff)
        );
        assert_eq!(x.enable_fixture(&b), Err(IndexError::Stale));
        x.enable_fixture(&a).unwrap();
        x.install_fixture(snap(a.clone(), vec![row("R1", "a")]))
            .unwrap();
        assert_eq!(y.read_fixture(&b), Err(IndexError::OptInOff));
        assert_eq!(x.read_fixture(&b), Err(IndexError::Stale));
        assert_eq!(x.read_fixture(&a).unwrap().unwrap().rows.len(), 1);
    }
    #[test]
    fn bad_rows_or_duplicate_keep_previous_snapshot() {
        let a = scope("R1", 1);
        let mut x = ScopeIndex::new_fixture(a.clone()).unwrap();
        x.enable_fixture(&a).unwrap();
        x.install_fixture(snap(a.clone(), vec![row("R1", "a")]))
            .unwrap();
        let before = x.read_fixture(&a).unwrap().unwrap().clone();
        assert_eq!(
            x.install_fixture(snap(a.clone(), vec![row("R2", "b")])),
            Err(IndexError::InvalidRow)
        );
        assert_eq!(
            x.install_fixture(snap(a.clone(), vec![row("R1", "a"), row("R1", "a")])),
            Err(IndexError::Duplicate)
        );
        let mut bad = row("R1", "b");
        bad.display_name = "../fake".into();
        assert_eq!(
            x.install_fixture(snap(a.clone(), vec![bad])),
            Err(IndexError::InvalidRow)
        );
        assert_eq!(*x.read_fixture(&a).unwrap().unwrap(), before);
    }
    #[test]
    fn partial_not_installable_and_cached_keeps_provenance() {
        let a = scope("R1", 1);
        let mut x = ScopeIndex::new_fixture(a.clone()).unwrap();
        x.enable_fixture(&a).unwrap();
        let mut p = snap(a.clone(), vec![row("R1", "a")]);
        p.complete = false;
        assert_eq!(x.install_fixture(p), Err(IndexError::Partial));
        let mut cached = snap(a.clone(), vec![row("R1", "a")]);
        cached.provenance = Provenance::Cached;
        x.install_fixture(cached).unwrap();
        assert_eq!(
            x.read_fixture(&a).unwrap().unwrap().provenance,
            Provenance::Cached
        );
    }
    #[test]
    fn stale_generation_never_restores_rows_and_represents_unknown() {
        let a = scope("R1", 1);
        let b = scope("R1", 2);
        let mut x = ScopeIndex::new_fixture(a.clone()).unwrap();
        x.enable_fixture(&a).unwrap();
        let mut unknown = row("R1", "a");
        unknown.size = None;
        x.install_fixture(snap(a.clone(), vec![unknown])).unwrap();
        assert_eq!(x.read_fixture(&a).unwrap().unwrap().rows[0].size, None);
        x.advance_fixture(b.clone()).unwrap();
        assert_eq!(x.read_fixture(&a), Err(IndexError::Stale));
        x.enable_fixture(&b).unwrap();
        assert_eq!(
            x.install_fixture(snap(a, vec![row("R1", "old")])),
            Err(IndexError::Stale)
        );
        assert_eq!(x.read_fixture(&b), Ok(None));
    }
}
