//! Pure publication precondition assessment. No file, hash calculation, rename or actual commit.
use super::block_receipts_mock::ReceiptLedger;
use super::grant_mock::FixtureDecision;
use super::sync_contract::{Digest, Identifier};
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitIntent {
    pub plan_id: Identifier,
    pub generation: u64,
    pub expected_file_digest_label: Digest,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TargetObservation {
    Absent,
    Exists,
    Unknown,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitObservation {
    pub plan_id: Identifier,
    pub generation: u64,
    pub observed_file_digest_label: Digest,
    pub observed_size: u64,
    pub current_fixture_grant: FixtureDecision,
    pub source_identity_same: bool,
    pub destination_identity_same: bool,
    pub scope_current: bool,
    pub target: TargetObservation,
    pub owned_temp: bool,
    pub confirmation_mock: bool,
    pub journal_available: bool,
    pub quota_ok: bool,
    pub source_preserved: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MockCommitDecision {
    ReadyForMockNativeRevalidation,
    WrongPlan,
    Incomplete,
    UnverifiedHashOrSize,
    GrantInvalid,
    IdentityOrScopeChanged,
    CollisionOrUnknown,
    TempUnproven,
    NoConfirmation,
    JournalUnavailable,
    Quota,
    SourceNotPreserved,
}
/// The positive variant is an inert simulation result; there is no publish method.
pub fn assess(
    intent: &CommitIntent,
    ledger: &ReceiptLedger,
    obs: &CommitObservation,
) -> MockCommitDecision {
    use MockCommitDecision::*;
    let p = ledger.plan();
    if intent.plan_id != *p.plan_id()
        || obs.plan_id != intent.plan_id
        || intent.generation != p.generation()
        || obs.generation != intent.generation
    {
        return WrongPlan;
    }
    if obs.current_fixture_grant != FixtureDecision::EligibleFixtureOnly {
        return GrantInvalid;
    }
    if !obs.source_identity_same || !obs.destination_identity_same || !obs.scope_current {
        return IdentityOrScopeChanged;
    }
    if !obs.source_preserved {
        return SourceNotPreserved;
    }
    if !ledger.complete() {
        return Incomplete;
    }
    if obs.observed_file_digest_label != intent.expected_file_digest_label
        || obs.observed_size != p.total()
    {
        return UnverifiedHashOrSize;
    }
    if obs.target != TargetObservation::Absent {
        return CollisionOrUnknown;
    }
    if !obs.owned_temp {
        return TempUnproven;
    }
    if !obs.confirmation_mock {
        return NoConfirmation;
    }
    if !obs.journal_available {
        return JournalUnavailable;
    }
    if !obs.quota_ok {
        return Quota;
    }
    ReadyForMockNativeRevalidation
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MockResult {
    Refused,
    Uncertain,
    RecordedFixturePublished,
}
/// Classifies a separately simulated receipt; no publication is performed.
pub fn classify_mock(
    decision: MockCommitDecision,
    receipt_unique: bool,
    receipt_matches: bool,
    ack_journal: bool,
    source_preserved: bool,
) -> MockResult {
    if decision != MockCommitDecision::ReadyForMockNativeRevalidation {
        return if receipt_unique {
            MockResult::Uncertain
        } else {
            MockResult::Refused
        };
    }
    if receipt_unique && receipt_matches && ack_journal && source_preserved {
        MockResult::RecordedFixturePublished
    } else {
        MockResult::Uncertain
    }
}
#[cfg(test)]
mod tests {
    use super::super::block_receipts_mock::{BlockEvidence, BlockPlan, MockReceipt};
    use super::*;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn d(c: &str) -> Digest {
        Digest::new(&c.repeat(64)).unwrap()
    }
    fn fixture(complete: bool) -> (CommitIntent, ReceiptLedger, CommitObservation) {
        let b = BlockEvidence {
            offset: 0,
            size_bytes: 7,
            digest_label: d("a"),
        };
        let mut ledger = ReceiptLedger::new(
            BlockPlan::new(id("fixture-plan"), 1, 7, 10, vec![b.clone()]).unwrap(),
        );
        if complete {
            ledger
                .record(
                    &MockReceipt {
                        plan_id: id("fixture-plan"),
                        generation: 1,
                        block: b,
                    },
                    FixtureDecision::EligibleFixtureOnly,
                )
                .unwrap();
        }
        let i = CommitIntent {
            plan_id: id("fixture-plan"),
            generation: 1,
            expected_file_digest_label: d("b"),
        };
        let o = CommitObservation {
            plan_id: id("fixture-plan"),
            generation: 1,
            observed_file_digest_label: d("b"),
            observed_size: 7,
            current_fixture_grant: FixtureDecision::EligibleFixtureOnly,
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
        (i, ledger, o)
    }
    #[test]
    fn synthetic_complete_still_no_publish() {
        let (i, l, o) = fixture(true);
        let d = assess(&i, &l, &o);
        assert_eq!(d, MockCommitDecision::ReadyForMockNativeRevalidation);
        assert_eq!(
            classify_mock(d, true, true, true, true),
            MockResult::RecordedFixturePublished
        );
        assert_eq!(
            classify_mock(d, true, true, false, true),
            MockResult::Uncertain
        )
    }
    #[test]
    fn mismatched_hash_size_and_incomplete() {
        let (i, l, o) = fixture(true);
        assert_eq!(
            assess(
                &i,
                &l,
                &CommitObservation {
                    observed_file_digest_label: d("c"),
                    ..o.clone()
                }
            ),
            MockCommitDecision::UnverifiedHashOrSize
        );
        assert_eq!(
            assess(
                &i,
                &l,
                &CommitObservation {
                    observed_size: 8,
                    ..o
                }
            ),
            MockCommitDecision::UnverifiedHashOrSize
        );
        let (i, l, o) = fixture(false);
        assert_eq!(assess(&i, &l, &o), MockCommitDecision::Incomplete);
    }
    #[test]
    fn stale_scope_grant_identity_collision() {
        let (i, l, o) = fixture(true);
        for (obs, expected) in [
            (
                CommitObservation {
                    generation: 2,
                    ..o.clone()
                },
                MockCommitDecision::WrongPlan,
            ),
            (
                CommitObservation {
                    current_fixture_grant: FixtureDecision::InactivePair,
                    ..o.clone()
                },
                MockCommitDecision::GrantInvalid,
            ),
            (
                CommitObservation {
                    destination_identity_same: false,
                    ..o.clone()
                },
                MockCommitDecision::IdentityOrScopeChanged,
            ),
            (
                CommitObservation {
                    scope_current: false,
                    ..o.clone()
                },
                MockCommitDecision::IdentityOrScopeChanged,
            ),
            (
                CommitObservation {
                    target: TargetObservation::Exists,
                    ..o.clone()
                },
                MockCommitDecision::CollisionOrUnknown,
            ),
            (
                CommitObservation {
                    target: TargetObservation::Unknown,
                    ..o.clone()
                },
                MockCommitDecision::CollisionOrUnknown,
            ),
        ] {
            assert_eq!(assess(&i, &l, &obs), expected)
        }
    }
    #[test]
    fn temp_confirmation_journal_quota_source_required() {
        let (i, l, o) = fixture(true);
        for (obs, expected) in [
            (
                CommitObservation {
                    owned_temp: false,
                    ..o.clone()
                },
                MockCommitDecision::TempUnproven,
            ),
            (
                CommitObservation {
                    confirmation_mock: false,
                    ..o.clone()
                },
                MockCommitDecision::NoConfirmation,
            ),
            (
                CommitObservation {
                    journal_available: false,
                    ..o.clone()
                },
                MockCommitDecision::JournalUnavailable,
            ),
            (
                CommitObservation {
                    quota_ok: false,
                    ..o.clone()
                },
                MockCommitDecision::Quota,
            ),
            (
                CommitObservation {
                    source_preserved: false,
                    ..o.clone()
                },
                MockCommitDecision::SourceNotPreserved,
            ),
        ] {
            let decision = assess(&i, &l, &obs);
            assert_eq!(decision, expected);
            assert_ne!(
                classify_mock(decision, true, true, true, true),
                MockResult::RecordedFixturePublished
            )
        }
    }
}
