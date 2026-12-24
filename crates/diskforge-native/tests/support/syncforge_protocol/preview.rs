//! Dry-run comparison only. Never transfer, read, overwrite, mkdir or delete.
use super::{folded, BlockEvidence, ExchangeResult, ProtocolError, ValidatedIndex};
use diskforge_domain::syncforge::{
    fixture_scope::Side,
    sync_contract::{
        Direction, EntryKind, FileVersion, Identifier, RelativeName, MAX_SAFE_INTEGER,
    },
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CandidateKind {
    NewFile,
    NewDirectory,
    SeparateVersionReview,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictReason {
    AmbiguousName,
    Hierarchy,
    DifferentKind,
    DivergentOrUnknownBase,
    VersionEvidenceMismatch,
    InconsistentBlocks,
    UnknownEvidence,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefusalReason {
    Direction,
    Quota,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewCandidate {
    pub name: RelativeName,
    pub source: Side,
    pub source_version: Identifier,
    pub destination_version: Option<Identifier>,
    pub kind: CandidateKind,
    /// Synthetic estimate only; no disk space reserved and no actual bytes.
    pub estimated_bytes: u64,
    /// None means unknown geometry/evidence, not zero missing.
    pub missing_blocks: Option<Vec<BlockEvidence>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewConflict {
    pub name: RelativeName,
    pub reason: ConflictReason,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewRefusal {
    pub name: RelativeName,
    pub reason: RefusalReason,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewPlan {
    pub pair_id: Identifier,
    pub policy_revision: u64,
    pub generation_a: u64,
    pub generation_b: u64,
    pub candidates: Vec<PreviewCandidate>,
    pub conflicts: Vec<PreviewConflict>,
    pub refusals: Vec<PreviewRefusal>,
    pub estimated_bytes: u64,
}
impl PreviewPlan {
    pub fn can_apply(&self) -> bool {
        false
    }
    pub fn no_effect(&self) -> bool {
        true
    }
}

fn allowed(direction: Direction, source: Side) -> bool {
    matches!(
        (direction, source),
        (Direction::AToB, Side::A) | (Direction::BToA, Side::B) | (Direction::Bidirectional, _)
    )
}
fn equal_content(a: &FileVersion, b: &FileVersion) -> bool {
    a.kind() == b.kind()
        && match a.kind() {
            EntryKind::Directory => true,
            EntryKind::File => {
                a.size_bytes().is_some()
                    && a.size_bytes() == b.size_bytes()
                    && a.hash().is_some()
                    && a.hash() == b.hash()
            }
        }
}
type IndexMap<'a> = BTreeMap<Vec<String>, &'a FileVersion>;
fn entries(index: &ValidatedIndex) -> IndexMap<'_> {
    index
        .manifest()
        .entries()
        .iter()
        .map(|entry| (folded(entry.name()), entry))
        .collect()
}
fn has_file(map: &IndexMap<'_>, name: &[String]) -> bool {
    map.get(name)
        .is_some_and(|entry| entry.kind() == EntryKind::File)
}
fn hierarchy_conflict(path: &[String], a: &IndexMap<'_>, b: &IndexMap<'_>) -> bool {
    (1..path.len()).any(|i| has_file(a, &path[..i]) || has_file(b, &path[..i]))
        || ((has_file(a, path) || has_file(b, path))
            && a.keys()
                .chain(b.keys())
                .any(|other| other.len() > path.len() && other.starts_with(path)))
}
fn missing_blocks(
    source: &FileVersion,
    source_index: &ValidatedIndex,
    destination: Option<(&FileVersion, &ValidatedIndex)>,
) -> Option<Vec<BlockEvidence>> {
    let source_blocks = source_index.blocks(source.name())?;
    match destination {
        None => Some(source_blocks.to_vec()),
        Some((target, index)) => {
            let existing = index.blocks(target.name())?;
            Some(
                source_blocks
                    .iter()
                    .filter(|block| !existing.contains(block))
                    .cloned()
                    .collect(),
            )
        }
    }
}
fn candidate(
    source: &FileVersion,
    source_index: &ValidatedIndex,
    side: Side,
    destination: Option<(&FileVersion, &ValidatedIndex)>,
    kind: CandidateKind,
) -> Result<PreviewCandidate, ConflictReason> {
    let (estimated_bytes, missing_blocks) = if source.kind() == EntryKind::Directory {
        (0, None)
    } else {
        let size = source.size_bytes().ok_or(ConflictReason::UnknownEvidence)?;
        if source.hash().is_none() {
            return Err(ConflictReason::UnknownEvidence);
        }
        let missing = missing_blocks(source, source_index, destination);
        if destination.is_some() && missing.as_ref().is_some_and(|blocks| blocks.is_empty()) {
            // Distinct full digest with no missing blocks is contradictory or
            // insufficient evidence. Never claim zero bytes/success here.
            return Err(ConflictReason::InconsistentBlocks);
        }
        let estimate = match &missing {
            None => size,
            Some(evidence) => evidence
                .iter()
                .try_fold(0u64, |sum, block| sum.checked_add(block.size_bytes()))
                .ok_or(ConflictReason::InconsistentBlocks)?,
        };
        (estimate, missing)
    };
    Ok(PreviewCandidate {
        name: source.name().clone(),
        source: side,
        source_version: source.version_id().clone(),
        destination_version: destination.map(|(entry, _)| entry.version_id().clone()),
        kind,
        estimated_bytes,
        missing_blocks,
    })
}

pub fn preview(
    exchange: &ExchangeResult,
    max_estimated_bytes: u64,
) -> Result<PreviewPlan, ProtocolError> {
    if max_estimated_bytes > MAX_SAFE_INTEGER {
        return Err(ProtocolError::Revision);
    }
    let a = entries(exchange.a());
    let b = entries(exchange.b());
    let keys: BTreeSet<_> = a.keys().chain(b.keys()).cloned().collect();
    let mut plan = PreviewPlan {
        pair_id: exchange.pair_id().clone(),
        policy_revision: exchange.policy_revision(),
        generation_a: exchange.a().manifest().generation(),
        generation_b: exchange.b().manifest().generation(),
        candidates: vec![],
        conflicts: vec![],
        refusals: vec![],
        estimated_bytes: 0,
    };
    for path in keys {
        let va = a.get(&path).copied();
        let vb = b.get(&path).copied();
        let name = va.or(vb).expect("union").name().clone();
        let conflict = |reason| PreviewConflict {
            name: name.clone(),
            reason,
        };
        if hierarchy_conflict(&path, &a, &b) {
            plan.conflicts.push(conflict(ConflictReason::Hierarchy));
            continue;
        }
        let (source, index, side, destination, kind) = match (va, vb) {
            (Some(left), Some(right)) => {
                if left.name() != right.name() {
                    plan.conflicts.push(conflict(ConflictReason::AmbiguousName));
                    continue;
                }
                if left.kind() != right.kind() {
                    plan.conflicts.push(conflict(ConflictReason::DifferentKind));
                    continue;
                }
                if equal_content(left, right) {
                    continue;
                }
                if left.version_id() == right.version_id() {
                    plan.conflicts
                        .push(conflict(ConflictReason::VersionEvidenceMismatch));
                    continue;
                }
                let a_changed = left.base_revision() == Some(right.version_id());
                let b_changed = right.base_revision() == Some(left.version_id());
                match (a_changed, b_changed) {
                    (true, false) => (
                        left,
                        exchange.a(),
                        Side::A,
                        Some((right, exchange.b())),
                        CandidateKind::SeparateVersionReview,
                    ),
                    (false, true) => (
                        right,
                        exchange.b(),
                        Side::B,
                        Some((left, exchange.a())),
                        CandidateKind::SeparateVersionReview,
                    ),
                    _ => {
                        plan.conflicts
                            .push(conflict(ConflictReason::DivergentOrUnknownBase));
                        continue;
                    }
                }
            }
            (Some(left), None) => (
                left,
                exchange.a(),
                Side::A,
                None,
                if left.kind() == EntryKind::Directory {
                    CandidateKind::NewDirectory
                } else {
                    CandidateKind::NewFile
                },
            ),
            (None, Some(right)) => (
                right,
                exchange.b(),
                Side::B,
                None,
                if right.kind() == EntryKind::Directory {
                    CandidateKind::NewDirectory
                } else {
                    CandidateKind::NewFile
                },
            ),
            (None, None) => unreachable!("union"),
        };
        if !allowed(exchange.policy().direction(), side) {
            plan.refusals.push(PreviewRefusal {
                name,
                reason: RefusalReason::Direction,
            });
            continue;
        }
        match candidate(source, index, side, destination, kind) {
            Err(reason) => plan.conflicts.push(conflict(reason)),
            Ok(intent) => {
                if let Some(sum) = plan
                    .estimated_bytes
                    .checked_add(intent.estimated_bytes)
                    .filter(|n| *n <= max_estimated_bytes)
                {
                    plan.estimated_bytes = sum;
                    plan.candidates.push(intent);
                } else {
                    plan.refusals.push(PreviewRefusal {
                        name,
                        reason: RefusalReason::Quota,
                    });
                }
            }
        }
    }
    Ok(plan)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{
        encode_fixture, exchange::tests::setup, wire::tests::fixture, WireBlock, WireBody,
        WireEnvelope,
    };
    use super::*;
    pub(crate) fn exchange(
        a: WireEnvelope,
        b: WireEnvelope,
        direction: Direction,
    ) -> ExchangeResult {
        let mut exchange = setup(direction);
        exchange
            .accept_fixture(&encode_fixture(&a).unwrap())
            .unwrap();
        exchange
            .accept_fixture(&encode_fixture(&b).unwrap())
            .unwrap();
        exchange.finish().unwrap()
    }
    fn empty(wire: &mut WireEnvelope) {
        if let WireBody::Manifest(m) = &mut wire.body {
            m.entries.clear();
        }
    }
    #[test]
    fn identical_trees_zero_candidates_even_different_versions() {
        let result = exchange(
            fixture("a", "b"),
            fixture("b", "a"),
            Direction::Bidirectional,
        );
        let plan = preview(&result, 1000).unwrap();
        assert!(plan.no_effect() && !plan.can_apply());
        assert_eq!(plan.estimated_bytes, 0);
        assert!(
            plan.candidates.is_empty() && plan.conflicts.is_empty() && plan.refusals.is_empty()
        );
    }
    #[test]
    fn additions_missing_blocks_direction_and_quota() {
        let a = fixture("a", "b");
        let mut b = fixture("b", "a");
        empty(&mut b);
        let result = exchange(a, b, Direction::AToB);
        let plan = preview(&result, 7).unwrap();
        assert_eq!(plan.candidates.len(), 1);
        assert_eq!(plan.estimated_bytes, 7);
        assert_eq!(plan.candidates[0].kind, CandidateKind::NewFile);
        assert_eq!(
            plan.candidates[0].missing_blocks.as_ref().unwrap()[0].offset(),
            0
        );
        let refused = preview(&result, 6).unwrap();
        assert!(refused.candidates.is_empty());
        assert_eq!(refused.refusals[0].reason, RefusalReason::Quota);
        let mut a = fixture("a", "b");
        empty(&mut a);
        let result = exchange(a, fixture("b", "a"), Direction::AToB);
        let plan = preview(&result, 7).unwrap();
        assert_eq!(plan.refusals[0].reason, RefusalReason::Direction);
        assert!(plan.candidates.is_empty());
    }
    #[test]
    fn one_sided_lineage_is_review_only_with_synthetic_missing_block() {
        let mut a = fixture("a", "b");
        let mut b = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut a.body {
            let e = &mut m.entries[0];
            e.base_revision = Some("v-b".into());
            e.size_bytes = Some(14);
            e.sha256_fixture_label = Some("c".repeat(64));
            e.blocks.as_mut().unwrap().push(WireBlock {
                offset: 7,
                size_bytes: 7,
                sha256_fixture_label: "d".repeat(64),
            });
        }
        if let WireBody::Manifest(m) = &mut b.body {
            let e = &mut m.entries[0];
            e.size_bytes = Some(14);
            e.blocks.as_mut().unwrap().push(WireBlock {
                offset: 7,
                size_bytes: 7,
                sha256_fixture_label: "e".repeat(64),
            });
        }
        let result = exchange(a, b, Direction::AToB);
        let plan = preview(&result, 14).unwrap();
        assert_eq!(
            plan.candidates[0].kind,
            CandidateKind::SeparateVersionReview
        );
        assert_eq!(plan.estimated_bytes, 7);
        assert_eq!(
            plan.candidates[0].missing_blocks.as_ref().unwrap()[0].offset(),
            7
        );
        assert!(!plan.can_apply());
    }
    #[test]
    fn divergent_or_unknown_base_does_not_overwrite() {
        let mut a = fixture("a", "b");
        let b = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut a.body {
            m.entries[0].sha256_fixture_label = Some("c".repeat(64));
            m.entries[0].blocks = None;
        }
        let plan = preview(&exchange(a, b, Direction::Bidirectional), 100).unwrap();
        assert!(plan.candidates.is_empty());
        assert_eq!(
            plan.conflicts[0].reason,
            ConflictReason::DivergentOrUnknownBase
        );
    }
    #[test]
    fn different_digest_with_identical_block_evidence_refused() {
        let mut a = fixture("a", "b");
        let b = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut a.body {
            m.entries[0].sha256_fixture_label = Some("c".repeat(64));
            m.entries[0].base_revision = Some("v-b".into());
        }
        let plan = preview(&exchange(a, b, Direction::AToB), 100).unwrap();
        assert!(plan.candidates.is_empty());
        assert_eq!(plan.conflicts[0].reason, ConflictReason::InconsistentBlocks);
    }
}
