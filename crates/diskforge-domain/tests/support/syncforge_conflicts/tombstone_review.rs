//! P14-028: represent a synthetic explicit local deletion observation ONLY.
//! Absence is never deletion. No delete flag, remote operation, purge or autorisation.
use super::conflict_review::{
    check_inputs, find_exact, known_file, same_content, AcknowledgedFixtureBase, ReviewError,
};
use super::fixture_scope::{FixtureObservation, FixtureShareScope, Side};
use super::sync_contract::{FixturePair, Identifier, RelativeName, MAX_SAFE_INTEGER};

#[derive(Clone, Debug)]
pub struct FixtureTombstoneObservation {
    pub side: Side,
    pub scope: FixtureObservation,
    pub name: RelativeName,
    pub base_local_version: Identifier,
    pub policy_revision: u64,
    /// Synthetic event reference and explicit local confirmation only. This is
    /// never a consent token, device grant or evidence of real deletion.
    pub event_id: Identifier,
    pub explicitly_confirmed_local: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TombstoneError {
    Review(ReviewError),
    StaleScope,
    Unconfirmed,
    Revision,
    BaseMismatch,
    StillPresent,
    Ambiguous,
    Incomplete,
    ContradictoryPeerVersion,
}
impl From<ReviewError> for TombstoneError {
    fn from(e: ReviewError) -> Self {
        Self::Review(e)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TombstoneFinding {
    HoldForReview,
    ConflictPreservePeer,
    Unknown,
}
impl TombstoneFinding {
    pub fn may_propagate(self) -> bool {
        false
    }
    pub fn can_apply(self) -> bool {
        false
    }
}

pub fn review_tombstone(
    scope: &FixtureShareScope,
    pair: &FixturePair,
    expected_revision: u64,
    observed_revision: u64,
    name: &RelativeName,
    base: &AcknowledgedFixtureBase,
    tombstone: &FixtureTombstoneObservation,
) -> Result<TombstoneFinding, TombstoneError> {
    check_inputs(scope, pair, expected_revision, observed_revision)?;
    base.check(scope, expected_revision, name)?;
    if !tombstone.explicitly_confirmed_local {
        return Err(TombstoneError::Unconfirmed);
    }
    if tombstone.policy_revision != expected_revision
        || !(1..=MAX_SAFE_INTEGER).contains(&expected_revision)
    {
        return Err(TombstoneError::Revision);
    }
    if !scope.permits_observation(tombstone.side, &tombstone.scope) || &tombstone.name != name {
        return Err(TombstoneError::StaleScope);
    }
    if &tombstone.base_local_version != base.version(tombstone.side).version_id() {
        return Err(TombstoneError::BaseMismatch);
    }
    if !pair.a().complete() || !pair.b().complete() {
        return Err(TombstoneError::Incomplete);
    }
    let (own, peer, peer_side) = match tombstone.side {
        Side::A => (pair.a(), pair.b(), Side::B),
        Side::B => (pair.b(), pair.a(), Side::A),
    };
    if find_exact(own.entries(), name)
        .map_err(|_| TombstoneError::Ambiguous)?
        .is_some()
    {
        return Err(TombstoneError::StillPresent);
    }
    let peer = match find_exact(peer.entries(), name).map_err(|_| TombstoneError::Ambiguous)? {
        Some(v) if known_file(v) => v,
        _ => return Ok(TombstoneFinding::Unknown),
    };
    let local_base_peer = base.version(peer_side);
    let unchanged = same_content(peer, local_base_peer)?;
    if peer.version_id() == local_base_peer.version_id() && !unchanged {
        return Err(TombstoneError::ContradictoryPeerVersion);
    }
    if unchanged {
        // Even a confirmed local observation does not propagate deletion.
        return Ok(TombstoneFinding::HoldForReview);
    }
    // Any different known peer content is conserved; if lineage is not directly
    // tied to the corroborated base, we cannot assert a historical modification.
    Ok(
        if peer.base_revision() == Some(local_base_peer.version_id()) {
            TombstoneFinding::ConflictPreservePeer
        } else {
            TombstoneFinding::Unknown
        },
    )
}
