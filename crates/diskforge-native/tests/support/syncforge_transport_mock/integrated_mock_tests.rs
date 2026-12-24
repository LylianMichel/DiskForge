#[cfg(test)]
mod integrated {
    use super::super::{
        block_receipts_mock::*,
        fixture_scope::{FixtureEndpoint, FixtureShareScope, Side},
        grant_mock::*,
        pairing_mock::*,
        publication_mock::*,
        sync_contract::*,
    };
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn d(c: &str) -> Digest {
        Digest::new(&c.repeat(64)).unwrap()
    }
    fn context() -> (
        MockPairing,
        MockHandshake,
        FixtureShareScope,
        MockGrant,
        MockRequest,
    ) {
        let e = ExpectedPair {
            pair_id: id("fixture-pair"),
            local_device: id("fixture-b"),
            peer_device: id("fixture-a"),
            share_id: id("fixture-share"),
            nonce: id("fixture-nonce"),
            fingerprint_label: id("fixture-fp-a"),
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
        let p = MockPairing::new(e).unwrap();
        let s = FixtureShareScope::new(
            id("fixture-share"),
            FixtureEndpoint::new(id("fixture-a"), id("folder-a"), 1).unwrap(),
            FixtureEndpoint::new(id("fixture-b"), id("folder-b"), 1).unwrap(),
            FixturePolicy::new(Direction::AToB),
        )
        .unwrap();
        let folder = s.observation_for(Side::B);
        let g = MockGrant {
            pair_id: id("fixture-pair"),
            requester: id("fixture-a"),
            local_side: Side::B,
            folder: folder.clone(),
            revision: 1,
            expires_tick: 8,
            metadata: true,
            send: false,
            receive: true,
            revoked: false,
        };
        let r = MockRequest {
            pair_id: id("fixture-pair"),
            requester: id("fixture-a"),
            folder,
            revision: 1,
            intent: Intent::ReceiveIntoFolder,
        };
        (p, h, s, g, r)
    }
    fn transfer() -> (
        CommitIntent,
        ReceiptLedger,
        Vec<MockReceipt>,
        CommitObservation,
    ) {
        let blocks = vec![
            BlockEvidence {
                offset: 0,
                size_bytes: 4,
                digest_label: d("a"),
            },
            BlockEvidence {
                offset: 4,
                size_bytes: 3,
                digest_label: d("b"),
            },
        ];
        let p = BlockPlan::new(id("fixture-plan"), 1, 7, 10, blocks.clone()).unwrap();
        let receipts = blocks
            .into_iter()
            .map(|block| MockReceipt {
                plan_id: id("fixture-plan"),
                generation: 1,
                block,
            })
            .collect();
        let i = CommitIntent {
            plan_id: id("fixture-plan"),
            generation: 1,
            expected_file_digest_label: d("c"),
        };
        let o = CommitObservation {
            plan_id: id("fixture-plan"),
            generation: 1,
            observed_file_digest_label: d("c"),
            observed_size: 7,
            current_fixture_grant: FixtureDecision::InactivePair,
            source_identity_same: true,
            destination_identity_same: true,
            scope_current: true,
            target: TargetObservation::Absent,
            owned_temp: true,
            confirmation_mock: true,
            journal_available: true,
            quota_ok: true,
            source_preserved: true,
        };
        (i, ReceiptLedger::new(p), receipts, o)
    }
    #[test]
    fn unapproved_pair_never_eligible_and_wrong_identity_no_grant() {
        let (mut p, h, s, g, r) = context();
        let (i, mut l, receipts, o) = transfer();
        assert_eq!(decide(&p, &s, &g, &r, 1), FixtureDecision::InactivePair);
        assert_eq!(
            l.record(&receipts[0], decide(&p, &s, &g, &r, 1)),
            Err(BlockError::Unauthorized)
        );
        assert_eq!(
            p.observe(
                &MockHandshake {
                    fingerprint_label: id("fixture-fp-wrong"),
                    ..h
                },
                1
            ),
            Err(PairingRefusal::WrongIdentity)
        );
        assert_eq!(assess(&i, &l, &o), MockCommitDecision::GrantInvalid);
        assert!(!p.can_apply());
        assert!(!s.can_apply());
    }
    #[test]
    fn mock_resume_then_hash_mismatch_never_published() {
        let (mut p, h, s, g, r) = context();
        p.observe(&h, 1).unwrap();
        let (i, mut l, receipts, mut o) = transfer();
        let eligible = decide(&p, &s, &g, &r, 2);
        assert_eq!(eligible, FixtureDecision::EligibleFixtureOnly);
        l.record(&receipts[0], eligible).unwrap();
        l.pause();
        assert_eq!(
            l.resume_mock(&id("fixture-plan"), 1, decide(&p, &s, &g, &r, 3))
                .unwrap(),
            vec![4]
        );
        assert_eq!(
            l.record(&receipts[0], eligible),
            Ok(ReceiptDecision::DuplicateFixture)
        );
        l.record(&receipts[1], eligible).unwrap();
        assert_eq!(l.accepted_bytes(), 7);
        o.current_fixture_grant = decide(&p, &s, &g, &r, 3);
        o.observed_file_digest_label = d("d");
        let refusal = assess(&i, &l, &o);
        assert_eq!(refusal, MockCommitDecision::UnverifiedHashOrSize);
        assert_ne!(
            classify_mock(refusal, true, true, true, true),
            MockResult::RecordedFixturePublished
        );
        o.observed_file_digest_label = d("c");
        let ready = assess(&i, &l, &o);
        assert_eq!(ready, MockCommitDecision::ReadyForMockNativeRevalidation);
        assert_eq!(
            classify_mock(ready, true, true, false, true),
            MockResult::Uncertain
        );
        assert!(!p.can_apply());
    }
    #[test]
    fn revocation_blocks_resume_and_commit_recheck() {
        let (mut p, h, s, g, r) = context();
        p.observe(&h, 1).unwrap();
        let (i, mut l, receipts, mut o) = transfer();
        let ok = decide(&p, &s, &g, &r, 2);
        for receipt in &receipts {
            l.record(receipt, ok).unwrap();
        }
        l.pause();
        p.revoke();
        let denied = decide(&p, &s, &g, &r, 3);
        assert_eq!(denied, FixtureDecision::InactivePair);
        assert_eq!(
            l.resume_mock(&id("fixture-plan"), 1, denied),
            Err(BlockError::Unauthorized)
        );
        o.current_fixture_grant = denied;
        assert_eq!(assess(&i, &l, &o), MockCommitDecision::GrantInvalid);
    }
}
