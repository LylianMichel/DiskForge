//! End-to-end synthetic protocol recipe, never a transport or native-effect test.
use super::{
    encode_fixture, exchange::tests::setup, preview, wire::tests::fixture, ConflictReason,
    ProtocolError, RefusalCode, WireBody, WireRefusal, PROTOCOL_VERSION,
};
use diskforge_domain::syncforge::sync_contract::Direction;

#[test]
fn gate_two_complete_equal_indexes_produce_no_effect_and_no_transfer_intent() {
    let mut x = setup(Direction::Bidirectional);
    let a = encode_fixture(&fixture("a", "b")).unwrap();
    let b = encode_fixture(&fixture("b", "a")).unwrap();
    x.accept_fixture(&a).unwrap();
    x.accept_fixture(&b).unwrap();
    let view = preview(&x.finish().unwrap(), 0).unwrap();
    assert!(view.no_effect() && !view.can_apply());
    assert_eq!(view.estimated_bytes, 0);
    assert!(view.candidates.is_empty() && view.conflicts.is_empty() && view.refusals.is_empty());
    assert_eq!(a, encode_fixture(&fixture("a", "b")).unwrap());
    assert_eq!(b, encode_fixture(&fixture("b", "a")).unwrap());
}

#[test]
fn gate_protocol_version_hostile_path_and_refusal_make_no_plan() {
    let mut x = setup(Direction::Bidirectional);
    let mut invalid = fixture("a", "b");
    invalid.schema_version = PROTOCOL_VERSION + 1;
    assert_eq!(
        x.accept_fixture(&serde_json::to_vec(&invalid).unwrap()),
        Err(ProtocolError::Version)
    );
    let mut hostile = fixture("a", "b");
    if let WireBody::Manifest(m) = &mut hostile.body {
        m.entries[0].segments = vec!["..".into(), "extérieur".into()];
    }
    assert_eq!(
        x.accept_fixture(&serde_json::to_vec(&hostile).unwrap()),
        Err(ProtocolError::Path)
    );
    let mut denied = fixture("a", "b");
    denied.body = WireBody::Refusal(WireRefusal {
        code: RefusalCode::Permission,
    });
    assert_eq!(
        x.accept_fixture(&encode_fixture(&denied).unwrap()),
        Err(ProtocolError::Refusal)
    );
    // The other valid side is not evidence that the refused index is absent.
    x.accept_fixture(&encode_fixture(&fixture("b", "a")).unwrap())
        .unwrap();
    assert!(matches!(x.finish(), Err(ProtocolError::Incomplete)));
}

#[test]
fn gate_contradictory_file_versions_are_conflict_never_transfer() {
    let mut a = fixture("a", "b");
    if let WireBody::Manifest(m) = &mut a.body {
        m.entries[0].version_id = "v-b".into();
        m.entries[0].sha256_fixture_label = Some("c".repeat(64));
    }
    let mut x = setup(Direction::AToB);
    x.accept_fixture(&encode_fixture(&a).unwrap()).unwrap();
    x.accept_fixture(&encode_fixture(&fixture("b", "a")).unwrap())
        .unwrap();
    let plan = preview(&x.finish().unwrap(), 1024).unwrap();
    assert!(plan.no_effect() && !plan.can_apply());
    assert!(plan.candidates.is_empty());
    assert_eq!(plan.conflicts.len(), 1);
    assert_eq!(
        plan.conflicts[0].reason,
        ConflictReason::VersionEvidenceMismatch
    );
}
