//! Proposed read-only FileForge -> shared transfer projection. No registry,
//! command, worker, queue, cancellation, confirmation or filesystem operation.
//! The existing owner must supply the actual live binding; never from renderer,
//! an intent or an old journal entry.
use super::operations::{Observation, OperationSnapshot, OperationStatus};
use crate::contracts::{
    Contract, ErrorCode, Job, JobKind, JobRef, JobResult, JobStatus, Payload, Progress, SafeNumber,
    TransferOutcome, VERSION,
};

/// A correlation supplied by the future trusted owner, not a capability.
/// Do not construct from a display path, an intent ID, or a historical row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExistingJobBinding {
    pub job_ref: JobRef,
    pub journal_id: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionRefusal {
    HistoricalObservation,
    WrongKindOrIdentity,
    InvalidMeasure,
    InconsistentPublication,
    InvalidContract,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancelHint {
    OnlyRequestToOwner,
    NoLongerCancellable,
}

/// One polling projection to use in both views. No new job ID, event sequence
/// or phase is inferred from progress. The status/partial flags originate in
/// #83; no raw path, error string, hash or name leaves the projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonTransferView {
    pub job: Job,
    pub partial_recorded: bool,
    pub manual_review_required: bool,
    pub cancel_hint: CancelHint,
}

pub fn project_live_transfer(
    binding: &ExistingJobBinding,
    observed: &OperationSnapshot,
) -> Result<CommonTransferView, ProjectionRefusal> {
    use ProjectionRefusal::*;
    if observed.observation != Observation::Live {
        return Err(HistoricalObservation);
    }
    if binding.job_ref.kind != JobKind::Transfer
        || binding.journal_id == 0
        || binding.journal_id != observed.journal_id
        || SafeNumber::try_from(observed.journal_id).is_err()
    {
        return Err(WrongKindOrIdentity);
    }
    let processed =
        SafeNumber::try_from(observed.observed_copied_bytes).map_err(|_| InvalidMeasure)?;
    let total = SafeNumber::try_from(observed.total_bytes).map_err(|_| InvalidMeasure)?;
    if observed.observed_copied_bytes > observed.total_bytes {
        return Err(InvalidMeasure);
    }
    // A row flagged for manual review cannot be presented as an
    // actively cancellable operation; inconsistent owner observations stop.
    if observed.status == OperationStatus::Running && observed.manual_review_required {
        return Err(InconsistentPublication);
    }
    let complete_bytes = processed == total;
    let (status, complete, result, error, cancel_hint) = match observed.status {
        OperationStatus::Running => (
            JobStatus::Running,
            false,
            None,
            None,
            CancelHint::OnlyRequestToOwner,
        ),
        OperationStatus::CopyPublished => {
            if !complete_bytes || observed.partial_recorded || observed.manual_review_required {
                return Err(InconsistentPublication);
            }
            (
                JobStatus::Completed,
                true,
                Some(JobResult::Transfer {
                    outcome: TransferOutcome::Published,
                }),
                None,
                CancelHint::NoLongerCancellable,
            )
        }
        OperationStatus::Interrupted => (
            JobStatus::Interrupted,
            false,
            None,
            None,
            CancelHint::NoLongerCancellable,
        ),
        OperationStatus::Failed => (
            JobStatus::Failed,
            false,
            None,
            None,
            CancelHint::NoLongerCancellable,
        ),
        OperationStatus::VerifiedUnpublished => {
            if !complete_bytes || !observed.partial_recorded || !observed.manual_review_required {
                return Err(InconsistentPublication);
            }
            (
                JobStatus::Failed,
                false,
                Some(JobResult::Transfer {
                    outcome: TransferOutcome::VerifiedUnpublished,
                }),
                None,
                CancelHint::NoLongerCancellable,
            )
        }
        OperationStatus::NeedsReview => (
            JobStatus::Uncertain,
            false,
            None,
            Some(ErrorCode::UnknownResult),
            CancelHint::NoLongerCancellable,
        ),
    };
    let job = Job {
        job_ref: binding.job_ref.clone(),
        status,
        complete,
        result,
        error,
        progress: Some(Progress {
            processed_bytes: Some(processed),
            total_bytes: Some(total),
            processed_entries: None,
            total_entries: None,
        }),
    };
    Contract {
        version: VERSION,
        payload: Payload::Job(job.clone()),
    }
    .encode()
    .map_err(|_| InvalidContract)?;
    Ok(CommonTransferView {
        job,
        partial_recorded: observed.partial_recorded,
        manual_review_required: observed.manual_review_required,
        cancel_hint,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{OpaqueId, JS_MAX_SAFE};
    fn binding(id: u64, kind: JobKind) -> ExistingJobBinding {
        ExistingJobBinding {
            job_ref: JobRef {
                kind,
                id: OpaqueId::try_from("fixture-session-job".to_owned()).unwrap(),
            },
            journal_id: id,
        }
    }
    fn observed(status: OperationStatus) -> OperationSnapshot {
        OperationSnapshot {
            journal_id: 42,
            observation: Observation::Live,
            status,
            total_bytes: 9,
            observed_copied_bytes: 9,
            partial_recorded: false,
            manual_review_required: false,
        }
    }
    #[test]
    fn both_views_receive_identical_existing_job_not_a_second_id() {
        let binding = binding(42, JobKind::Transfer);
        let sample = observed(OperationStatus::Running);
        let explorer = project_live_transfer(&binding, &sample).unwrap();
        let transfers = project_live_transfer(&binding, &sample).unwrap();
        assert_eq!(explorer, transfers);
        assert_eq!(explorer.job.job_ref, binding.job_ref);
        assert_eq!(explorer.job.status, JobStatus::Running);
        assert!(!explorer.job.complete);
        assert_eq!(explorer.job.result, None);
        assert_eq!(explorer.cancel_hint, CancelHint::OnlyRequestToOwner);
        // 100% data observed never implies success/publication.
        assert_eq!(
            explorer.job.progress.unwrap().processed_bytes,
            Some(SafeNumber::try_from(9).unwrap())
        );
    }
    #[test]
    fn publication_requires_actual_owner_status_and_consistent_evidence_flags() {
        let binding = binding(42, JobKind::Transfer);
        let mut sample = observed(OperationStatus::CopyPublished);
        let view = project_live_transfer(&binding, &sample).unwrap();
        assert!(view.job.complete);
        assert_eq!(
            view.job.result,
            Some(JobResult::Transfer {
                outcome: TransferOutcome::Published
            })
        );
        assert_eq!(view.cancel_hint, CancelHint::NoLongerCancellable);
        sample.partial_recorded = true;
        assert_eq!(
            project_live_transfer(&binding, &sample),
            Err(ProjectionRefusal::InconsistentPublication)
        );
        sample.partial_recorded = false;
        sample.observed_copied_bytes = 8;
        assert_eq!(
            project_live_transfer(&binding, &sample),
            Err(ProjectionRefusal::InconsistentPublication)
        );
    }
    #[test]
    fn verified_unpublished_and_uncertain_are_never_success_or_cancel() {
        let binding = binding(42, JobKind::Transfer);
        let mut sample = observed(OperationStatus::VerifiedUnpublished);
        sample.partial_recorded = true;
        sample.manual_review_required = true;
        let view = project_live_transfer(&binding, &sample).unwrap();
        assert!(!view.job.complete);
        assert_eq!(view.job.status, JobStatus::Failed);
        assert_eq!(
            view.job.result,
            Some(JobResult::Transfer {
                outcome: TransferOutcome::VerifiedUnpublished
            })
        );
        assert_eq!(view.cancel_hint, CancelHint::NoLongerCancellable);
        sample.status = OperationStatus::NeedsReview;
        let view = project_live_transfer(&binding, &sample).unwrap();
        assert_eq!(view.job.status, JobStatus::Uncertain);
        assert_eq!(view.job.result, None);
        assert_eq!(view.job.error, Some(ErrorCode::UnknownResult));
    }
    #[test]
    fn history_stale_other_kind_and_invalid_progress_refused() {
        let mut sample = observed(OperationStatus::Running);
        assert_eq!(
            project_live_transfer(&binding(41, JobKind::Transfer), &sample),
            Err(ProjectionRefusal::WrongKindOrIdentity)
        );
        assert_eq!(
            project_live_transfer(&binding(42, JobKind::Scan), &sample),
            Err(ProjectionRefusal::WrongKindOrIdentity)
        );
        sample.observation = Observation::Journal;
        assert_eq!(
            project_live_transfer(&binding(42, JobKind::Transfer), &sample),
            Err(ProjectionRefusal::HistoricalObservation)
        );
        sample.observation = Observation::Live;
        sample.observed_copied_bytes = 10;
        assert_eq!(
            project_live_transfer(&binding(42, JobKind::Transfer), &sample),
            Err(ProjectionRefusal::InvalidMeasure)
        );
        sample.observed_copied_bytes = 9;
        sample.manual_review_required = true;
        assert_eq!(
            project_live_transfer(&binding(42, JobKind::Transfer), &sample),
            Err(ProjectionRefusal::InconsistentPublication)
        );
        sample.manual_review_required = false;
        sample.total_bytes = JS_MAX_SAFE + 1;
        assert_eq!(
            project_live_transfer(&binding(42, JobKind::Transfer), &sample),
            Err(ProjectionRefusal::InvalidMeasure)
        );
    }
    #[test]
    fn interrupted_failed_no_new_error_details_or_retry_authority() {
        for (src, status) in [
            (OperationStatus::Interrupted, JobStatus::Interrupted),
            (OperationStatus::Failed, JobStatus::Failed),
        ] {
            let view =
                project_live_transfer(&binding(42, JobKind::Transfer), &observed(src)).unwrap();
            assert_eq!(view.job.status, status);
            assert!(!view.job.complete);
            assert_eq!(view.job.result, None);
            assert_eq!(view.cancel_hint, CancelHint::NoLongerCancellable);
        }
    }
}
