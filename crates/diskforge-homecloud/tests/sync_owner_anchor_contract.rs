//! Executable specification only. No real store, credentials, I/O, network,
//! device access, or grant. Owner state here models an independently retained
//! monotonic CAS record; cloning/restoring that record is deliberately outside
//! the trusted contract. Receiver evidence is never an authority.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Binding {
    transfer: [u8; 32],
    owner_scope: [u8; 32],
    owner_pin: [u8; 32],
    receiver_pin: [u8; 32],
    source_version: u64,
    plan_hash: [u8; 32],
    epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Prefix {
    generation: u64,
    offset: u64,
    digest: [u8; 32],
}

const BLOCK: u64 = 65_536;
const BINDING: Binding = Binding {
    transfer: [1; 32],
    owner_scope: [2; 32],
    owner_pin: [3; 32],
    receiver_pin: [4; 32],
    source_version: 1,
    plan_hash: [5; 32],
    epoch: 7,
};
// Native checkpoint generation advances once per receipt, not once per block.
// Symbolic independently observed, complete-block digests; actual hashing is
// exercised separately by #583/#588/#593. This table is the owner oracle.
const PREFIXES: [Prefix; 3] = [
    Prefix {
        generation: 1,
        offset: 2 * BLOCK,
        digest: [11; 32],
    },
    Prefix {
        generation: 2,
        offset: 5 * BLOCK,
        digest: [12; 32],
    },
    Prefix {
        generation: 3,
        offset: 6 * BLOCK,
        digest: [13; 32],
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Idle,
    Challenged,
    Active,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OwnerRecord {
    binding: Binding,
    prefix: Prefix,
    fence: u64,
    revoked: bool,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Candidate {
    binding: Binding,
    claimed_prefix: Prefix,
    // Result of independent receiver-local verification; NOT its claimed hash.
    independently_rehashed_prefix: Prefix,
}

impl Candidate {
    fn fixture(prefix: Prefix) -> Self {
        Self {
            binding: BINDING,
            claimed_prefix: prefix,
            independently_rehashed_prefix: prefix,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Challenge {
    observed: OwnerRecord,
}

/// Represents an already authenticated, owner-confirmed response to exactly
/// this challenge, not a way to authenticate or obtain actual approval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SyntheticApproval {
    challenge: Challenge,
    current_binding: Binding,
    confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FencedAttempt {
    record: OwnerRecord,
}

// Synthetic truth values stand for facts authenticated and freshly observed
// by the independent owner; they are not accepted from receiver input.
#[derive(Clone, Copy)]
struct DurableObservation {
    prefix: Prefix,
    authenticated: bool,
    prefix_synced: bool,
    receiver_receipt_committed: bool,
}

fn durable(prefix: Prefix) -> DurableObservation {
    DurableObservation {
        prefix,
        authenticated: true,
        prefix_synced: true,
        receiver_receipt_committed: true,
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Refusal {
    Unavailable,
    Revoked,
    Stale,
    Approval,
    Prefix,
    Exhausted,
}

/// Single-slot abstract owner persistence boundary. None means unavailable,
/// not a newly created owner state. A real store must provide atomic durable
/// CAS receipts and protection against rollback independently of the receiver.
struct OwnerStore {
    record: Option<OwnerRecord>,
}

impl OwnerStore {
    fn fixture(prefix: Prefix) -> Self {
        Self {
            record: Some(OwnerRecord {
                binding: BINDING,
                prefix,
                fence: 1,
                revoked: false,
                phase: Phase::Idle,
            }),
        }
    }

    fn observe(&self) -> Result<OwnerRecord, Refusal> {
        let record = self.record.ok_or(Refusal::Unavailable)?;
        if record.revoked {
            return Err(Refusal::Revoked);
        }
        Ok(record)
    }

    fn cas(&mut self, before: OwnerRecord, after: OwnerRecord) -> Result<(), Refusal> {
        if self.observe()? != before {
            return Err(Refusal::Stale);
        }
        self.record = Some(after);
        Ok(())
    }

    // Issuing a challenge itself advances the fence. Two concurrently
    // observed challenges cannot share a nonce, and an abandoned challenge
    // fences all older attempts. This models owner-generated durable state,
    // not a real cryptographic challenge (which must also be unpredictable).
    fn challenge(&mut self) -> Result<Challenge, Refusal> {
        let current = self.observe()?;
        let fence = current.fence.checked_add(1).ok_or(Refusal::Exhausted)?;
        let observed = OwnerRecord {
            fence,
            phase: Phase::Challenged,
            ..current
        };
        self.cas(current, observed)?;
        Ok(Challenge { observed })
    }

    fn claim(
        &mut self,
        challenge: Challenge,
        approval: Option<SyntheticApproval>,
        candidate: &Candidate,
        current_binding: Binding,
    ) -> Result<FencedAttempt, Refusal> {
        let current = self.observe()?;
        if current.phase != Phase::Challenged || challenge.observed != current {
            return Err(Refusal::Stale);
        }
        // Consume this exact challenge on every outcome; a denied approval
        // cannot later be replayed. A stale challenge cannot mutate the store.
        let fence = current.fence.checked_add(1).ok_or(Refusal::Exhausted)?;
        let consumed = OwnerRecord {
            fence,
            phase: Phase::Idle,
            ..current
        };
        self.cas(current, consumed)?;
        if candidate.binding != current.binding || current_binding != current.binding {
            return Err(Refusal::Stale);
        }
        if approval
            != Some(SyntheticApproval {
                challenge,
                current_binding,
                confirmed: true,
            })
        {
            return Err(Refusal::Approval);
        }
        if candidate.claimed_prefix != current.prefix
            || candidate.independently_rehashed_prefix != current.prefix
        {
            return Err(Refusal::Prefix);
        }
        let active = OwnerRecord {
            phase: Phase::Active,
            ..consumed
        };
        self.cas(consumed, active)?;
        Ok(FencedAttempt { record: active })
    }

    /// One modeled checkpoint CAS per freshly authorized fixture attempt.
    /// `independently_observed_next` stands for an authenticated receipt of
    /// receiver-side durable commit AFTER prefix fsync, independently checked
    /// against owner source bytes; a transfer ACK alone is insufficient.
    /// A duplicate, reordered or lost receipt never regresses a checkpoint.
    fn advance(
        &mut self,
        attempt: FencedAttempt,
        independently_observed_next: DurableObservation,
        receiver_claim: Prefix,
        current_binding: Binding,
        grant_still_current: bool,
    ) -> Result<(), Refusal> {
        let current = self.observe()?;
        // A foreign/stale attempt cannot consume someone else's active slot.
        if current.phase != Phase::Active || current != attempt.record {
            return Err(Refusal::Stale);
        }
        // The exact current attempt is single-use even if freshness or
        // evidence is uncertain. Atomically consume it with either the
        // new verified prefix or the unchanged historical prefix. A later
        // restored permission cannot resurrect that attempt.
        let evaluation = (|| {
            if current.binding != current_binding {
                return Err(Refusal::Stale);
            }
            if !grant_still_current {
                return Err(Refusal::Approval);
            }
            if !independently_observed_next.authenticated
                || !independently_observed_next.prefix_synced
                || !independently_observed_next.receiver_receipt_committed
            {
                return Err(Refusal::Prefix);
            }
            let generation = current
                .prefix
                .generation
                .checked_add(1)
                .ok_or(Refusal::Exhausted)?;
            let expected = PREFIXES
                .iter()
                .find(|p| p.generation == generation)
                .ok_or(Refusal::Prefix)?;
            if independently_observed_next.prefix != *expected
                || receiver_claim != *expected
                || expected.offset <= current.prefix.offset
                || expected.offset % BLOCK != 0
            {
                return Err(Refusal::Prefix);
            }
            Ok(*expected)
        })();
        let prefix = match &evaluation {
            Ok(prefix) => *prefix,
            Err(_) => current.prefix,
        };
        let consumed = OwnerRecord {
            phase: Phase::Idle,
            prefix,
            ..current
        };
        self.cas(current, consumed)?;
        evaluation.map(|_| ())
    }

    /// Host restart invalidates all pre-restart outstanding attempts and
    /// challenges via a durable fence update before accepting another claim.
    fn restart(&mut self) -> Result<(), Refusal> {
        let current = self.observe()?;
        let fence = current.fence.checked_add(1).ok_or(Refusal::Exhausted)?;
        self.cas(
            current,
            OwnerRecord {
                fence,
                phase: Phase::Idle,
                ..current
            },
        )
    }

    fn revoke(&mut self) -> Result<(), Refusal> {
        let current = self.observe()?;
        // Terminal revocation must still be recordable at max fence.
        self.cas(
            current,
            OwnerRecord {
                revoked: true,
                phase: Phase::Idle,
                ..current
            },
        )
    }
}

fn confirmed(challenge: Challenge) -> SyntheticApproval {
    SyntheticApproval {
        challenge,
        current_binding: BINDING,
        confirmed: true,
    }
}

fn claim_current(owner: &mut OwnerStore, candidate: &Candidate) -> FencedAttempt {
    let challenge = owner.challenge().unwrap();
    owner
        .claim(challenge, Some(confirmed(challenge)), candidate, BINDING)
        .unwrap()
}

#[test]
fn p14_024_owner_contract_competing_claims_and_fence_replay() {
    let mut owner = OwnerStore::fixture(PREFIXES[0]);
    let candidate = Candidate::fixture(PREFIXES[0]);
    let a = owner.challenge().unwrap();
    let b = owner.challenge().unwrap();
    assert_ne!(a, b);
    assert_eq!(
        owner.claim(a, Some(confirmed(a)), &candidate, BINDING),
        Err(Refusal::Stale)
    );
    let first = owner
        .claim(b, Some(confirmed(b)), &candidate, BINDING)
        .unwrap();
    assert_eq!(
        owner.claim(b, Some(confirmed(b)), &candidate, BINDING),
        Err(Refusal::Stale)
    );
    let second = claim_current(&mut owner, &candidate);
    assert_eq!(
        owner.advance(first, durable(PREFIXES[1]), PREFIXES[1], BINDING, true),
        Err(Refusal::Stale)
    );
    owner
        .advance(second, durable(PREFIXES[1]), PREFIXES[1], BINDING, true)
        .unwrap();
    assert_eq!(
        owner.advance(second, durable(PREFIXES[1]), PREFIXES[1], BINDING, true),
        Err(Refusal::Stale)
    );
    assert_eq!(owner.observe().unwrap().prefix, PREFIXES[1]);
}

#[test]
fn p14_024_owner_contract_lost_ack_and_receiver_restore_fail_closed() {
    let mut owner = OwnerStore::fixture(PREFIXES[0]);
    let restored = Candidate::fixture(PREFIXES[0]);
    let verified = Candidate::fixture(PREFIXES[1]);
    let attempt = claim_current(&mut owner, &restored);
    // Owner commits and receiver never observes the response. Retrying the
    // old receipt/older coherent file is not automatic reconciliation.
    owner
        .advance(attempt, durable(PREFIXES[1]), PREFIXES[1], BINDING, true)
        .unwrap();
    owner.restart().unwrap();
    let before = owner.observe().unwrap().prefix;
    let c = owner.challenge().unwrap();
    assert_eq!(
        owner.claim(c, Some(confirmed(c)), &restored, BINDING),
        Err(Refusal::Prefix)
    );
    assert_eq!(owner.observe().unwrap().prefix, before);
    assert_eq!(
        owner.claim(c, Some(confirmed(c)), &restored, BINDING),
        Err(Refusal::Stale)
    );
    assert_eq!(restored, Candidate::fixture(PREFIXES[0]));
    // The independently rehashed exact latest prefix may resume, but only
    // via a separate fresh current approval, not a stale ACK or old grant.
    let d = owner.challenge().unwrap();
    assert_eq!(
        owner.claim(d, None, &verified, BINDING),
        Err(Refusal::Approval)
    );
    let fresh = claim_current(&mut owner, &verified);
    owner
        .advance(fresh, durable(PREFIXES[2]), PREFIXES[2], BINDING, true)
        .unwrap();
    assert_eq!(owner.observe().unwrap().prefix, PREFIXES[2]);
}

#[test]
fn p14_024_owner_contract_lost_claim_response_and_restart_fences() {
    let mut owner = OwnerStore::fixture(PREFIXES[0]);
    let candidate = Candidate::fixture(PREFIXES[0]);
    let old = owner.challenge().unwrap();
    let lost = owner
        .claim(old, Some(confirmed(old)), &candidate, BINDING)
        .unwrap();
    // A lost claim response is never itself permission to resume: a new
    // challenge fences the ambiguous claim even before another consent.
    let pending = owner.challenge().unwrap();
    assert_eq!(
        owner.advance(lost, durable(PREFIXES[1]), PREFIXES[1], BINDING, true),
        Err(Refusal::Stale)
    );
    owner.restart().unwrap();
    assert_eq!(
        owner.claim(pending, Some(confirmed(pending)), &candidate, BINDING),
        Err(Refusal::Stale)
    );
    assert_eq!(
        owner.advance(lost, durable(PREFIXES[1]), PREFIXES[1], BINDING, true),
        Err(Refusal::Stale)
    );
    assert_eq!(owner.observe().unwrap().prefix, PREFIXES[0]);
    let fresh = claim_current(&mut owner, &candidate);
    owner
        .advance(fresh, durable(PREFIXES[1]), PREFIXES[1], BINDING, true)
        .unwrap();
}

#[test]
fn p14_024_owner_contract_revoke_unavailable_and_binding_changes() {
    let mut owner = OwnerStore::fixture(PREFIXES[0]);
    let candidate = Candidate::fixture(PREFIXES[0]);
    for changed in [
        Binding {
            epoch: 8,
            ..BINDING
        },
        Binding {
            owner_scope: [9; 32],
            ..BINDING
        },
        Binding {
            source_version: 2,
            ..BINDING
        },
        Binding {
            receiver_pin: [9; 32],
            ..BINDING
        },
        Binding {
            owner_pin: [9; 32],
            ..BINDING
        },
        Binding {
            plan_hash: [9; 32],
            ..BINDING
        },
        Binding {
            transfer: [9; 32],
            ..BINDING
        },
    ] {
        let c = owner.challenge().unwrap();
        assert_eq!(
            owner.claim(c, Some(confirmed(c)), &candidate, changed),
            Err(Refusal::Stale)
        );
    }
    let c = owner.challenge().unwrap();
    let attempt = claim_current(&mut owner, &candidate);
    owner.revoke().unwrap();
    assert_eq!(owner.restart(), Err(Refusal::Revoked));
    assert_eq!(
        owner.advance(attempt, durable(PREFIXES[1]), PREFIXES[1], BINDING, true),
        Err(Refusal::Revoked)
    );
    assert_eq!(owner.challenge(), Err(Refusal::Revoked));
    let mut unavailable = OwnerStore { record: None };
    assert_eq!(
        unavailable.claim(c, Some(confirmed(c)), &candidate, BINDING),
        Err(Refusal::Unavailable)
    );
    assert_eq!(unavailable.restart(), Err(Refusal::Unavailable));
    assert_eq!(candidate, Candidate::fixture(PREFIXES[0]));
}

#[test]
fn p14_024_owner_contract_mismatch_decline_and_overflow() {
    let mut owner = OwnerStore::fixture(PREFIXES[0]);
    let candidate = Candidate::fixture(PREFIXES[0]);
    let c = owner.challenge().unwrap();
    assert_eq!(
        owner.claim(
            c,
            Some(SyntheticApproval {
                confirmed: false,
                ..confirmed(c)
            }),
            &candidate,
            BINDING
        ),
        Err(Refusal::Approval)
    );
    assert_eq!(
        owner.claim(c, Some(confirmed(c)), &candidate, BINDING),
        Err(Refusal::Stale)
    );
    let c = owner.challenge().unwrap();
    let bad = Candidate {
        independently_rehashed_prefix: PREFIXES[1],
        ..candidate
    };
    assert_eq!(
        owner.claim(c, Some(confirmed(c)), &bad, BINDING),
        Err(Refusal::Prefix)
    );
    let c = owner.challenge().unwrap();
    let newer = Candidate::fixture(PREFIXES[1]);
    assert_eq!(
        owner.claim(c, Some(confirmed(c)), &newer, BINDING),
        Err(Refusal::Prefix)
    );
    let next = durable(PREFIXES[1]);
    let changed = Binding {
        epoch: 8,
        ..BINDING
    };
    for (observation, claimed, binding, current_grant, refusal) in [
        (next, PREFIXES[1], changed, true, Refusal::Stale),
        (next, PREFIXES[1], BINDING, false, Refusal::Approval),
        (
            DurableObservation {
                authenticated: false,
                ..next
            },
            PREFIXES[1],
            BINDING,
            true,
            Refusal::Prefix,
        ),
        (
            DurableObservation {
                prefix_synced: false,
                ..next
            },
            PREFIXES[1],
            BINDING,
            true,
            Refusal::Prefix,
        ),
        (
            DurableObservation {
                receiver_receipt_committed: false,
                ..next
            },
            PREFIXES[1],
            BINDING,
            true,
            Refusal::Prefix,
        ),
        (
            durable(PREFIXES[2]),
            PREFIXES[2],
            BINDING,
            true,
            Refusal::Prefix,
        ),
        (next, PREFIXES[2], BINDING, true, Refusal::Prefix),
    ] {
        let attempt = claim_current(&mut owner, &candidate);
        let before = owner.observe().unwrap();
        let not_issued = Challenge { observed: before };
        assert_eq!(
            owner.claim(not_issued, Some(confirmed(not_issued)), &candidate, BINDING),
            Err(Refusal::Stale)
        );
        assert_eq!(owner.observe().unwrap(), before);
        assert_eq!(
            owner.advance(attempt, observation, claimed, binding, current_grant),
            Err(refusal)
        );
        let consumed = owner.observe().unwrap();
        assert_eq!(
            consumed,
            OwnerRecord {
                phase: Phase::Idle,
                ..before
            }
        );
        // Includes false -> true authorization, restoration of the old
        // epoch, and corrected receipt. No same-attempt retry may succeed.
        assert_eq!(
            owner.advance(attempt, next, PREFIXES[1], BINDING, true),
            Err(Refusal::Stale)
        );
        assert_eq!(owner.observe().unwrap(), consumed);
    }
    let fresh = claim_current(&mut owner, &candidate);
    owner
        .advance(fresh, next, PREFIXES[1], BINDING, true)
        .unwrap();
    let before = owner.observe().unwrap();
    assert_eq!(before.prefix, PREFIXES[1]);
    owner.record = Some(OwnerRecord {
        fence: u64::MAX,
        ..before
    });
    assert_eq!(owner.challenge(), Err(Refusal::Exhausted));
    assert_eq!(owner.restart(), Err(Refusal::Exhausted));
    owner.revoke().unwrap();
    assert_eq!(owner.observe(), Err(Refusal::Revoked));
}
