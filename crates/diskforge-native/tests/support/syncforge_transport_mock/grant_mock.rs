//! Pure per-pair/per-folder fixture decision. EligibleFixture is not authority.
use super::fixture_scope::{FixtureObservation, FixtureShareScope, Side};
use super::pairing_mock::MockPairing;
use super::sync_contract::{Direction, Identifier, MAX_SAFE_INTEGER};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Intent {
    Metadata,
    SendFromFolder,
    ReceiveIntoFolder,
    Delete,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MockGrant {
    pub pair_id: Identifier,
    pub requester: Identifier,
    pub local_side: Side,
    pub folder: FixtureObservation,
    pub revision: u64,
    pub expires_tick: u64,
    pub metadata: bool,
    pub send: bool,
    pub receive: bool,
    pub revoked: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MockRequest {
    pub pair_id: Identifier,
    pub requester: Identifier,
    pub folder: FixtureObservation,
    pub revision: u64,
    pub intent: Intent,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureDecision {
    EligibleFixtureOnly,
    InactivePair,
    ExpiredOrRevoked,
    ScopeMismatch,
    StaleRevision,
    Direction,
    Denied,
    DeleteDisabled,
}
pub fn decide(
    pair: &MockPairing,
    scope: &FixtureShareScope,
    grant: &MockGrant,
    req: &MockRequest,
    tick: u64,
) -> FixtureDecision {
    use FixtureDecision::{
        DeleteDisabled, Denied, EligibleFixtureOnly, ExpiredOrRevoked, InactivePair, ScopeMismatch,
        StaleRevision,
    };
    let e = pair.expected();
    if !pair.active_fixture(tick, req.revision) {
        return InactivePair;
    }
    if grant.revoked
        || grant.expires_tick == 0
        || grant.expires_tick > MAX_SAFE_INTEGER
        || tick >= grant.expires_tick
    {
        return ExpiredOrRevoked;
    }
    if grant.revision != req.revision || grant.revision != e.policy_revision {
        return StaleRevision;
    }
    let local = scope.observation_for(grant.local_side);
    let remote = scope.observation_for(match grant.local_side {
        Side::A => Side::B,
        Side::B => Side::A,
    });
    if e.pair_id != req.pair_id
        || grant.pair_id != req.pair_id
        || req.requester != e.peer_device
        || grant.requester != req.requester
        || remote.device_id != e.peer_device
        || local.device_id != e.local_device
        || local.share_id != e.share_id
        || grant.folder != req.folder
        || !scope.permits_observation(grant.local_side, &req.folder)
    {
        return ScopeMismatch;
    }
    if req.intent == Intent::Delete {
        return DeleteDisabled;
    }
    let direction = scope.policy().direction();
    let direction_ok = match (direction, grant.local_side, req.intent) {
        (_, _, Intent::Metadata) => true,
        (Direction::Bidirectional, _, _) => true,
        (Direction::AToB, Side::A, Intent::SendFromFolder)
        | (Direction::AToB, Side::B, Intent::ReceiveIntoFolder)
        | (Direction::BToA, Side::B, Intent::SendFromFolder)
        | (Direction::BToA, Side::A, Intent::ReceiveIntoFolder) => true,
        _ => false,
    };
    if !direction_ok {
        return FixtureDecision::Direction;
    }
    let allowed = match req.intent {
        Intent::Metadata => grant.metadata,
        Intent::SendFromFolder => grant.send,
        Intent::ReceiveIntoFolder => grant.receive,
        Intent::Delete => false,
    };
    if allowed {
        EligibleFixtureOnly
    } else {
        Denied
    }
}
#[cfg(test)]
mod tests {
    use super::super::pairing_mock::{ExpectedPair, MockHandshake, TlsObservation};
    use super::*;
    use diskforge_domain::syncforge::fixture_scope::FixtureEndpoint;
    use diskforge_domain::syncforge::sync_contract::FixturePolicy;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn context(direction: Direction) -> (MockPairing, FixtureShareScope, MockGrant, MockRequest) {
        let e = ExpectedPair {
            pair_id: id("fixture-pair"),
            local_device: id("fixture-a"),
            peer_device: id("fixture-b"),
            share_id: id("fixture-share"),
            nonce: id("fixture-nonce"),
            fingerprint_label: id("fixture-fp-b"),
            policy_revision: 1,
            expires_tick: 10,
        };
        let h = MockHandshake {
            schema_version: 1,
            pair_id: e.pair_id.clone(),
            sender_device: e.peer_device.clone(),
            recipient_device: e.local_device.clone(),
            share_id: e.share_id.clone(),
            nonce: e.nonce.clone(),
            fingerprint_label: e.fingerprint_label.clone(),
            policy_revision: 1,
            local_confirmed: true,
            peer_confirmed: true,
            tls: TlsObservation::SimulatedMutualVerified,
        };
        let mut pair = MockPairing::new(e).unwrap();
        pair.observe(&h, 1).unwrap();
        let scope = FixtureShareScope::new(
            id("fixture-share"),
            FixtureEndpoint::new(id("fixture-a"), id("folder-a"), 1).unwrap(),
            FixtureEndpoint::new(id("fixture-b"), id("folder-b"), 1).unwrap(),
            FixturePolicy::new(direction),
        )
        .unwrap();
        let folder = scope.observation_for(Side::A);
        let grant = MockGrant {
            pair_id: id("fixture-pair"),
            requester: id("fixture-b"),
            local_side: Side::A,
            folder: folder.clone(),
            revision: 1,
            expires_tick: 8,
            metadata: true,
            send: true,
            receive: true,
            revoked: false,
        };
        let req = MockRequest {
            pair_id: id("fixture-pair"),
            requester: id("fixture-b"),
            folder,
            revision: 1,
            intent: Intent::SendFromFolder,
        };
        (pair, scope, grant, req)
    }
    #[test]
    fn direction_grants_and_no_apply() {
        let (p, s, g, r) = context(Direction::AToB);
        assert_eq!(
            decide(&p, &s, &g, &r, 2),
            FixtureDecision::EligibleFixtureOnly
        );
        assert!(!p.can_apply());
        let receiver = MockRequest {
            intent: Intent::ReceiveIntoFolder,
            ..r.clone()
        };
        assert_eq!(decide(&p, &s, &g, &receiver, 2), FixtureDecision::Direction);
        let (p, s, g, r) = context(Direction::BToA);
        assert_eq!(decide(&p, &s, &g, &r, 2), FixtureDecision::Direction);
        assert_eq!(
            decide(
                &p,
                &s,
                &g,
                &MockRequest {
                    intent: Intent::ReceiveIntoFolder,
                    ..r
                },
                2
            ),
            FixtureDecision::EligibleFixtureOnly
        );
    }
    #[test]
    fn foreign_folder_pair_device_generation_refused() {
        let (p, s, g, r) = context(Direction::AToB);
        for bad in [
            MockRequest {
                requester: id("fixture-x"),
                ..r.clone()
            },
            MockRequest {
                pair_id: id("other-pair"),
                ..r.clone()
            },
            MockRequest {
                folder: FixtureObservation {
                    generation: 2,
                    ..r.folder.clone()
                },
                ..r.clone()
            },
            MockRequest {
                folder: FixtureObservation {
                    folder_id: id("other-folder"),
                    ..r.folder.clone()
                },
                ..r.clone()
            },
        ] {
            assert_eq!(decide(&p, &s, &g, &bad, 2), FixtureDecision::ScopeMismatch)
        }
    }
    #[test]
    fn revoke_expiry_revision_and_denied() {
        let (mut p, s, g, r) = context(Direction::Bidirectional);
        assert_eq!(decide(&p, &s, &g, &r, 8), FixtureDecision::ExpiredOrRevoked);
        assert_eq!(
            decide(
                &p,
                &s,
                &MockGrant {
                    revoked: true,
                    ..g.clone()
                },
                &r,
                2
            ),
            FixtureDecision::ExpiredOrRevoked
        );
        assert_eq!(
            decide(
                &p,
                &s,
                &MockGrant {
                    revision: 2,
                    ..g.clone()
                },
                &r,
                2
            ),
            FixtureDecision::StaleRevision
        );
        assert_eq!(
            decide(
                &p,
                &s,
                &MockGrant {
                    send: false,
                    ..g.clone()
                },
                &r,
                2
            ),
            FixtureDecision::Denied
        );
        assert_eq!(
            decide(
                &p,
                &s,
                &g,
                &MockRequest {
                    intent: Intent::Delete,
                    ..r.clone()
                },
                2
            ),
            FixtureDecision::DeleteDisabled
        );
        p.revoke();
        assert_eq!(decide(&p, &s, &g, &r, 2), FixtureDecision::InactivePair)
    }
}
