use super::{
    common::*,
    distinct_copies::{propose, ProposalError},
    sync_contract::{Direction, RelativeName, MAX_SAFE_INTEGER},
};
const D: Direction = Direction::Bidirectional;
#[test]
fn distinct_labels_keep_both_and_have_no_effect() {
    let (s, p, b) = conflict(D);
    let result = propose(&s, &p, 7, 7, &name(), &b, true, &[], Some(41)).unwrap();
    assert_ne!(result.a.label, result.b.label);
    assert_eq!(
        (
            result.a.bytes,
            result.b.bytes,
            result.estimated_required_bytes
        ),
        (20, 21, 41)
    );
    assert!(result.dry_run());
    assert!(!result.can_apply());
    assert_eq!(p.a().entries()[0].size_bytes(), Some(20));
    assert_eq!(p.b().entries()[0].size_bytes(), Some(21));
}
#[test]
fn collision_casefold_unknown_namespace_and_nested_labels_refused() {
    let (s, p, b) = conflict(D);
    let occupied = [RelativeName::new(&["FIXTURE-CONFLICT-A-V2"]).unwrap()];
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &occupied, Some(41)),
        Err(ProposalError::Collision)
    );
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, false, &[], Some(41)),
        Err(ProposalError::NamespaceUnknown)
    );
    let nested = [RelativeName::new(&["dir", "file"]).unwrap()];
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &nested, Some(41)),
        Err(ProposalError::NamespaceUnknown)
    );
}
#[test]
fn low_unknown_and_overlarge_space_refused() {
    let (s, p, b) = conflict(D);
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &[], Some(40)),
        Err(ProposalError::InsufficientSpace)
    );
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &[], None),
        Err(ProposalError::SpaceUnknown)
    );
    assert_eq!(
        propose(
            &s,
            &p,
            7,
            7,
            &name(),
            &b,
            true,
            &[],
            Some(MAX_SAFE_INTEGER + 1)
        ),
        Err(ProposalError::SpaceUnknown)
    );
}
#[test]
fn sum_overflow_for_wire_limit_refused() {
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(
        &s,
        vec![v("a2", Some("a1"), MAX_SAFE_INTEGER, 'b')],
        vec![v("b2", Some("b1"), 1, 'c')],
        true,
        true,
    );
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &[], Some(MAX_SAFE_INTEGER)),
        Err(ProposalError::Overflow)
    );
}
#[test]
fn direction_and_nonconflict_refused() {
    let (s, p, b) = conflict(Direction::AToB);
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &[], Some(41)),
        Err(ProposalError::Direction)
    );
    let s = scope(2, 3, D);
    let b = base(D);
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b1", None, 18, 'a')],
        true,
        true,
    );
    assert_eq!(
        propose(&s, &p, 7, 7, &name(), &b, true, &[], Some(41)),
        Err(ProposalError::NotConflict)
    );
}
