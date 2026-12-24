use super::{
    common::*,
    fixture_scope::{FixtureShareScope, Side},
    sync_contract::Direction,
    tombstone_review::{
        review_tombstone, FixtureTombstoneObservation, TombstoneError, TombstoneFinding,
    },
};
const D: Direction = Direction::Bidirectional;
fn tomb(s: &FixtureShareScope) -> FixtureTombstoneObservation {
    FixtureTombstoneObservation {
        side: Side::A,
        scope: s.observation_for(Side::A),
        name: name(),
        base_local_version: id("a1"),
        policy_revision: 7,
        event_id: id("fixture-explicit-1"),
        explicitly_confirmed_local: true,
    }
}
#[test]
fn explicit_local_tombstone_held_even_if_peer_unchanged() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b1", None, 18, 'a')], true, true);
    let result = review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)).unwrap();
    assert_eq!(result, TombstoneFinding::HoldForReview);
    assert!(!result.may_propagate());
    assert!(!result.can_apply());
}
#[test]
fn peer_edit_preserved_as_conflict() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b2", Some("b1"), 22, 'c')], true, true);
    let result = review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)).unwrap();
    assert_eq!(result, TombstoneFinding::ConflictPreservePeer);
    assert!(!result.may_propagate());
    assert_eq!(p.b().entries()[0].size_bytes(), Some(22));
}
#[test]
fn plain_absence_never_explicit_deletion() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b1", None, 18, 'a')], true, true);
    let mut t = tomb(&s);
    t.explicitly_confirmed_local = false;
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &t),
        Err(TombstoneError::Unconfirmed)
    );
}
#[test]
fn scope_base_and_policy_revision_must_match() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b1", None, 18, 'a')], true, true);
    let mut t = tomb(&s);
    t.scope.generation = 1;
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &t),
        Err(TombstoneError::StaleScope)
    );
    let mut t = tomb(&s);
    t.base_local_version = id("other");
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &t),
        Err(TombstoneError::BaseMismatch)
    );
    let mut t = tomb(&s);
    t.policy_revision = 6;
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &t),
        Err(TombstoneError::Revision)
    );
}
#[test]
fn missing_in_partial_manifest_and_still_present_refused() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b1", None, 18, 'a')], false, true);
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)),
        Err(TombstoneError::Incomplete)
    );
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b1", None, 18, 'a')],
        true,
        true,
    );
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)),
        Err(TombstoneError::StillPresent)
    );
}
#[test]
fn unknown_peer_and_unknown_lineage_never_propagate() {
    let s = scope(2, 3, D);
    let b = base(D);
    for peer in [vec![], vec![v("b2", Some("other"), 22, 'c')]] {
        let p = pair(&s, vec![], peer, true, true);
        let result = review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)).unwrap();
        assert_eq!(result, TombstoneFinding::Unknown);
        assert!(!result.may_propagate());
    }
}
#[test]
fn contradictory_peer_refused() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(&s, vec![], vec![v("b1", None, 22, 'c')], true, true);
    assert_eq!(
        review_tombstone(&s, &p, 7, 7, &name(), &b, &tomb(&s)),
        Err(TombstoneError::ContradictoryPeerVersion)
    );
}
