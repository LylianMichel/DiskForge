//! Shared synthetic S19 harness helpers; not a production module.
use super::{
    conflict_review::AcknowledgedFixtureBase,
    fixture_scope::{FixtureEndpoint, FixtureShareScope, Side},
    sync_contract::{
        Digest, Direction, EntryKind, FileVersion, FixturePair, FixturePolicy, Identifier,
        Manifest, RelativeName,
    },
};
pub fn id(s: &str) -> Identifier {
    Identifier::new(s).unwrap()
}
pub fn name() -> RelativeName {
    RelativeName::new(&["fixture.txt"]).unwrap()
}
pub fn v(local_id: &str, parent: Option<&str>, size: u64, hash: char) -> FileVersion {
    v_named("fixture.txt", local_id, parent, size, hash)
}
pub fn v_named(
    n: &str,
    local_id: &str,
    parent: Option<&str>,
    size: u64,
    hash: char,
) -> FileVersion {
    FileVersion::new(
        RelativeName::new(&[n]).unwrap(),
        id(local_id),
        parent.map(id),
        EntryKind::File,
        Some(size),
        Some(Digest::new(&hash.to_string().repeat(64)).unwrap()),
    )
    .unwrap()
}
pub fn scope(a: u64, b: u64, d: Direction) -> FixtureShareScope {
    FixtureShareScope::new(
        id("fixture-share"),
        FixtureEndpoint::new(id("device-a"), id("folder-a"), a).unwrap(),
        FixtureEndpoint::new(id("device-b"), id("folder-b"), b).unwrap(),
        FixturePolicy::new(d),
    )
    .unwrap()
}
pub fn pair(
    scope: &FixtureShareScope,
    a: Vec<FileVersion>,
    b: Vec<FileVersion>,
    complete_a: bool,
    complete_b: bool,
) -> FixturePair {
    let o_a = scope.observation_for(Side::A);
    let o_b = scope.observation_for(Side::B);
    FixturePair::new(
        Manifest::new(o_a.share_id, o_a.device_id, o_a.generation, complete_a, a).unwrap(),
        Manifest::new(o_b.share_id, o_b.device_id, o_b.generation, complete_b, b).unwrap(),
        scope.policy(),
    )
    .unwrap()
}
pub fn base(d: Direction) -> AcknowledgedFixtureBase {
    let s = scope(1, 1, d);
    let p = pair(
        &s,
        vec![v("a1", None, 18, 'a')],
        vec![v("b1", None, 18, 'a')],
        true,
        true,
    );
    AcknowledgedFixtureBase::from_fixture_ack(&s, &p, 7, &name(), true, true).unwrap()
}
pub fn conflict(d: Direction) -> (FixtureShareScope, FixturePair, AcknowledgedFixtureBase) {
    let s = scope(2, 3, d);
    let p = pair(
        &s,
        vec![v("v2", Some("a1"), 20, 'b')],
        vec![v("v2", Some("b1"), 21, 'c')],
        true,
        true,
    );
    (s, p, base(d))
}
