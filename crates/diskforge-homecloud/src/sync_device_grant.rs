//! Dormant SyncForge P14-021 device/directory eligibility policy.
//! This is NOT a native grant, path capability, authenticated transport or
//! authority to perform I/O. No socket, IPC, filesystem, durable state or
//! runtime consumer is registered. Trusted native ownership and live
//! authentication must be established separately before any effect.

use crate::sync_pairing::{Fingerprint, PairingReceipt};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

type Id = [u8; 32];
const MAX_EPOCH: u64 = 9_007_199_254_740_991;
const MAX_TTL: Duration = Duration::from_secs(120);
const MAX_PAIRINGS: usize = 256;
const MAX_ACTIVE: usize = 32;
const MAX_REQUESTS: usize = 256;

/// Opaque owner-selected identifiers, never native paths or handles.
/// A native owner must independently observe the share and directory
/// generations; renderer-supplied values do not establish that fact.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct DirectoryScope {
    pub share: Id,
    pub share_generation: u64,
    pub directory: Id,
    pub directory_generation: u64,
    /// Ceiling independently derived from the current share policy/direction.
    pub maximum: Rights,
}

impl DirectoryScope {
    fn valid(self) -> bool {
        self.share != [0; 32]
            && self.directory != [0; 32]
            && valid_epoch(self.share_generation)
            && valid_epoch(self.directory_generation)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct DeviceBinding {
    pub pairing_nonce: Id,
    pub local_pin: Fingerprint,
    pub peer_pin: Fingerprint,
}

impl DeviceBinding {
    fn valid(self) -> bool {
        self.pairing_nonce != [0; 32]
            && self.local_pin != [0; 32]
            && self.peer_pin != [0; 32]
            && self.local_pin != self.peer_pin
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Intent {
    Metadata,
    SendFromDirectory,
    ReceiveIntoDirectory,
    Delete,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Rights {
    pub metadata: bool,
    pub send: bool,
    pub receive: bool,
}

impl Rights {
    fn within(self, maximum: Self) -> bool {
        (!self.metadata || maximum.metadata)
            && (!self.send || maximum.send)
            && (!self.receive || maximum.receive)
    }

    fn permits(self, intent: Intent) -> bool {
        match intent {
            Intent::Metadata => self.metadata,
            Intent::SendFromDirectory => self.send,
            Intent::ReceiveIntoDirectory => self.receive,
            Intent::Delete => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    OwnerConfirmationRequired,
    InvalidScope,
    Expired,
    StaleEpoch,
    WrongBinding,
    WrongDirectory,
    Replayed,
    RevokedOrUnknown,
    LimitReached,
    Denied,
    DeleteDisabled,
}

/// Local confirmation candidate, intentionally not Clone or serializable.
/// Only a trusted native owner may construct this after a separate prompt;
/// passing true from IPC or a remote request is not an approval mechanism.
/// No trusted UI or directory-selection adapter exists yet.
pub struct OwnerApproval {
    binding: DeviceBinding,
    scope: DirectoryScope,
    epoch: u64,
    rights: Rights,
    expires: Instant,
}

impl OwnerApproval {
    pub fn from_owner_confirmation(
        binding: DeviceBinding,
        scope: DirectoryScope,
        epoch: u64,
        rights: Rights,
        ttl: Duration,
        independently_confirmed: bool,
    ) -> Result<Self, Refusal> {
        if !independently_confirmed {
            return Err(Refusal::OwnerConfirmationRequired);
        }
        if !binding.valid()
            || !scope.valid()
            || !valid_epoch(epoch)
            || !(rights.metadata || rights.send || rights.receive)
            || ttl.is_zero()
            || ttl > MAX_TTL
        {
            return Err(Refusal::InvalidScope);
        }
        if !rights.within(scope.maximum) {
            return Err(Refusal::Denied);
        }
        let expires = Instant::now()
            .checked_add(ttl)
            .ok_or(Refusal::InvalidScope)?;
        Ok(Self {
            binding,
            scope,
            epoch,
            rights,
            expires,
        })
    }
}

/// Candidate observation only; never sufficient to perform an operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Eligibility {
    EligibleCandidateOnly,
}

#[derive(Clone, Copy)]
pub struct Request {
    pub binding: DeviceBinding,
    pub scope: DirectoryScope,
    pub epoch: u64,
    pub request_nonce: Id,
    pub intent: Intent,
}

struct Grant {
    approval: OwnerApproval,
    expires: Instant,
    requests: HashSet<Id>,
}

/// In-memory, bounded candidate policy per native owner session. Replaying a
/// pairing or request cannot produce a second eligibility decision. Epochs
/// only advance; revocation never clears the replay ledger. On restart all
/// trust is lost. No persistent or cross-process replay protection is claimed.
pub struct GrantPolicy {
    epoch: u64,
    spent: HashSet<Id>,
    grants: HashMap<Id, Grant>,
    sealed: bool,
}

impl GrantPolicy {
    pub fn new(epoch: u64) -> Result<Self, Refusal> {
        if !valid_epoch(epoch) {
            return Err(Refusal::InvalidScope);
        }
        Ok(Self {
            epoch,
            spent: HashSet::new(),
            grants: HashMap::new(),
            sealed: false,
        })
    }

    /// The receipt authenticates a cryptographic observation only. The
    /// separate owner-selected device and directory scope must match it.
    /// Both values are consumed by value, even on failure. The nonce ledger
    /// survives removal of grants so a second receipt cannot replay a nonce.
    pub fn register(
        &mut self,
        receipt: PairingReceipt,
        approval: OwnerApproval,
        current_scope: DirectoryScope,
    ) -> Result<(), Refusal> {
        if self.sealed {
            return Err(Refusal::LimitReached);
        }
        if approval.epoch != self.epoch || receipt.revision() != self.epoch {
            return Err(Refusal::StaleEpoch);
        }
        if approval.scope != current_scope || !current_scope.valid() {
            return Err(Refusal::WrongDirectory);
        }
        let binding = approval.binding;
        if !receipt.matches_binding(
            &binding.pairing_nonce,
            &binding.local_pin,
            &binding.peer_pin,
        ) {
            return Err(Refusal::WrongBinding);
        }
        let expires = approval.expires.min(receipt.expires_at());
        if Instant::now() >= expires {
            return Err(Refusal::Expired);
        }
        if self.spent.contains(&binding.pairing_nonce) {
            return Err(Refusal::Replayed);
        }
        // Never evict spent nonces to make space. New independent owner
        // sessions must start with a fresh pairing challenge and no grant.
        if self.spent.len() >= MAX_PAIRINGS || self.grants.len() >= MAX_ACTIVE {
            return Err(Refusal::LimitReached);
        }
        self.spent.insert(binding.pairing_nonce);
        self.grants.insert(
            binding.pairing_nonce,
            Grant {
                approval,
                expires,
                requests: HashSet::new(),
            },
        );
        Ok(())
    }

    /// Trusted owner cancellation, including an approval/receipt that has
    /// not reached register yet. Keep a tombstone even when no grant exists.
    /// If this bounded ledger is full, seal the entire session and drop all
    /// grants instead of silently forgetting a revocation. No fresh owner
    /// session may reuse an old pairing challenge.
    pub fn revoke(&mut self, pairing_nonce: Id) -> Result<(), Refusal> {
        if self.sealed {
            return Err(Refusal::LimitReached);
        }
        if pairing_nonce == [0; 32] {
            return Err(Refusal::InvalidScope);
        }
        if !self.spent.contains(&pairing_nonce) {
            if self.spent.len() >= MAX_PAIRINGS {
                self.sealed = true;
                self.grants.clear();
                return Err(Refusal::LimitReached);
            }
            self.spent.insert(pairing_nonce);
        }
        self.grants.remove(&pairing_nonce);
        Ok(())
    }

    pub fn advance_epoch(&mut self, epoch: u64) -> Result<(), Refusal> {
        if self.sealed {
            return Err(Refusal::LimitReached);
        }
        if !valid_epoch(epoch) || epoch <= self.epoch {
            return Err(Refusal::StaleEpoch);
        }
        self.epoch = epoch;
        self.grants.clear();
        Ok(())
    }

    /// current_scope is the independently observed owner scope, not the
    /// requested scope echoed back by a renderer. A future adapter must also
    /// authenticate the current peer, revalidate a native handle and obtain
    /// operation-specific consent. No such adapter consumes this result.
    pub fn observe(
        &mut self,
        request: Request,
        current_scope: DirectoryScope,
    ) -> Result<Eligibility, Refusal> {
        if self.sealed {
            return Err(Refusal::LimitReached);
        }
        if request.epoch != self.epoch {
            return Err(Refusal::StaleEpoch);
        }
        if !request.binding.valid() || request.request_nonce == [0; 32] {
            return Err(Refusal::InvalidScope);
        }
        let grant = self
            .grants
            .get_mut(&request.binding.pairing_nonce)
            .ok_or(Refusal::RevokedOrUnknown)?;
        if Instant::now() >= grant.expires {
            return Err(Refusal::Expired);
        }
        if grant.approval.binding != request.binding {
            return Err(Refusal::WrongBinding);
        }
        if request.scope != current_scope
            || grant.approval.scope != current_scope
            || !current_scope.valid()
        {
            return Err(Refusal::WrongDirectory);
        }
        if request.intent == Intent::Delete {
            return Err(Refusal::DeleteDisabled);
        }
        if !grant.approval.rights.permits(request.intent)
            || !current_scope.maximum.permits(request.intent)
        {
            return Err(Refusal::Denied);
        }
        if grant.requests.contains(&request.request_nonce) {
            return Err(Refusal::Replayed);
        }
        if grant.requests.len() >= MAX_REQUESTS {
            return Err(Refusal::LimitReached);
        }
        grant.requests.insert(request.request_nonce);
        Ok(Eligibility::EligibleCandidateOnly)
    }
}

fn valid_epoch(value: u64) -> bool {
    value > 0 && value <= MAX_EPOCH
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding() -> DeviceBinding {
        DeviceBinding {
            pairing_nonce: [1; 32],
            local_pin: [2; 32],
            peer_pin: [3; 32],
        }
    }

    fn scope() -> DirectoryScope {
        DirectoryScope {
            share: [4; 32],
            share_generation: 1,
            directory: [5; 32],
            directory_generation: 1,
            maximum: rights(),
        }
    }

    fn rights() -> Rights {
        Rights {
            metadata: true,
            send: true,
            receive: false,
        }
    }

    fn approval(binding: DeviceBinding, scope: DirectoryScope, epoch: u64) -> OwnerApproval {
        OwnerApproval::from_owner_confirmation(binding, scope, epoch, rights(), MAX_TTL, true)
            .unwrap()
    }

    // Test-only receipt fixture; real TLS pairing is tested separately in
    // tests/sync_pairing_tls.rs. No I/O path is being simulated as successful.
    fn receipt(binding: DeviceBinding, epoch: u64) -> PairingReceipt {
        PairingReceipt::fixture(
            epoch,
            binding.pairing_nonce,
            binding.local_pin,
            binding.peer_pin,
            Instant::now() + MAX_TTL,
        )
    }

    fn request() -> Request {
        Request {
            binding: binding(),
            scope: scope(),
            epoch: 7,
            request_nonce: [6; 32],
            intent: Intent::SendFromDirectory,
        }
    }

    fn setup() -> GrantPolicy {
        let mut policy = GrantPolicy::new(7).unwrap();
        policy
            .register(
                receipt(binding(), 7),
                approval(binding(), scope(), 7),
                scope(),
            )
            .unwrap();
        policy
    }

    #[test]
    fn p14_021_separate_confirmation_and_exact_receipt_binding() {
        assert!(matches!(
            OwnerApproval::from_owner_confirmation(binding(), scope(), 7, rights(), MAX_TTL, false,),
            Err(Refusal::OwnerConfirmationRequired)
        ));
        assert!(matches!(
            OwnerApproval::from_owner_confirmation(
                binding(),
                scope(),
                7,
                Rights {
                    receive: true,
                    ..rights()
                },
                MAX_TTL,
                true,
            ),
            Err(Refusal::Denied)
        ));
        let mut policy = GrantPolicy::new(7).unwrap();
        assert_eq!(
            policy.observe(request(), scope()),
            Err(Refusal::RevokedOrUnknown)
        );
        for wrong in [
            DeviceBinding {
                pairing_nonce: [9; 32],
                ..binding()
            },
            DeviceBinding {
                local_pin: [9; 32],
                ..binding()
            },
            DeviceBinding {
                peer_pin: [9; 32],
                ..binding()
            },
        ] {
            assert_eq!(
                policy.register(receipt(binding(), 7), approval(wrong, scope(), 7), scope()),
                Err(Refusal::WrongBinding)
            );
        }
        policy
            .register(
                receipt(binding(), 7),
                approval(binding(), scope(), 7),
                scope(),
            )
            .unwrap();
        assert_eq!(
            policy.observe(request(), scope()),
            Ok(Eligibility::EligibleCandidateOnly)
        );
    }

    #[test]
    fn p14_021_wrong_peer_directory_generation_and_rights_refused() {
        let mut policy = setup();
        let r = request();
        assert_eq!(
            policy.observe(
                Request {
                    binding: DeviceBinding {
                        peer_pin: [9; 32],
                        ..binding()
                    },
                    ..r
                },
                scope(),
            ),
            Err(Refusal::WrongBinding)
        );
        for changed in [
            DirectoryScope {
                directory: [9; 32],
                ..scope()
            },
            DirectoryScope {
                share: [9; 32],
                ..scope()
            },
            DirectoryScope {
                directory_generation: 2,
                ..scope()
            },
            DirectoryScope {
                share_generation: 2,
                ..scope()
            },
            DirectoryScope {
                maximum: Rights {
                    send: false,
                    ..rights()
                },
                ..scope()
            },
        ] {
            assert_eq!(
                policy.observe(
                    Request {
                        scope: changed,
                        ..r
                    },
                    changed
                ),
                Err(Refusal::WrongDirectory)
            );
            assert_eq!(policy.observe(r, changed), Err(Refusal::WrongDirectory));
        }
        assert_eq!(
            policy.observe(
                Request {
                    intent: Intent::ReceiveIntoDirectory,
                    ..r
                },
                scope(),
            ),
            Err(Refusal::Denied)
        );
        assert_eq!(
            policy.observe(
                Request {
                    intent: Intent::Delete,
                    ..r
                },
                scope(),
            ),
            Err(Refusal::DeleteDisabled)
        );
    }

    #[test]
    fn p14_021_revocation_expiry_epoch_and_replay_refused() {
        let mut policy = setup();
        assert_eq!(
            policy.observe(request(), scope()),
            Ok(Eligibility::EligibleCandidateOnly)
        );
        assert_eq!(policy.observe(request(), scope()), Err(Refusal::Replayed));
        policy.revoke(binding().pairing_nonce).unwrap();
        assert_eq!(
            policy.observe(request(), scope()),
            Err(Refusal::RevokedOrUnknown)
        );
        assert_eq!(
            policy.register(
                receipt(binding(), 7),
                approval(binding(), scope(), 7),
                scope()
            ),
            Err(Refusal::Replayed)
        );
        assert_eq!(policy.advance_epoch(7), Err(Refusal::StaleEpoch));
        policy.advance_epoch(8).unwrap();
        assert_eq!(policy.observe(request(), scope()), Err(Refusal::StaleEpoch));
        assert_eq!(
            policy.register(
                receipt(binding(), 8),
                approval(binding(), scope(), 8),
                scope()
            ),
            Err(Refusal::Replayed)
        );

        let mut policy = GrantPolicy::new(7).unwrap();
        let mut expired = approval(binding(), scope(), 7);
        expired.expires = Instant::now();
        assert_eq!(
            policy.register(receipt(binding(), 7), expired, scope()),
            Err(Refusal::Expired)
        );
        let expired = PairingReceipt::fixture(7, [1; 32], [2; 32], [3; 32], Instant::now());
        assert_eq!(
            policy.register(expired, approval(binding(), scope(), 7), scope()),
            Err(Refusal::Expired)
        );
        let mut policy = setup();
        policy.grants.get_mut(&[1; 32]).unwrap().expires = Instant::now();
        assert_eq!(policy.observe(request(), scope()), Err(Refusal::Expired));
    }

    #[test]
    fn p14_021_bounded_request_ledger_fails_closed() {
        let mut policy = setup();
        for n in 1..=MAX_REQUESTS {
            let mut nonce = [0; 32];
            nonce[..8].copy_from_slice(&(n as u64).to_be_bytes());
            assert_eq!(
                policy.observe(
                    Request {
                        request_nonce: nonce,
                        ..request()
                    },
                    scope(),
                ),
                Ok(Eligibility::EligibleCandidateOnly)
            );
        }
        assert_eq!(
            policy.observe(request(), scope()),
            Err(Refusal::LimitReached)
        );
    }

    fn bound_binding(number: usize) -> DeviceBinding {
        let mut nonce = [0; 32];
        nonce[..8].copy_from_slice(&(number as u64).to_be_bytes());
        DeviceBinding {
            pairing_nonce: nonce,
            ..binding()
        }
    }

    #[test]
    fn p14_021_pre_registration_revocation_refuses_late_receipt() {
        let mut policy = GrantPolicy::new(7).unwrap();
        let pending = receipt(binding(), 7);
        let owner = approval(binding(), scope(), 7);
        policy.revoke(binding().pairing_nonce).unwrap();
        policy.revoke(binding().pairing_nonce).unwrap();
        assert_eq!(policy.spent.len(), 1);
        assert!(policy.grants.is_empty());
        assert_eq!(
            policy.register(pending, owner, scope()),
            Err(Refusal::Replayed)
        );
        policy.advance_epoch(8).unwrap();
        assert_eq!(
            policy.register(
                receipt(binding(), 8),
                approval(binding(), scope(), 8),
                scope()
            ),
            Err(Refusal::Replayed)
        );
    }

    #[test]
    fn p14_021_active_grants_and_pairing_tombstones_are_bounded() {
        let mut policy = GrantPolicy::new(7).unwrap();
        for n in 1..=MAX_ACTIVE {
            let b = bound_binding(n);
            policy
                .register(receipt(b, 7), approval(b, scope(), 7), scope())
                .unwrap();
        }
        let extra = bound_binding(MAX_ACTIVE + 1);
        assert_eq!(
            policy.register(receipt(extra, 7), approval(extra, scope(), 7), scope()),
            Err(Refusal::LimitReached)
        );
        assert_eq!(policy.grants.len(), MAX_ACTIVE);
        assert_eq!(policy.spent.len(), MAX_ACTIVE);
        let removed = bound_binding(1);
        policy.revoke(removed.pairing_nonce).unwrap();
        assert_eq!(policy.grants.len(), MAX_ACTIVE - 1);
        assert_eq!(
            policy.register(receipt(removed, 7), approval(removed, scope(), 7), scope()),
            Err(Refusal::Replayed)
        );
        for n in MAX_ACTIVE + 1..=MAX_PAIRINGS {
            policy.revoke(bound_binding(n).pairing_nonce).unwrap();
        }
        assert_eq!(policy.spent.len(), MAX_PAIRINGS);
        let overflow = bound_binding(MAX_PAIRINGS + 1);
        assert_eq!(
            policy.register(
                receipt(overflow, 7),
                approval(overflow, scope(), 7),
                scope()
            ),
            Err(Refusal::LimitReached)
        );
        // Revoking an unknown pending receipt at full capacity must still
        // take effect: seal the session, never evict a tombstone.
        assert_eq!(
            policy.revoke(overflow.pairing_nonce),
            Err(Refusal::LimitReached)
        );
        assert!(policy.sealed);
        assert_eq!(policy.spent.len(), MAX_PAIRINGS);
        assert!(policy.grants.is_empty());
        assert_eq!(
            policy.observe(
                Request {
                    binding: bound_binding(2),
                    ..request()
                },
                scope()
            ),
            Err(Refusal::LimitReached)
        );
        assert_eq!(policy.advance_epoch(8), Err(Refusal::LimitReached));
        assert_eq!(
            policy.register(
                receipt(overflow, 7),
                approval(overflow, scope(), 7),
                scope()
            ),
            Err(Refusal::LimitReached)
        );
    }

}
