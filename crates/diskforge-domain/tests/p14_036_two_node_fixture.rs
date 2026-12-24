//! Two logical nodes only, reused S15 domain policy (not LAN).
use diskforge_domain::syncforge::{fixture_scope, sync_contract};
use fixture_scope::{FixtureEndpoint, FixtureShareScope, Side};
use sync_contract::{Direction, FixturePolicy, Identifier};
fn id(s: &str) -> Identifier {
    Identifier::new(s).unwrap()
}
#[test]
fn two_distinct_fixture_nodes_and_no_real_authority() {
    let scope = FixtureShareScope::new(
        id("fixture-share"),
        FixtureEndpoint::new(id("device-a"), id("root-a"), 3).unwrap(),
        FixtureEndpoint::new(id("device-b"), id("root-b"), 4).unwrap(),
        FixturePolicy::new(Direction::Bidirectional),
    )
    .unwrap();
    let a = scope.observation_for(Side::A);
    let b = scope.observation_for(Side::B);
    assert!(scope.permits_observation(Side::A, &a));
    assert!(scope.permits_observation(Side::B, &b));
    assert!(!scope.permits_observation(Side::A, &b));
    assert!(!scope.can_apply());
    let mut stale = a.clone();
    stale.generation = 2;
    assert!(!scope.permits_observation(Side::A, &stale));
}
