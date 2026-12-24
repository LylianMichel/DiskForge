use super::{
    common::*,
    conflict_review::{detect, AcknowledgedFixtureBase, Review, ReviewError},
    fixture_scope::Side,
    sync_contract::Direction,
};
const D: Direction = Direction::Bidirectional;

#[test]
fn different_same_local_id_across_devices_is_real_fixture_conflict() {
    let (s, p, b) = conflict(D);
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::ConcurrentConflict)
    );
}
#[test]
fn identical_known_content_converges_without_transfer_even_without_base() {
    let s = scope(2, 3, D);
    let p = pair(
        &s,
        vec![v("new-a", Some("a1"), 20, 'b')],
        vec![v("new-b", Some("b1"), 20, 'b')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), None),
        Ok(Review::IdenticalContent)
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&base(D))),
        Ok(Review::IdenticalContent)
    );
}
#[test]
fn changes_on_each_side_classified_symmetrically() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(
        &s,
        vec![v("a2", Some("a1"), 20, 'b')],
        vec![v("b1", None, 18, 'a')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::OneSideChanged(Side::A))
    );
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b2", Some("b1"), 20, 'b')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::OneSideChanged(Side::B))
    );
}
#[test]
fn missing_base_unknown_lineage_never_guess() {
    let (s, p, b) = conflict(D);
    assert_eq!(detect(&s, &p, 7, 7, &name(), None), Ok(Review::UnknownBase));
    let p = pair(
        &s,
        vec![v("a2", Some("old"), 20, 'b')],
        vec![v("b2", Some("b1"), 21, 'c')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::UnknownLineage)
    );
}
#[test]
fn incomplete_or_missing_or_case_alias_is_distinct() {
    let s = scope(2, 3, D);
    let b = base(D);
    let a = vec![v("a2", Some("a1"), 20, 'b')];
    let p = pair(&s, a.clone(), vec![], true, false);
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::UnknownIncomplete)
    );
    let p = pair(&s, a.clone(), vec![], true, true);
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::UnknownMissing)
    );
    let p = pair(
        &s,
        a,
        vec![v_named("FIXTURE.TXT", "b2", Some("b1"), 21, 'c')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Ok(Review::AmbiguousName)
    );
}
#[test]
fn contradictory_version_and_same_hash_wrong_size_refused() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(
        &s,
        vec![v("a1", None, 20, 'b')],
        vec![v("b2", Some("b1"), 20, 'b')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Err(ReviewError::ContradictoryVersion)
    );
    let p = pair(
        &s,
        vec![v("a2", Some("a1"), 20, 'd')],
        vec![v("b2", Some("b1"), 21, 'd')],
        true,
        true,
    );
    assert_eq!(
        detect(&s, &p, 7, 7, &name(), Some(&b)),
        Err(ReviewError::ContradictoryVersion)
    );
}
#[test]
fn generation_revision_and_direction_checked() {
    let (s, p, b) = conflict(D);
    assert_eq!(
        detect(&s, &p, 7, 8, &name(), Some(&b)),
        Err(ReviewError::Revision)
    );
    assert_eq!(
        detect(&scope(3, 3, D), &p, 7, 7, &name(), Some(&b)),
        Err(ReviewError::Scope)
    );
    assert_eq!(
        detect(&scope(2, 3, Direction::AToB), &p, 7, 7, &name(), Some(&b)),
        Err(ReviewError::Scope)
    );
}
#[test]
fn base_requires_two_acks_and_matching_content() {
    let s = scope(1, 1, D);
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b1", None, 18, 'a')],
        true,
        true,
    );
    assert!(matches!(
        AcknowledgedFixtureBase::from_fixture_ack(&s, &p, 7, &name(), true, false),
        Err(ReviewError::InvalidBase)
    ));
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b1", None, 19, 'b')],
        true,
        true,
    );
    assert!(matches!(
        AcknowledgedFixtureBase::from_fixture_ack(&s, &p, 7, &name(), true, true),
        Err(ReviewError::InvalidBase)
    ));
}
