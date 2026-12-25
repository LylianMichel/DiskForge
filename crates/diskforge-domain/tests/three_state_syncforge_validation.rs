//! Three isolated logical fixture scenarios, not three devices or VM tests.
//! Scope replacement models generation invalidation, not an actual revocation
//! service. Complete observations authorize only comparison, never file I/O.
use diskforge_domain::syncforge::{
    fixture_scope::{FixtureEndpoint, FixtureShareScope, Side},
    index_observation::{
        BoundaryEvidence, FixtureMetadata, FixtureScanSnapshot, IndexError, LinkObservation,
        ObservedEntry,
    },
    index_session::FixtureIndexSession,
    sync_contract::{Digest, Direction, EntryKind, FixturePolicy, Identifier, RelativeName},
};

fn id(value: &str) -> Identifier {
    Identifier::new(value).unwrap()
}
fn scope(generation: u64) -> FixtureShareScope {
    FixtureShareScope::new(
        id("three-state-fixture"),
        FixtureEndpoint::new(id("node-a"), id("folder-a"), generation).unwrap(),
        FixtureEndpoint::new(id("node-b"), id("folder-b"), generation).unwrap(),
        FixturePolicy::new(Direction::AToB),
    )
    .unwrap()
}
fn metadata() -> FixtureMetadata {
    FixtureMetadata {
        object_id: id("fixture-object"),
        kind: EntryKind::File,
        size_bytes: Some(3),
        modified_utc: Some(1),
        boundary: BoundaryEvidence {
            inside_selected_root: true,
            volume_matches: true,
            ancestors_no_follow: true,
            ordinary_attributes: true,
            link: LinkObservation::AbsentVerified,
            file_link_count: Some(1),
        },
    }
}
fn name() -> RelativeName {
    RelativeName::new(&["fixture.txt"]).unwrap()
}
fn digest() -> Digest {
    // SHA-shaped synthetic evidence, not a hash of a real filesystem object.
    Digest::new(&"a".repeat(64)).unwrap()
}
fn complete(scope: &FixtureShareScope, side: Side) -> FixtureScanSnapshot {
    let entry = ObservedEntry::new(name(), metadata(), Some(digest())).unwrap();
    FixtureScanSnapshot::new(scope, side, scope.observation_for(side), 1, vec![entry]).unwrap()
}

#[test]
fn three_state_fixture_1_exact_complete_observation_dry_run_only() {
    let scope = scope(1);
    let snapshot = complete(&scope, Side::A);
    let mut session = FixtureIndexSession::new(scope.clone(), Side::A);
    let ticket = session.request_rescan().unwrap().unwrap();
    session.reconcile(&ticket, &snapshot).unwrap();
    let manifest = session.reconciled_manifest().unwrap();
    assert!(manifest.complete());
    assert_eq!(manifest.entries()[0].size_bytes(), Some(3));
    assert_eq!(manifest.entries()[0].hash(), Some(&digest()));
    assert!(!scope.permits_observation(Side::B, snapshot.observation()));
    assert!(scope.policy().dry_run());
    assert!(!scope.policy().allows_remote_delete());
    assert!(!session.can_apply());
}

#[test]
fn three_state_fixture_2_scope_replacement_requires_fresh_observation() {
    let old = scope(1);
    let mut old_session = FixtureIndexSession::new(old.clone(), Side::A);
    let old_ticket = old_session.request_rescan().unwrap().unwrap();
    let old_snapshot = complete(&old, Side::A);
    old_session.reconcile(&old_ticket, &old_snapshot).unwrap();
    assert!(old_session.reconciled_manifest().is_ok());
    // Logical revocation: explicitly discard the fixture session. There is
    // no production grant store or live scope-revocation API in this module.
    drop(old_session);
    let new = scope(2);
    let mut session = FixtureIndexSession::new(new.clone(), Side::A);
    assert!(matches!(
        session.reconciled_manifest(),
        Err(IndexError::Stale)
    ));
    assert!(!new.permits_observation(Side::A, old_snapshot.observation()));
    assert_eq!(
        session.reconcile(&old_ticket, &old_snapshot),
        Err(IndexError::Scope)
    );
    assert!(session.history().is_empty());
    assert!(matches!(
        session.reconciled_manifest(),
        Err(IndexError::Stale)
    ));
    let ticket = session.request_rescan().unwrap().unwrap();
    let snapshot = complete(&new, Side::A);
    session.reconcile(&ticket, &snapshot).unwrap();
    assert!(session.reconciled_manifest().unwrap().complete());
    assert_ne!(old_snapshot.observation(), snapshot.observation());
    assert_eq!(
        session.reconcile(&old_ticket, &old_snapshot),
        Err(IndexError::Scope)
    );
    assert!(session.reconciled_manifest().unwrap().complete());
    assert!(!session.can_apply());
}

#[test]
fn three_state_fixture_3_missing_or_unknown_evidence_never_reconciles() {
    let scope = scope(3);
    let mut session = FixtureIndexSession::new(scope.clone(), Side::A);
    let _ticket = session.request_rescan().unwrap().unwrap();
    assert_eq!(
        ObservedEntry::new(name(), metadata(), None),
        Err(IndexError::Measurement)
    );
    let mut unknown_size = metadata();
    unknown_size.size_bytes = None;
    assert_eq!(
        ObservedEntry::new(name(), unknown_size, Some(digest())),
        Err(IndexError::Measurement)
    );
    let mut unknown_link = metadata();
    unknown_link.boundary.file_link_count = None;
    assert_eq!(
        ObservedEntry::new(name(), unknown_link, Some(digest())),
        Err(IndexError::Boundary)
    );
    let mut wrong_observation = scope.observation_for(Side::B);
    wrong_observation.generation = 0;
    assert_eq!(
        FixtureScanSnapshot::new(&scope, Side::A, wrong_observation, 1, vec![]),
        Err(IndexError::Scope)
    );
    assert!(matches!(
        session.reconciled_manifest(),
        Err(IndexError::Stale)
    ));
    assert!(session.history().is_empty());
    assert!(!session.can_apply());
}
