//! Local synthetic index observations for P14-010. No Path, IO, or root grant.
//! A complete fixture observation is a prerequisite for reconciliation, not
//! authority to scan a native filesystem or propagate edits.
use super::{
    fixture_scope::{FixtureObservation, FixtureShareScope, Side},
    sync_contract::{
        Digest, EntryKind, Error as ContractError, FileVersion, Identifier, Manifest, RelativeName,
        MAX_FIXTURE_ENTRIES, MAX_SAFE_INTEGER,
    },
};
use std::collections::BTreeSet;

pub const MAX_FIXTURE_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_FIXTURE_SCAN_BYTES: u64 = 4 * MAX_FIXTURE_FILE_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexError {
    Scope,
    Boundary,
    Measurement,
    Changed,
    Cancelled,
    HashFailed,
    Limit,
    Stale,
    InvalidHistory,
    Contract(ContractError),
}
impl From<ContractError> for IndexError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}

/// Descriptive, synthetic evidence only. Never resolve a supplied target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TargetScope {
    Inside,
    Outside,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkObservation {
    AbsentVerified,
    Symlink(TargetScope),
    Junction(TargetScope),
    OtherReparse,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundaryClassification {
    Ordinary,
    OutgoingLink,
    InternalLink,
    UnresolvedLink,
    ReparseOrUnknown,
    OutsideRoot,
    DifferentVolume,
    AncestorUncertain,
    UnsupportedAttributes,
    HardLinkOrUnknown,
}

/// Synthetic facts, eventually provided only by the approved native boundary.
/// Unknown, incomplete, or link/reparse evidence is refused even for known IDs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoundaryEvidence {
    pub inside_selected_root: bool,
    pub volume_matches: bool,
    pub ancestors_no_follow: bool,
    pub ordinary_attributes: bool,
    pub link: LinkObservation,
    pub file_link_count: Option<u32>,
}
impl BoundaryEvidence {
    pub fn classify(self, kind: EntryKind) -> BoundaryClassification {
        // Even a claimed target inside the scope is not traversable. Classify
        // synthetic evidence; never open/resolve/link a path.
        match self.link {
            LinkObservation::Symlink(TargetScope::Outside)
            | LinkObservation::Junction(TargetScope::Outside) => {
                return BoundaryClassification::OutgoingLink
            }
            LinkObservation::Symlink(TargetScope::Inside)
            | LinkObservation::Junction(TargetScope::Inside) => {
                return BoundaryClassification::InternalLink
            }
            LinkObservation::Symlink(TargetScope::Unknown)
            | LinkObservation::Junction(TargetScope::Unknown) => {
                return BoundaryClassification::UnresolvedLink
            }
            LinkObservation::OtherReparse | LinkObservation::Unknown => {
                return BoundaryClassification::ReparseOrUnknown
            }
            LinkObservation::AbsentVerified => {}
        }
        if !self.inside_selected_root {
            return BoundaryClassification::OutsideRoot;
        }
        if !self.volume_matches {
            return BoundaryClassification::DifferentVolume;
        }
        if !self.ancestors_no_follow {
            return BoundaryClassification::AncestorUncertain;
        }
        if !self.ordinary_attributes {
            return BoundaryClassification::UnsupportedAttributes;
        }
        if kind == EntryKind::File && self.file_link_count != Some(1) {
            return BoundaryClassification::HardLinkOrUnknown;
        }
        BoundaryClassification::Ordinary
    }
    pub fn validate(self, kind: EntryKind) -> Result<(), IndexError> {
        if self.classify(kind) != BoundaryClassification::Ordinary {
            return Err(IndexError::Boundary);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureMetadata {
    pub object_id: Identifier,
    pub kind: EntryKind,
    pub size_bytes: Option<u64>,
    pub modified_utc: Option<i64>,
    pub boundary: BoundaryEvidence,
}
impl FixtureMetadata {
    pub fn validate(&self) -> Result<(), IndexError> {
        self.boundary.validate(self.kind)?;
        if self
            .modified_utc
            .is_some_and(|t| t.unsigned_abs() > MAX_SAFE_INTEGER)
            || match self.kind {
                EntryKind::File => self.size_bytes.map_or(true, |s| s > MAX_FIXTURE_FILE_BYTES),
                EntryKind::Directory => self.size_bytes.is_some(),
            }
        {
            return Err(IndexError::Measurement);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedEntry {
    name: RelativeName,
    metadata: FixtureMetadata,
    hash: Option<Digest>,
}
impl ObservedEntry {
    pub fn new(
        name: RelativeName,
        metadata: FixtureMetadata,
        hash: Option<Digest>,
    ) -> Result<Self, IndexError> {
        metadata.validate()?;
        if (metadata.kind == EntryKind::File) != hash.is_some() {
            return Err(IndexError::Measurement);
        }
        Ok(Self {
            name,
            metadata,
            hash,
        })
    }
    pub fn name(&self) -> &RelativeName {
        &self.name
    }
    pub fn metadata(&self) -> &FixtureMetadata {
        &self.metadata
    }
    pub fn hash(&self) -> Option<&Digest> {
        self.hash.as_ref()
    }
}

/// Scope generation is the S15 synthetic grant generation; scan_revision is
/// independent. A failed/interrupted scan must never return this complete type.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureScanSnapshot {
    observation: FixtureObservation,
    scan_revision: u64,
    entries: Vec<ObservedEntry>,
}
impl FixtureScanSnapshot {
    pub fn new(
        scope: &FixtureShareScope,
        side: Side,
        observation: FixtureObservation,
        scan_revision: u64,
        entries: Vec<ObservedEntry>,
    ) -> Result<Self, IndexError> {
        if !scope.permits_observation(side, &observation) || scope.can_apply() {
            return Err(IndexError::Scope);
        }
        if !(1..=MAX_SAFE_INTEGER).contains(&scan_revision) || entries.len() > MAX_FIXTURE_ENTRIES {
            return Err(IndexError::Limit);
        }
        let mut objects = BTreeSet::new();
        let mut total = 0u64;
        let mut samples = Vec::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            entry.metadata.validate()?;
            if !objects.insert(entry.metadata.object_id.clone()) {
                return Err(IndexError::Boundary);
            }
            total = total
                .checked_add(entry.metadata.size_bytes.unwrap_or(0))
                .ok_or(IndexError::Limit)?;
            if total > MAX_FIXTURE_SCAN_BYTES {
                return Err(IndexError::Limit);
            }
            // Reuse the S15 Manifest constructor for name collisions, hierarchy,
            // type and complete evidence. Temporary labels are NOT versions.
            samples.push(FileVersion::new(
                entry.name.clone(),
                Identifier::new(&format!("sample-{scan_revision}-{i}"))?,
                None,
                entry.metadata.kind,
                entry.metadata.size_bytes,
                entry.hash.clone(),
            )?);
        }
        Manifest::new(
            observation.share_id.clone(),
            observation.device_id.clone(),
            scan_revision,
            true,
            samples,
        )?;
        Ok(Self {
            observation,
            scan_revision,
            entries,
        })
    }
    pub fn observation(&self) -> &FixtureObservation {
        &self.observation
    }
    pub fn scan_revision(&self) -> u64 {
        self.scan_revision
    }
    pub fn entries(&self) -> &[ObservedEntry] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ordinary() -> BoundaryEvidence {
        BoundaryEvidence {
            inside_selected_root: true,
            volume_matches: true,
            ancestors_no_follow: true,
            ordinary_attributes: true,
            link: LinkObservation::AbsentVerified,
            file_link_count: Some(1),
        }
    }
    #[test]
    fn external_internal_unknown_and_reparse_links_never_allowed() {
        let ordinary = ordinary();
        for (link, expected) in [
            (
                LinkObservation::Symlink(TargetScope::Outside),
                BoundaryClassification::OutgoingLink,
            ),
            (
                LinkObservation::Junction(TargetScope::Outside),
                BoundaryClassification::OutgoingLink,
            ),
            (
                LinkObservation::Symlink(TargetScope::Inside),
                BoundaryClassification::InternalLink,
            ),
            (
                LinkObservation::Junction(TargetScope::Inside),
                BoundaryClassification::InternalLink,
            ),
            (
                LinkObservation::Symlink(TargetScope::Unknown),
                BoundaryClassification::UnresolvedLink,
            ),
            (
                LinkObservation::Junction(TargetScope::Unknown),
                BoundaryClassification::UnresolvedLink,
            ),
            (
                LinkObservation::OtherReparse,
                BoundaryClassification::ReparseOrUnknown,
            ),
            (
                LinkObservation::Unknown,
                BoundaryClassification::ReparseOrUnknown,
            ),
        ] {
            let evidence = BoundaryEvidence { link, ..ordinary };
            assert_eq!(evidence.classify(EntryKind::File), expected);
            assert_eq!(
                evidence.validate(EntryKind::File),
                Err(IndexError::Boundary)
            );
            assert_eq!(
                evidence.validate(EntryKind::Directory),
                Err(IndexError::Boundary)
            );
        }
    }
    #[test]
    fn scope_volume_ancestor_and_hard_link_uncertainty_fail_closed() {
        let b = ordinary();
        for (evidence, expected) in [
            (
                BoundaryEvidence {
                    inside_selected_root: false,
                    ..b
                },
                BoundaryClassification::OutsideRoot,
            ),
            (
                BoundaryEvidence {
                    volume_matches: false,
                    ..b
                },
                BoundaryClassification::DifferentVolume,
            ),
            (
                BoundaryEvidence {
                    ancestors_no_follow: false,
                    ..b
                },
                BoundaryClassification::AncestorUncertain,
            ),
            (
                BoundaryEvidence {
                    ordinary_attributes: false,
                    ..b
                },
                BoundaryClassification::UnsupportedAttributes,
            ),
            (
                BoundaryEvidence {
                    file_link_count: None,
                    ..b
                },
                BoundaryClassification::HardLinkOrUnknown,
            ),
            (
                BoundaryEvidence {
                    file_link_count: Some(2),
                    ..b
                },
                BoundaryClassification::HardLinkOrUnknown,
            ),
        ] {
            assert_eq!(evidence.classify(EntryKind::File), expected);
            assert_eq!(
                evidence.validate(EntryKind::File),
                Err(IndexError::Boundary)
            );
        }
        assert_eq!(b.validate(EntryKind::File), Ok(()));
    }
    #[test]
    fn shared_relative_name_contract_refuses_hostile_components() {
        for name in [
            &["..", "x"][..],
            &["C:", "x"],
            &["a/b"],
            &["a\\b"],
            &["a:stream"],
            &["nul.txt"],
            &["a. "],
            &["a\u{202e}"],
        ] {
            assert!(RelativeName::new(name).is_err());
        }
    }
}
