//! P14-026: two *candidate labels* for review, not executable copy instructions.
//! No filesystem namespace or free space is queried or reserved.
use super::conflict_review::{detect, AcknowledgedFixtureBase, Review, ReviewError};
use super::fixture_scope::FixtureShareScope;
use super::sync_contract::{
    Direction, FixturePair, Identifier, RelativeName, MAX_FIXTURE_ENTRIES, MAX_SAFE_INTEGER,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalError {
    Review(ReviewError),
    NotConflict,
    Direction,
    NamespaceUnknown,
    Collision,
    SpaceUnknown,
    InsufficientSpace,
    Overflow,
}
impl From<ReviewError> for ProposalError {
    fn from(e: ReviewError) -> Self {
        Self::Review(e)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateLabel {
    pub label: String,
    pub version_id: Identifier,
    pub bytes: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DistinctCopyReview {
    pub a: CandidateLabel,
    pub b: CandidateLabel,
    pub estimated_required_bytes: u64,
}
impl DistinctCopyReview {
    pub fn can_apply(&self) -> bool {
        false
    }
    pub fn dry_run(&self) -> bool {
        true
    }
}

pub fn propose(
    scope: &FixtureShareScope,
    pair: &FixturePair,
    expected_revision: u64,
    observed_revision: u64,
    name: &RelativeName,
    base: &AcknowledgedFixtureBase,
    namespace_complete: bool,
    occupied_labels: &[RelativeName],
    available_bytes: Option<u64>,
) -> Result<DistinctCopyReview, ProposalError> {
    if detect(
        scope,
        pair,
        expected_revision,
        observed_revision,
        name,
        Some(base),
    )? != Review::ConcurrentConflict
    {
        return Err(ProposalError::NotConflict);
    }
    // A two-sided hypothetical review never widens the selected direction.
    if pair.policy().direction() != Direction::Bidirectional {
        return Err(ProposalError::Direction);
    }
    if !namespace_complete || occupied_labels.len() > MAX_FIXTURE_ENTRIES {
        return Err(ProposalError::NamespaceUnknown);
    }
    // We only propose labels in a flat synthetic namespace, not actual paths.
    // Unknown/non-ASCII aliases must be resolved by real policy before any future effects.
    if occupied_labels
        .iter()
        .any(|n| n.segments().len() != 1 || !n.segments()[0].is_ascii())
    {
        return Err(ProposalError::NamespaceUnknown);
    }
    let a = pair
        .a()
        .entries()
        .iter()
        .find(|e| e.name() == name)
        .ok_or(ProposalError::NotConflict)?;
    let b = pair
        .b()
        .entries()
        .iter()
        .find(|e| e.name() == name)
        .ok_or(ProposalError::NotConflict)?;
    let a_bytes = a.size_bytes().ok_or(ProposalError::SpaceUnknown)?;
    let b_bytes = b.size_bytes().ok_or(ProposalError::SpaceUnknown)?;
    let needed = a_bytes
        .checked_add(b_bytes)
        .filter(|n| *n <= MAX_SAFE_INTEGER)
        .ok_or(ProposalError::Overflow)?;
    let available = available_bytes
        .filter(|n| *n <= MAX_SAFE_INTEGER)
        .ok_or(ProposalError::SpaceUnknown)?;
    if available < needed {
        return Err(ProposalError::InsufficientSpace);
    }
    // Generated labels use validated identifier spelling and role prefix. The
    // names carry no filename/path and never become a reservation.
    let a_label = format!("fixture-conflict-a-{}", a.version_id().as_str());
    let b_label = format!("fixture-conflict-b-{}", b.version_id().as_str());
    let valid_a = RelativeName::new(&[&a_label]).map_err(|_| ProposalError::NamespaceUnknown)?;
    let valid_b = RelativeName::new(&[&b_label]).map_err(|_| ProposalError::NamespaceUnknown)?;
    let alias = |n: &RelativeName, label: &RelativeName| {
        n.segments()[0].eq_ignore_ascii_case(&label.segments()[0])
    };
    if alias(&valid_a, &valid_b)
        || occupied_labels
            .iter()
            .any(|n| alias(n, &valid_a) || alias(n, &valid_b))
    {
        return Err(ProposalError::Collision);
    }
    Ok(DistinctCopyReview {
        a: CandidateLabel {
            label: a_label,
            version_id: a.version_id().clone(),
            bytes: a_bytes,
        },
        b: CandidateLabel {
            label: b_label,
            version_id: b.version_id().clone(),
            bytes: b_bytes,
        },
        estimated_required_bytes: needed,
    })
}
