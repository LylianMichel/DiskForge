//! Two index messages exchanged only as byte slices in memory. All identity,
//! consent and fingerprint labels are synthetic fixture expectations.
use super::{
    decode, fixture_fingerprint, valid_counter, MessageBody, ProtocolError, ValidatedIndex,
};
use diskforge_domain::syncforge::{
    fixture_scope::{FixtureObservation, FixtureShareScope, Side},
    sync_contract::{Direction, FixturePair, FixturePolicy, Identifier},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureConsent {
    pub approved: bool,
    pub index_exchange: bool,
    pub preview_send: bool,
    pub preview_receive: bool,
}

#[derive(Clone, Debug)]
pub struct FixturePeer {
    fingerprint_label: String,
    nonce: Identifier,
    index_generation: u64,
    consent: FixtureConsent,
}
impl FixturePeer {
    pub fn new(
        fingerprint_label: &str,
        nonce: &str,
        index_generation: u64,
        consent: FixtureConsent,
    ) -> Result<Self, ProtocolError> {
        if !fixture_fingerprint(fingerprint_label) {
            return Err(ProtocolError::Fingerprint);
        }
        if !valid_counter(index_generation) {
            return Err(ProtocolError::Revision);
        }
        Ok(Self {
            fingerprint_label: fingerprint_label.into(),
            nonce: Identifier::new(nonce)?,
            index_generation,
            consent,
        })
    }
}
pub struct FixtureExchange {
    scope: FixtureShareScope,
    pair_id: Identifier,
    policy_revision: u64,
    a: FixturePeer,
    b: FixturePeer,
    left: Option<ValidatedIndex>,
    right: Option<ValidatedIndex>,
}
pub struct ExchangeResult {
    pub(crate) pair: FixturePair,
    pub(crate) left: ValidatedIndex,
    pub(crate) right: ValidatedIndex,
    pub(crate) pair_id: Identifier,
    pub(crate) policy_revision: u64,
}
impl ExchangeResult {
    pub fn a(&self) -> &ValidatedIndex {
        &self.left
    }
    pub fn b(&self) -> &ValidatedIndex {
        &self.right
    }
    pub fn policy(&self) -> FixturePolicy {
        self.pair.policy()
    }
    pub fn pair_id(&self) -> &Identifier {
        &self.pair_id
    }
    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }
    pub fn can_apply(&self) -> bool {
        false
    }
}
impl FixtureExchange {
    pub fn new(
        scope: FixtureShareScope,
        pair_id: Identifier,
        policy_revision: u64,
        a: FixturePeer,
        b: FixturePeer,
    ) -> Result<Self, ProtocolError> {
        if !valid_counter(policy_revision) {
            return Err(ProtocolError::Revision);
        }
        if a.nonce == b.nonce {
            return Err(ProtocolError::Nonce);
        }
        if a.fingerprint_label == b.fingerprint_label {
            return Err(ProtocolError::Fingerprint);
        }
        let allowed_a_to_b = a.consent.preview_send && b.consent.preview_receive;
        let allowed_b_to_a = b.consent.preview_send && a.consent.preview_receive;
        let direction_ok = match scope.policy().direction() {
            Direction::AToB => allowed_a_to_b,
            Direction::BToA => allowed_b_to_a,
            Direction::Bidirectional => allowed_a_to_b && allowed_b_to_a,
        };
        if !a.consent.approved
            || !b.consent.approved
            || !a.consent.index_exchange
            || !b.consent.index_exchange
            || !direction_ok
        {
            return Err(ProtocolError::Permission);
        }
        Ok(Self {
            scope,
            pair_id,
            policy_revision,
            a,
            b,
            left: None,
            right: None,
        })
    }
    pub fn accept_fixture(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        let message = decode(bytes)?;
        let h = message.header;
        let a = self.scope.observation_for(Side::A);
        let b = self.scope.observation_for(Side::B);
        let (side, expected, other, peer, occupied) = if h.sender == a.device_id {
            (Side::A, a, b, &self.a, self.left.is_some())
        } else if h.sender == b.device_id {
            (Side::B, b, a, &self.b, self.right.is_some())
        } else {
            return Err(ProtocolError::Scope);
        };
        if h.pair != self.pair_id
            || h.recipient != other.device_id
            || h.share != expected.share_id
            || h.folder != expected.folder_id
        {
            return Err(ProtocolError::Scope);
        }
        if h.scope_generation != expected.generation || h.policy_revision != self.policy_revision {
            return Err(ProtocolError::Stale);
        }
        let observed = FixtureObservation {
            share_id: h.share,
            device_id: h.sender,
            folder_id: h.folder,
            generation: h.scope_generation,
        };
        if !self.scope.permits_observation(side, &observed) {
            return Err(ProtocolError::Scope);
        }
        if h.fingerprint_label != peer.fingerprint_label {
            return Err(ProtocolError::Fingerprint);
        }
        if h.nonce != peer.nonce || occupied {
            return Err(ProtocolError::Nonce);
        }
        let MessageBody::Manifest(index) = message.body else {
            return Err(ProtocolError::Refusal);
        };
        if index.manifest().generation() != peer.index_generation {
            return Err(ProtocolError::Stale);
        }
        if !index.manifest().complete() {
            return Err(ProtocolError::Incomplete);
        }
        // Commit in-memory observation only after all checks; a refused
        // message cannot overwrite an accepted side or consume the other.
        match side {
            Side::A => self.left = Some(index),
            Side::B => self.right = Some(index),
        }
        Ok(())
    }
    pub fn finish(self) -> Result<ExchangeResult, ProtocolError> {
        let left = self.left.ok_or(ProtocolError::Incomplete)?;
        let right = self.right.ok_or(ProtocolError::Incomplete)?;
        super::scope::validate_shared_paths(&left, &right)?;
        let pair = FixturePair::new(
            left.manifest().clone(),
            right.manifest().clone(),
            self.scope.policy(),
        )?;
        Ok(ExchangeResult {
            pair,
            left,
            right,
            pair_id: self.pair_id,
            policy_revision: self.policy_revision,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{encode_fixture, wire::tests::fixture, WireBody};
    use super::*;
    use diskforge_domain::syncforge::fixture_scope::FixtureEndpoint;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    pub(crate) fn setup(direction: Direction) -> FixtureExchange {
        let consent = FixtureConsent {
            approved: true,
            index_exchange: true,
            preview_send: true,
            preview_receive: true,
        };
        make(direction, consent, consent).unwrap()
    }
    fn make(
        direction: Direction,
        a: FixtureConsent,
        b: FixtureConsent,
    ) -> Result<FixtureExchange, ProtocolError> {
        let scope = FixtureShareScope::new(
            id("fixture-share"),
            FixtureEndpoint::new(id("a"), id("folder-a"), 1)?,
            FixtureEndpoint::new(id("b"), id("folder-b"), 1)?,
            FixturePolicy::new(direction),
        )?;
        FixtureExchange::new(
            scope,
            id("fixture-pair"),
            1,
            FixturePeer::new("fixture-fp-a", "nonce-a", 1, a)?,
            FixturePeer::new("fixture-fp-b", "nonce-b", 1, b)?,
        )
    }
    #[test]
    fn exchange_two_indexes_in_memory_without_authority() {
        let mut exchange = setup(Direction::AToB);
        exchange
            .accept_fixture(&encode_fixture(&fixture("b", "a")).unwrap())
            .unwrap();
        exchange
            .accept_fixture(&encode_fixture(&fixture("a", "b")).unwrap())
            .unwrap();
        let result = exchange.finish().unwrap();
        assert_eq!(result.a().manifest().device_id().as_str(), "a");
        assert_eq!(result.b().manifest().entries().len(), 1);
        assert!(result.policy().dry_run());
        assert!(!result.can_apply());
    }
    #[test]
    fn refuse_stale_replay_scope_fingerprint_and_partial_without_corruption() {
        let mut exchange = setup(Direction::AToB);
        let good_a = encode_fixture(&fixture("a", "b")).unwrap();
        let mut wrong = fixture("a", "b");
        wrong.scope_generation = 2;
        assert_eq!(
            exchange.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Stale)
        );
        let mut wrong = fixture("a", "b");
        wrong.folder_id = "foreign-folder".into();
        assert_eq!(
            exchange.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Scope)
        );
        let mut wrong = fixture("a", "b");
        wrong.fingerprint_label = "fixture-fp-wrong".into();
        assert_eq!(
            exchange.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Fingerprint)
        );
        let mut wrong = fixture("a", "b");
        wrong.nonce = "expired-nonce".into();
        assert_eq!(
            exchange.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Nonce)
        );
        let mut wrong = fixture("a", "b");
        if let WireBody::Manifest(m) = &mut wrong.body {
            m.complete = false;
        }
        assert_eq!(
            exchange.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Incomplete)
        );
        exchange.accept_fixture(&good_a).unwrap();
        assert_eq!(exchange.accept_fixture(&good_a), Err(ProtocolError::Nonce));
        exchange
            .accept_fixture(&encode_fixture(&fixture("b", "a")).unwrap())
            .unwrap();
        assert!(exchange.finish().is_ok());
    }
    #[test]
    fn consent_and_direction_refused_before_any_exchange() {
        let yes = FixtureConsent {
            approved: true,
            index_exchange: true,
            preview_send: true,
            preview_receive: true,
        };
        let no = FixtureConsent {
            preview_receive: false,
            ..yes
        };
        assert!(matches!(
            make(Direction::AToB, yes, no),
            Err(ProtocolError::Permission)
        ));
        assert!(matches!(
            make(Direction::Bidirectional, yes, no),
            Err(ProtocolError::Permission)
        ));
        assert!(matches!(
            make(
                Direction::AToB,
                FixtureConsent {
                    index_exchange: false,
                    ..yes
                },
                yes
            ),
            Err(ProtocolError::Permission)
        ));
        assert!(matches!(
            make(
                Direction::AToB,
                FixtureConsent {
                    approved: false,
                    ..yes
                },
                yes
            ),
            Err(ProtocolError::Permission)
        ));
        assert!(matches!(
            setup(Direction::AToB).finish(),
            Err(ProtocolError::Incomplete)
        ));
    }
}
