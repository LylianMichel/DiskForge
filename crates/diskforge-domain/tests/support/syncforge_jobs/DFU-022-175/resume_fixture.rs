//! #175 pure shared owner checkpoint proposal, no JobRef allocation, scheduler,
//! job store, queue, transport, resume, restore, mutation or effect.
#[path = "../P14-033-173/backup_plan.rs"]
pub mod backup;
#[path = "../P14-031-171/quota_preview.rs"]
pub mod quota;
#[path = "../P14-030-170/schedule_preview.rs"]
pub mod schedule;
use quota::Verdict as QuotaPreview;
use schedule::Preview as SchedulePreview;
const MAX_SAFE: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    // Fixture-only opaque numeric correlations; not actual identities or
    // grants. Future owner reuses #145/#157/#159 typed scope and policy.
    pub pair: u64,
    pub plan_id: u64,
    pub share: u64,
    pub folder: u64,
    pub generation: u64,
    pub policy_revision: u64,
    pub version: u64,
}
impl Scope {
    fn bounded(&self) -> bool {
        [
            self.pair,
            self.plan_id,
            self.share,
            self.folder,
            self.generation,
            self.policy_revision,
            self.version,
        ]
        .iter()
        .all(|n| (1..=MAX_SAFE).contains(n))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Planned,
    InterruptedPartial,
    VerifiedUnpublished,
    PublishedObserved,
    Uncertain,
}
/// Generic K borrows the owner's correlation type (fixture ID in tests).
/// No parallel JobRef enum/allocator; integration uses actual #80/#113
/// JobRef and existing owner registry after a sync-specific reviewed contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Checkpoint<K> {
    pub job: K,
    pub scope: Scope,
    pub phase: Phase,
    pub total_bytes: u64,
    pub observed_prefix: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FreshObservation {
    pub scope: Scope,
    pub explicit_recheck_needed_and_observed: bool,
    pub prefix_checked_fixture: bool,
    pub target_absent_fixture: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Opinion {
    NoNewTask,
    ManualReview,
    RecheckOwnerOnly,
    AlreadyPublishedNoRetry,
    RefuseMismatch,
    RefuseMalformed,
}
pub fn review<K: Eq>(
    existing: &Checkpoint<K>,
    requested_job: &K,
    observation: FreshObservation,
    planned: SchedulePreview,
    quota: QuotaPreview,
) -> Opinion {
    if !existing.scope.bounded()
        || !observation.scope.bounded()
        || existing.total_bytes > MAX_SAFE
        || existing.observed_prefix > existing.total_bytes
        || (matches!(
            existing.phase,
            Phase::VerifiedUnpublished | Phase::PublishedObserved
        ) && existing.observed_prefix != existing.total_bytes)
        || (existing.phase == Phase::Planned && existing.observed_prefix != 0)
    {
        return Opinion::RefuseMalformed;
    }
    if &existing.job != requested_job || existing.scope != observation.scope {
        return Opinion::RefuseMismatch;
    }
    // An observed publication is historical and cannot authorize a retry.
    if existing.phase == Phase::PublishedObserved {
        return Opinion::AlreadyPublishedNoRetry;
    }
    if matches!(
        existing.phase,
        Phase::Uncertain | Phase::VerifiedUnpublished
    ) {
        return Opinion::ManualReview;
    }
    if matches!(
        planned,
        SchedulePreview::Disabled
            | SchedulePreview::Cancelled
            | SchedulePreview::Paused
            | SchedulePreview::NotDue
    ) {
        return Opinion::NoNewTask;
    }
    // Proposal outputs are never permits; uncertain quota, stale proof or
    // collision stops here. No actual prefix, hash, target, or grant read.
    if !matches!(quota, QuotaPreview::RecheckNativeOwner { .. })
        || !observation.explicit_recheck_needed_and_observed
        || !observation.target_absent_fixture
        || (existing.phase == Phase::InterruptedPartial && !observation.prefix_checked_fixture)
    {
        return Opinion::ManualReview;
    }
    Opinion::RecheckOwnerOnly
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope {
            pair: 1,
            plan_id: 7,
            share: 2,
            folder: 3,
            generation: 4,
            policy_revision: 5,
            version: 6,
        }
    }
    fn checkpoint(phase: Phase) -> Checkpoint<&'static str> {
        Checkpoint {
            job: "synthetic-existing-owner-job",
            scope: scope(),
            phase,
            total_bytes: 42,
            observed_prefix: match phase {
                Phase::Planned => 0,
                Phase::PublishedObserved | Phase::VerifiedUnpublished => 42,
                _ => 20,
            },
        }
    }
    fn obs() -> FreshObservation {
        FreshObservation {
            scope: scope(),
            explicit_recheck_needed_and_observed: true,
            prefix_checked_fixture: true,
            target_absent_fixture: true,
        }
    }
    fn q() -> QuotaPreview {
        QuotaPreview::RecheckNativeOwner {
            required_space_bytes: 65578,
            block_bytes: 65536,
            next_quota_usage_bytes: 42,
        }
    }
    #[test]
    fn same_checkpoint_repeated_never_creates_job_or_mutates() {
        let c = checkpoint(Phase::InterruptedPartial);
        let old = c.clone();
        assert_eq!(
            review(
                &c,
                &c.job,
                obs(),
                SchedulePreview::RevalidationRequired,
                q()
            ),
            Opinion::RecheckOwnerOnly
        );
        assert_eq!(
            review(
                &c,
                &c.job,
                obs(),
                SchedulePreview::RevalidationRequired,
                q()
            ),
            Opinion::RecheckOwnerOnly
        );
        assert_eq!(c, old);
        let done = checkpoint(Phase::PublishedObserved);
        for p in [
            SchedulePreview::DueForManualReview,
            SchedulePreview::RevalidationRequired,
        ] {
            assert_eq!(
                review(&done, &done.job, obs(), p, q()),
                Opinion::AlreadyPublishedNoRetry
            );
        }
    }
    #[test]
    fn misbinding_stale_scope_and_uncertain_refused() {
        let c = checkpoint(Phase::InterruptedPartial);
        let mut observation = obs();
        observation.scope.generation += 1;
        assert_eq!(
            review(
                &c,
                &c.job,
                observation,
                SchedulePreview::RevalidationRequired,
                q()
            ),
            Opinion::RefuseMismatch
        );
        let mut changed_plan = obs();
        changed_plan.scope.plan_id += 1;
        assert_eq!(
            review(
                &c,
                &c.job,
                changed_plan,
                SchedulePreview::RevalidationRequired,
                q()
            ),
            Opinion::RefuseMismatch
        );
        assert_eq!(
            review(
                &c,
                &"other",
                obs(),
                SchedulePreview::RevalidationRequired,
                q()
            ),
            Opinion::RefuseMismatch
        );
        for p in [Phase::Uncertain, Phase::VerifiedUnpublished] {
            let x = checkpoint(p);
            assert_eq!(
                review(&x, &x.job, obs(), SchedulePreview::DueForManualReview, q()),
                Opinion::ManualReview
            );
        }
    }
    #[test]
    fn paused_missing_proof_quota_collision_and_invalid_checkpoint_block() {
        let c = checkpoint(Phase::InterruptedPartial);
        assert_eq!(
            review(&c, &c.job, obs(), SchedulePreview::Paused, q()),
            Opinion::NoNewTask
        );
        assert_eq!(
            review(
                &c,
                &c.job,
                obs(),
                SchedulePreview::RevalidationRequired,
                QuotaPreview::QuotaExceeded
            ),
            Opinion::ManualReview
        );
        let mut o = obs();
        o.prefix_checked_fixture = false;
        assert_eq!(
            review(&c, &c.job, o, SchedulePreview::RevalidationRequired, q()),
            Opinion::ManualReview
        );
        let mut o = obs();
        o.target_absent_fixture = false;
        assert_eq!(
            review(&c, &c.job, o, SchedulePreview::DueForManualReview, q()),
            Opinion::ManualReview
        );
        let mut malformed = c.clone();
        malformed.observed_prefix = 43;
        assert_eq!(
            review(
                &malformed,
                &malformed.job,
                obs(),
                SchedulePreview::DueForManualReview,
                q()
            ),
            Opinion::RefuseMalformed
        );
    }
    #[test]
    fn restoration_distinct_fixture_is_not_authority() {
        use backup::*;
        let v = FixtureVersion {
            version: 1,
            root: 2,
            object: 3,
            size: 42,
            digest: [42; 32],
        };
        assert!(propose(
            PlanKind::RestoreDistinctTarget,
            v,
            Target::Absent { root: 2, parent: 4 },
            true,
            QuotaHint::PreviewEnough
        )
        .is_err());
        let p = propose(
            PlanKind::RestoreDistinctTarget,
            v,
            Target::Absent { root: 4, parent: 5 },
            true,
            QuotaHint::PreviewEnough,
        )
        .unwrap();
        assert_eq!(
            review_fixture(
                &p,
                Some(FixtureProof {
                    size: 42,
                    digest: [42; 32],
                    source_preserved: true,
                    distinct_target: true
                })
            ),
            Ok(Review::MatchingFixtureOnly)
        );
    }
}
