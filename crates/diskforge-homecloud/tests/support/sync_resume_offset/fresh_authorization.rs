//! Distinct test-only fresh-pairing continuation over duplex memory or
//! ephemeral localhost payload sockets. The independently live fixture
//! owner remembers its prior authenticated sender ACK. No owner anchor
//! durability, separate device or native/remote authority is provided.
use super::*;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use std::io::{Read, Write};

const LOCAL_SNAPSHOT: &str = "resume-prefix.fixture";

/// Fixture-only independent live OWNER observation, never built from a
/// reloaded local candidate. Not a grant, persistence format or true owner
/// decision. A real separate trusted owner store remains a prerequisite.
struct OwnerAnchor {
    original: DeviceBinding,
    scope: DirectoryScope,
    source: SourceIdentity,
    plan_hash: [u8; 32],
    transfer_nonce: [u8; 32],
    prior_context: [u8; 32],
    generation: u64,
    offset: u64,
    prefix: Digest,
    epoch: u64,
    available: bool,
}

impl OwnerAnchor {
    fn claim(
        &mut self,
        candidate: &Checkpoint,
        generation: u64,
        plan: &Plan,
        observed_source: &[u8],
        current_scope: DirectoryScope,
        current_epoch: u64,
    ) -> Result<([u8; 32], u64), Failure> {
        // Consume on first attempt, even if denied. A receiver cannot
        // change the independently held generation or resurrect the anchor.
        if !self.available {
            return Err(Failure::Binding);
        }
        self.available = false;
        if current_epoch != self.epoch
            || current_scope != self.scope
            || candidate.status != Status::Interrupted
            || candidate.binding != self.original
            || candidate.scope != self.scope
            || candidate.source != self.source
            || candidate.nonce != self.transfer_nonce
            || candidate.plan_hash != self.plan_hash
            || plan.hash() != self.plan_hash
            || candidate.owner_anchor_context.is_some()
            || generation != self.generation
            || candidate.prefix.len() as u64 != self.offset
            || digest(&candidate.prefix) != self.prefix
        {
            return Err(Failure::Binding);
        }
        let (blocks, _, _) = candidate.rehash(plan, observed_source, self.source, current_scope)?;
        if blocks as u64 != self.generation {
            return Err(Failure::Binding);
        }
        Ok((self.prior_context, self.generation))
    }

    fn revoke(&mut self) {
        self.available = false;
    }
}

struct FreshScenario {
    fixture: Fixture,
    source: Vec<u8>,
    plan: Plan,
    checkpoint: Checkpoint,
    anchor: OwnerAnchor,
    policy: GrantPolicy,
    old_challenge: [u8; 32],
}

async fn scenario(transport: SegmentTransport) -> FreshScenario {
    let fixture = Fixture::new();
    let mut source = vec![b'a'; WIRE_BLOCK];
    source.extend(vec![b'b'; WIRE_BLOCK]);
    source.extend_from_slice(b"independent complete third tail");
    let plan = Plan::from_source(&source, WIRE_BLOCK, source.len() as u64);
    let nonce = fresh_pair_nonce().unwrap();
    let (binding, receipt, _) = grant_receipts(&fixture, nonce, "server").await;
    let owner_scope = scope();
    let approval = OwnerApproval::from_owner_confirmation(
        binding,
        owner_scope,
        EPOCH,
        owner_scope.maximum,
        Duration::from_secs(30),
        true,
    )
    .unwrap();
    let mut policy = GrantPolicy::new(EPOCH).unwrap();
    policy.register(receipt, approval, owner_scope).unwrap();
    let mut checkpoint = Checkpoint::new(binding, owner_scope, &plan);
    // Initial agreed identifier, known before transfer, not loaded from a
    // candidate. The sender's verified MAC covers it in the transcript.
    let transfer_nonce = checkpoint.nonce;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        attempt_with_transport(
            transport,
            &fixture,
            &plan,
            &source,
            IDENTITY,
            owner_scope,
            true,
            &mut checkpoint,
            &mut policy,
            SegmentFault::CutMidThird,
            &mut rx,
            &mut tx,
        )
        .await,
        Err(Failure::Interrupted)
    );
    assert_eq!(checkpoint.status, Status::Interrupted);
    assert_eq!(checkpoint.prefix.len(), 2 * WIRE_BLOCK);
    assert_eq!(tx.sent, (2 * WIRE_BLOCK + 17) as u64);
    assert_eq!(tx.sent, rx.received);
    assert_eq!(rx.observed_peer_pin, Some(binding.peer_pin));
    assert_eq!(tx.observed_peer_pin, Some(binding.local_pin));

    // Sender observed an authenticated ACK for the third block. It is
    // sent only AFTER the two preceding blocks were verified and recorded
    // by segment_receive. Use sender's own observation and source bytes,
    // not the receiver's claimed offset, bytes, or generation.
    let offset = tx.authenticated_ack_offset.unwrap();
    assert_eq!(offset, (2 * WIRE_BLOCK) as u64);
    let prior_context = tx.authenticated_ack_context.unwrap();
    let anchor = OwnerAnchor {
        original: binding,
        scope: owner_scope,
        source: IDENTITY,
        plan_hash: plan.hash(),
        transfer_nonce,
        prior_context,
        generation: offset / WIRE_BLOCK as u64,
        offset,
        prefix: digest(&source[..offset as usize]),
        epoch: EPOCH,
        available: true,
    };
    assert_eq!(anchor.generation, 2);
    FreshScenario {
        fixture,
        source,
        plan,
        checkpoint,
        anchor,
        policy,
        old_challenge: tx.sender_challenge.unwrap(),
    }
}

/// Persist only a tiny synthetic local receipt generation and prefix in a
/// fixed fixture file, deliberately abandoning the old in-memory prefix.
/// The other historical fields are carried only as test metadata; no
/// credential, old pairing receipt, grant, key, authority or hash state
/// is written. This is NOT the dormant native SQLite checkpoint adapter.
fn reload_local(
    fixture: &Fixture,
    previous: Checkpoint,
    generation: u64,
    retained: usize,
) -> (Checkpoint, u64) {
    assert_eq!(previous.status, Status::Interrupted);
    assert!(retained > 0 && retained <= previous.prefix.len());
    assert_eq!(retained % WIRE_BLOCK, 0);
    assert_eq!(generation, (retained / WIRE_BLOCK) as u64);
    let dir = Dir::open_ambient_dir(&fixture.0, ambient_authority()).unwrap();
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    {
        let mut file = dir.open_with(LOCAL_SNAPSHOT, &options).unwrap();
        file.write_all(&generation.to_be_bytes()).unwrap();
        file.write_all(&previous.prefix[..retained]).unwrap();
        file.sync_all().unwrap();
    }
    let Checkpoint {
        binding,
        scope,
        source,
        plan_hash,
        nonce,
        last_session: _,
        owner_anchor_context,
        prefix,
        status,
    } = previous;
    assert!(owner_anchor_context.is_none());
    drop(prefix);
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = dir.open_with(LOCAL_SNAPSHOT, &options).unwrap();
    assert!(file.metadata().unwrap().is_file());
    assert_eq!(file.metadata().unwrap().len(), (retained + 8) as u64);
    // Exact bounded reload; an on-disk number and bytes are only candidates.
    let mut raw = Zeroizing::new(Vec::new());
    file.take((MAX_CAPTURE + 9) as u64)
        .read_to_end(&mut raw)
        .unwrap();
    assert_eq!(raw.len(), retained + 8);
    let loaded_generation = u64::from_be_bytes(raw[..8].try_into().unwrap());
    (
        Checkpoint {
            binding,
            scope,
            source,
            plan_hash,
            nonce,
            last_session: None,
            owner_anchor_context: None,
            prefix: Zeroizing::new(raw[8..].to_vec()),
            status,
        },
        loaded_generation,
    )
}

// Test fixture lifetime guard: a dropped async attempt also tombstones
// the newly observed pairing. No owner policy or receipt is persisted.
struct FreshGrant<'a> {
    policy: &'a mut GrantPolicy,
    binding: DeviceBinding,
    finalized: bool,
}

impl FreshGrant<'_> {
    fn finish(mut self) -> Result<(), Failure> {
        self.policy
            .revoke(self.binding.pairing_nonce)
            .map_err(Failure::Grant)?;
        self.finalized = true;
        Ok(())
    }
}

impl Drop for FreshGrant<'_> {
    fn drop(&mut self) {
        if !self.finalized {
            let _ = self.policy.revoke(self.binding.pairing_nonce);
        }
    }
}

/// New actual pairing and new grant in the retained LIVE owner policy.
/// The old grant is explicitly revoked, not renewed or restored. The
/// synthetic owner decision is a separate confirmation at registration.
/// Return no extra payload on any preflight/anchor refusal.
async fn fresh_attempt(
    transport: SegmentTransport,
    fixture: &Fixture,
    source: &[u8],
    plan: &Plan,
    checkpoint: &mut Checkpoint,
    generation: u64,
    anchor: &mut OwnerAnchor,
    policy: &mut GrantPolicy,
    current_scope: DirectoryScope,
    current_epoch: u64,
    owner_confirmed: bool,
    fault: SegmentFault,
    fresh_binding: &mut Option<DeviceBinding>,
    rx: &mut SegmentAudit,
    tx: &mut SegmentAudit,
) -> Result<(), Failure> {
    // A previous connection ending does not imply transfer permission has
    // been renewed. Here the owner independently invalidates that pairing.
    if let Err(error) = policy.revoke(anchor.original.pairing_nonce) {
        checkpoint.status = Status::Sealed;
        anchor.revoke();
        return Err(Failure::Grant(error));
    }
    // Actual policy must no longer accept the historical pairing, even
    // before any new receipt exists. A changed owner epoch is also refusal.
    let old_refusal = check_grant(
        policy,
        anchor.original,
        anchor.scope,
        current_scope,
        [0xA7; 32], // nonzero observation nonce; revoked grant must refuse before replay
    );
    if !matches!(
        old_refusal,
        Err(Failure::Grant(
            Refusal::RevokedOrUnknown | Refusal::StaleEpoch
        ))
    ) {
        checkpoint.status = Status::Sealed;
        anchor.revoke();
        return Err(Failure::Binding);
    }
    let claimed = anchor.claim(
        checkpoint,
        generation,
        plan,
        source,
        current_scope,
        current_epoch,
    );
    checkpoint.status = Status::Sealed;
    let anchor_context = claimed?;
    // Even a positive anchor check alone never creates eligibility.
    let fresh_nonce = fresh_pair_nonce().map_err(|_| Failure::Binding)?;
    if fresh_nonce == anchor.original.pairing_nonce || fresh_nonce == checkpoint.nonce {
        return Err(Failure::Binding);
    }
    let (binding, receipt, _) = grant_receipts(fixture, fresh_nonce, "server").await;
    *fresh_binding = Some(binding);
    let grant = FreshGrant {
        policy,
        binding,
        finalized: false,
    };
    let result = async {
        if binding.pairing_nonce != fresh_nonce
            || binding.local_pin != anchor.original.local_pin
            || binding.peer_pin != anchor.original.peer_pin
        {
            return Err(Failure::Binding);
        }
        let approval = OwnerApproval::from_owner_confirmation(
            binding,
            current_scope,
            current_epoch,
            current_scope.maximum,
            Duration::from_secs(30),
            owner_confirmed,
        )
        .map_err(Failure::Grant)?;
        grant
            .policy
            .register(receipt, approval, current_scope)
            .map_err(Failure::Grant)?;
        // New receipt and exact original anchored context only. No old
        // policy decision is reused; every retained block is rehashed and
        // bookkeeping reconstructed only after the new live grant.
        checkpoint.binding = binding;
        checkpoint.owner_anchor_context = Some(anchor_context);
        checkpoint.status = Status::Interrupted;
        attempt_with_transport(
            transport,
            fixture,
            plan,
            source,
            anchor.source,
            current_scope,
            true, // fixture owner approval was separately constructed above
            checkpoint,
            &mut *grant.policy,
            fault,
            rx,
            tx,
        )
        .await
    }
    .await;
    // Terminal on both success and failure, even a refused registration.
    // No pairing nonce is ever reused or reconstructed from the snapshot.
    grant.finish()?;
    result
}

fn assert_snapshot_intact(fixture: &Fixture, generation: u64, prefix: &[u8]) {
    let dir = Dir::open_ambient_dir(&fixture.0, ambient_authority()).unwrap();
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = dir.open_with(LOCAL_SNAPSHOT, &options).unwrap();
    let mut actual = Vec::new();
    file.take((MAX_CAPTURE + 9) as u64)
        .read_to_end(&mut actual)
        .unwrap();
    assert_eq!(actual[..8], generation.to_be_bytes());
    assert_eq!(&actual[8..], prefix);
}

fn assert_no_grant(policy: &mut GrantPolicy, binding: DeviceBinding) {
    assert_eq!(
        check_grant(
            policy,
            binding,
            scope(),
            scope(),
            fresh_pair_nonce().unwrap(),
        ),
        Err(Failure::Grant(Refusal::RevokedOrUnknown))
    );
}

async fn run_fresh_pairing_after_old_revoke_resumes_reloaded_anchored_prefix(
    transport: SegmentTransport,
) {
    let mut s = scenario(transport).await;
    let original = s.anchor.original;
    let (mut checkpoint, generation) = reload_local(&s.fixture, s.checkpoint, 2, 2 * WIRE_BLOCK);
    let mut fresh = None;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    fresh_attempt(
        transport,
        &s.fixture,
        &s.source,
        &s.plan,
        &mut checkpoint,
        generation,
        &mut s.anchor,
        &mut s.policy,
        scope(),
        EPOCH,
        true,
        SegmentFault::None,
        &mut fresh,
        &mut rx,
        &mut tx,
    )
    .await
    .unwrap();
    let fresh = fresh.unwrap();
    assert_ne!(fresh.pairing_nonce, original.pairing_nonce);
    assert_eq!(fresh.local_pin, original.local_pin);
    assert_eq!(fresh.peer_pin, original.peer_pin);
    assert_eq!(rx.observed_peer_pin, Some(fresh.peer_pin));
    assert_eq!(tx.observed_peer_pin, Some(fresh.local_pin));
    assert_eq!(checkpoint.status, Status::Complete);
    assert_eq!(checkpoint.prefix.as_slice(), s.source.as_slice());
    assert_eq!(rx.first_offset, Some((2 * WIRE_BLOCK) as u64));
    assert_eq!(tx.first_offset, rx.first_offset);
    assert_eq!(rx.received, (s.source.len() - 2 * WIRE_BLOCK) as u64);
    assert_eq!(tx.sent, rx.received);
    assert_ne!(tx.sender_challenge, Some(s.old_challenge));
    assert!(!s.anchor.available);
    assert_no_grant(&mut s.policy, original);
    assert_no_grant(&mut s.policy, fresh);

    // Same exact local history/anchor cannot issue another fresh grant.
    let mut attempted = None;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        fresh_attempt(
            transport,
            &s.fixture,
            &s.source,
            &s.plan,
            &mut checkpoint,
            generation,
            &mut s.anchor,
            &mut s.policy,
            scope(),
            EPOCH,
            true,
            SegmentFault::None,
            &mut attempted,
            &mut rx,
            &mut tx,
        )
        .await,
        Err(Failure::Binding)
    );
    assert!(attempted.is_none());
    assert_eq!(rx.received + tx.sent, 0);
    assert_snapshot_intact(&s.fixture, 2, &s.source[..2 * WIRE_BLOCK]);
}

#[tokio::test]
async fn p14_024_fresh_pairing_after_old_revoke_resumes_reloaded_anchored_prefix() {
    run_fresh_pairing_after_old_revoke_resumes_reloaded_anchored_prefix(SegmentTransport::Duplex)
        .await;
}

// Same exact protocol/fixture, but both interrupted and resumed payload
// segments use the existing bounded localhost TCP socket factory.
// Pairing still uses the separate synthetic grant_receipts path.
#[tokio::test]
async fn p14_024_fresh_pairing_tcp_loopback_after_interruption_resumes_verified_suffix() {
    run_fresh_pairing_after_old_revoke_resumes_reloaded_anchored_prefix(
        SegmentTransport::TcpLoopback,
    )
    .await;
}

#[tokio::test]
async fn p14_024_tcp_loopback_resume_refuses_wrong_peer_before_payload() {
    let mut s = scenario(SegmentTransport::TcpLoopback).await;
    let original = s.anchor.original;
    let (mut checkpoint, generation) = reload_local(&s.fixture, s.checkpoint, 2, 2 * WIRE_BLOCK);
    let mut fresh = None;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        fresh_attempt(
            SegmentTransport::TcpLoopback,
            &s.fixture,
            &s.source,
            &s.plan,
            &mut checkpoint,
            generation,
            &mut s.anchor,
            &mut s.policy,
            scope(),
            EPOCH,
            true,
            SegmentFault::WrongPin,
            &mut fresh,
            &mut rx,
            &mut tx,
        )
        .await,
        Err(Failure::Binding)
    );
    let fresh = fresh.expect("fresh fixture pairing completed before payload TLS verification");
    assert_ne!(fresh.pairing_nonce, original.pairing_nonce);
    assert_eq!(fresh.local_pin, original.local_pin);
    assert_eq!(fresh.peer_pin, original.peer_pin);
    let alternate_pin = s.fixture.pin("server-alt");
    assert_ne!(alternate_pin, fresh.peer_pin);
    assert_eq!(rx.observed_peer_pin, Some(alternate_pin));
    assert_eq!(tx.observed_peer_pin, Some(fresh.local_pin));
    assert_eq!(checkpoint.status, Status::Sealed);
    assert_eq!(checkpoint.prefix.as_slice(), &s.source[..2 * WIRE_BLOCK]);
    assert_eq!(rx.received, 0);
    assert_eq!(tx.sent, 0);
    assert_eq!(rx.first_offset, None);
    assert_eq!(tx.first_offset, None);
    assert!(tx.sender_challenge.is_none());
    assert!(!s.anchor.available);
    assert_no_grant(&mut s.policy, original);
    assert_no_grant(&mut s.policy, fresh);
    assert_snapshot_intact(&s.fixture, 2, &s.source[..2 * WIRE_BLOCK]);
}

#[tokio::test]
async fn p14_024_independent_owner_anchor_rejects_consistent_earlier_nonzero_prefix() {
    let mut s = scenario(SegmentTransport::Duplex).await;
    // A coherent local rollback to a valid smaller historical prefix,
    // not corruption or zero offset. Local content verification succeeds.
    let (mut checkpoint, generation) = reload_local(&s.fixture, s.checkpoint, 1, WIRE_BLOCK);
    assert_eq!(
        checkpoint
            .rehash(&s.plan, &s.source, IDENTITY, scope())
            .unwrap()
            .0,
        1
    );
    let mut fresh = None;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        fresh_attempt(
            SegmentTransport::Duplex,
            &s.fixture,
            &s.source,
            &s.plan,
            &mut checkpoint,
            generation,
            &mut s.anchor,
            &mut s.policy,
            scope(),
            EPOCH,
            true,
            SegmentFault::None,
            &mut fresh,
            &mut rx,
            &mut tx,
        )
        .await,
        Err(Failure::Binding)
    );
    assert!(fresh.is_none());
    assert!(!s.anchor.available);
    assert_eq!(checkpoint.status, Status::Sealed);
    assert_eq!(checkpoint.prefix.as_slice(), &s.source[..WIRE_BLOCK]);
    assert_eq!(rx.received + tx.sent, 0);
    assert_no_grant(&mut s.policy, s.anchor.original);
    assert_snapshot_intact(&s.fixture, 1, &s.source[..WIRE_BLOCK]);
}

#[tokio::test]
async fn p14_024_fresh_pairing_without_owner_or_with_replayed_challenge_reads_no_bytes() {
    for case in 0..4 {
        let mut s = scenario(SegmentTransport::Duplex).await;
        let (mut checkpoint, generation) =
            reload_local(&s.fixture, s.checkpoint, 2, 2 * WIRE_BLOCK);
        let mut fresh = None;
        let mut rx = SegmentAudit::default();
        let mut tx = SegmentAudit::default();
        let mut epoch = EPOCH;
        let (owner, fault, expected) = match case {
            0 => (
                false,
                SegmentFault::None,
                Failure::Grant(Refusal::OwnerConfirmationRequired),
            ),
            1 => (
                true,
                SegmentFault::ReplayChallenge(s.old_challenge),
                Failure::Binding,
            ),
            2 => {
                s.anchor.revoke();
                (true, SegmentFault::None, Failure::Binding)
            }
            3 => {
                epoch += 1;
                s.policy.advance_epoch(epoch).unwrap();
                (true, SegmentFault::None, Failure::Binding)
            }
            _ => unreachable!(),
        };
        assert_eq!(
            fresh_attempt(
                SegmentTransport::Duplex,
                &s.fixture,
                &s.source,
                &s.plan,
                &mut checkpoint,
                generation,
                &mut s.anchor,
                &mut s.policy,
                scope(),
                epoch,
                owner,
                fault,
                &mut fresh,
                &mut rx,
                &mut tx,
            )
            .await,
            Err(expected)
        );
        assert_eq!(rx.received + tx.sent, 0);
        assert_eq!(checkpoint.prefix.as_slice(), &s.source[..2 * WIRE_BLOCK]);
        assert_eq!(checkpoint.status, Status::Sealed);
        if case < 2 {
            assert_no_grant(&mut s.policy, fresh.expect("fresh pairing occurred"));
        } else {
            assert!(fresh.is_none());
        }
        if case != 3 {
            assert_no_grant(&mut s.policy, s.anchor.original);
        }
        assert!(!s.anchor.available);
        assert_snapshot_intact(&s.fixture, 2, &s.source[..2 * WIRE_BLOCK]);
    }
}
