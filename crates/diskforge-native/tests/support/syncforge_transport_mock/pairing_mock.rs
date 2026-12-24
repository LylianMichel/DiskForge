//! P14-020: pure fixture pairing policy, no TLS, sockets, crypto, secrets or OS rights.
use super::sync_contract::{Identifier, MAX_SAFE_INTEGER};
/// Projection of S17 PROTOCOL_VERSION = 1; reuse shared constant at integration.
pub const FIXTURE_PROTOCOL_VERSION: u8 = crate::syncforge_protocol::PROTOCOL_VERSION;
pub const MAX_MOCK_ATTEMPTS: u8 = 3;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsObservation {
    Unverified,
    WrongIdentity,
    SimulatedMutualVerified,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpectedPair {
    pub pair_id: Identifier,
    pub local_device: Identifier,
    pub peer_device: Identifier,
    pub share_id: Identifier,
    pub nonce: Identifier,
    pub fingerprint_label: Identifier,
    pub policy_revision: u64,
    pub expires_tick: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MockHandshake {
    pub schema_version: u8,
    pub pair_id: Identifier,
    pub sender_device: Identifier,
    pub recipient_device: Identifier,
    pub share_id: Identifier,
    pub nonce: Identifier,
    pub fingerprint_label: Identifier,
    pub policy_revision: u64,
    pub local_confirmed: bool,
    pub peer_confirmed: bool,
    pub tls: TlsObservation,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairingRefusal {
    InvalidFixture,
    Expired,
    AttemptsExhausted,
    Revoked,
    AlreadyObserved,
    Version,
    ForeignPair,
    WrongIdentity,
    StaleRevision,
    Confirmation,
    Unverified,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MockState {
    Pending,
    SimulatedApproved,
    Revoked,
}
#[derive(Clone, Debug)]
pub struct MockPairing {
    expected: ExpectedPair,
    state: MockState,
    attempts: u8,
}
fn counter(x: u64) -> bool {
    x > 0 && x <= MAX_SAFE_INTEGER
}
impl MockPairing {
    pub fn new(expected: ExpectedPair) -> Result<Self, PairingRefusal> {
        if expected.local_device == expected.peer_device
            || !counter(expected.policy_revision)
            || !counter(expected.expires_tick)
            || !expected
                .fingerprint_label
                .as_str()
                .starts_with("fixture-fp-")
            || expected.fingerprint_label.as_str().len() <= 11
        {
            return Err(PairingRefusal::InvalidFixture);
        }
        Ok(Self {
            expected,
            state: MockState::Pending,
            attempts: 0,
        })
    }
    pub fn observe(
        &mut self,
        attempt: &MockHandshake,
        tick: u64,
    ) -> Result<MockState, PairingRefusal> {
        if self.state == MockState::Revoked {
            return Err(PairingRefusal::Revoked);
        }
        if !counter(tick) || tick >= self.expected.expires_tick {
            return Err(PairingRefusal::Expired);
        }
        if self.state == MockState::SimulatedApproved {
            return Err(PairingRefusal::AlreadyObserved);
        }
        if self.attempts >= MAX_MOCK_ATTEMPTS {
            return Err(PairingRefusal::AttemptsExhausted);
        }
        self.attempts += 1;
        let e = &self.expected;
        if attempt.schema_version != FIXTURE_PROTOCOL_VERSION {
            return Err(PairingRefusal::Version);
        }
        if attempt.pair_id != e.pair_id
            || attempt.share_id != e.share_id
            || attempt.nonce != e.nonce
        {
            return Err(PairingRefusal::ForeignPair);
        }
        if attempt.sender_device != e.peer_device
            || attempt.recipient_device != e.local_device
            || attempt.fingerprint_label != e.fingerprint_label
            || attempt.tls == TlsObservation::WrongIdentity
        {
            return Err(PairingRefusal::WrongIdentity);
        }
        if attempt.policy_revision != e.policy_revision {
            return Err(PairingRefusal::StaleRevision);
        }
        if !attempt.local_confirmed || !attempt.peer_confirmed {
            return Err(PairingRefusal::Confirmation);
        }
        if attempt.tls != TlsObservation::SimulatedMutualVerified {
            return Err(PairingRefusal::Unverified);
        }
        self.state = MockState::SimulatedApproved;
        Ok(self.state)
    }
    pub fn revoke(&mut self) {
        self.state = MockState::Revoked
    }
    pub fn active_fixture(&self, tick: u64, revision: u64) -> bool {
        self.state == MockState::SimulatedApproved
            && counter(tick)
            && tick < self.expected.expires_tick
            && revision == self.expected.policy_revision
    }
    pub fn expected(&self) -> &ExpectedPair {
        &self.expected
    }
    pub fn can_apply(&self) -> bool {
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn e() -> ExpectedPair {
        ExpectedPair {
            pair_id: id("fixture-pair"),
            local_device: id("fixture-a"),
            peer_device: id("fixture-b"),
            share_id: id("fixture-share"),
            nonce: id("fixture-nonce"),
            fingerprint_label: id("fixture-fp-b"),
            policy_revision: 1,
            expires_tick: 10,
        }
    }
    fn h() -> MockHandshake {
        let e = e();
        MockHandshake {
            schema_version: 1,
            pair_id: e.pair_id,
            sender_device: e.peer_device,
            recipient_device: e.local_device,
            share_id: e.share_id,
            nonce: e.nonce,
            fingerprint_label: e.fingerprint_label,
            policy_revision: 1,
            local_confirmed: true,
            peer_confirmed: true,
            tls: TlsObservation::SimulatedMutualVerified,
        }
    }
    #[test]
    fn mutual_simulation_not_authority() {
        let mut p = MockPairing::new(e()).unwrap();
        assert_eq!(p.observe(&h(), 1), Ok(MockState::SimulatedApproved));
        assert!(p.active_fixture(2, 1));
        assert!(!p.can_apply());
        assert_eq!(p.observe(&h(), 2), Err(PairingRefusal::AlreadyObserved));
    }
    #[test]
    fn wrong_identity_version_and_nonce() {
        for (attempt, reason) in [
            (
                MockHandshake {
                    schema_version: 2,
                    ..h()
                },
                PairingRefusal::Version,
            ),
            (
                MockHandshake {
                    fingerprint_label: id("fixture-fp-other"),
                    ..h()
                },
                PairingRefusal::WrongIdentity,
            ),
            (
                MockHandshake {
                    sender_device: id("fixture-x"),
                    ..h()
                },
                PairingRefusal::WrongIdentity,
            ),
            (
                MockHandshake {
                    nonce: id("foreign"),
                    ..h()
                },
                PairingRefusal::ForeignPair,
            ),
        ] {
            assert_eq!(
                MockPairing::new(e()).unwrap().observe(&attempt, 1),
                Err(reason)
            );
        }
    }
    #[test]
    fn confirmation_tls_and_revision() {
        for (attempt, reason) in [
            (
                MockHandshake {
                    local_confirmed: false,
                    ..h()
                },
                PairingRefusal::Confirmation,
            ),
            (
                MockHandshake {
                    peer_confirmed: false,
                    ..h()
                },
                PairingRefusal::Confirmation,
            ),
            (
                MockHandshake {
                    tls: TlsObservation::Unverified,
                    ..h()
                },
                PairingRefusal::Unverified,
            ),
            (
                MockHandshake {
                    policy_revision: 2,
                    ..h()
                },
                PairingRefusal::StaleRevision,
            ),
        ] {
            assert_eq!(
                MockPairing::new(e()).unwrap().observe(&attempt, 1),
                Err(reason)
            );
        }
    }
    #[test]
    fn expiry_revoke_attempts_limit() {
        let mut p = MockPairing::new(e()).unwrap();
        assert_eq!(p.observe(&h(), 10), Err(PairingRefusal::Expired));
        for _ in 0..3 {
            assert_eq!(
                p.observe(
                    &MockHandshake {
                        peer_confirmed: false,
                        ..h()
                    },
                    1
                ),
                Err(PairingRefusal::Confirmation)
            );
        }
        assert_eq!(p.observe(&h(), 1), Err(PairingRefusal::AttemptsExhausted));
        let mut p = MockPairing::new(e()).unwrap();
        p.observe(&h(), 1).unwrap();
        assert!(!p.active_fixture(10, 1));
        assert!(!p.active_fixture(2, 2));
        p.revoke();
        assert!(!p.active_fixture(2, 1));
        assert_eq!(p.observe(&h(), 2), Err(PairingRefusal::Revoked));
    }
}
