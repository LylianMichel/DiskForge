//! #110 pure proposed display model. No queue executor, native command,
//! filesystem, registry, token, or authority. Observations here are fixtures.
use diskforge_native::contracts::{JobKind, JobRef, Progress, SafeNumber};
use serde::Deserialize;

const MAX_ROWS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Selecting,
    Running,
    Verifying,
    Verified,
    Published,
    Cancelled,
    Failed,
    Interrupted,
    Uncertain,
    VerifiedUnpublished,
}
impl Phase {
    fn active(self) -> bool {
        matches!(
            self,
            Self::Selecting | Self::Running | Self::Verifying | Self::Verified
        )
    }
    fn allows(self, next: Self) -> bool {
        use Phase::*;
        matches!(
            (self, next),
            (Queued, Selecting | Cancelled)
                | (Selecting, Selecting | Running | Cancelled | Failed)
                | (
                    Running,
                    Running | Verifying | Cancelled | Failed | Interrupted | Uncertain
                )
                | (
                    Verifying,
                    Verifying | Verified | Cancelled | Failed | Interrupted | Uncertain
                )
                | (
                    Verified,
                    Verified | Published | VerifiedUnpublished | Failed | Interrupted | Uncertain
                )
        )
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub job_ref: JobRef,
    pub seq: SafeNumber,
    pub phase: Phase,
    pub progress: Option<Progress>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub job_ref: JobRef,
    pub seq: u64,
    pub phase: Phase,
    pub progress: Option<Progress>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnsupportedKind,
    UnknownJob,
    Duplicate,
    Full,
    Busy,
    StaleEvent,
    InvalidTransition,
    InvalidProgress,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelOpinion {
    OnlyRequestToOwner, // no transition or token effect
    NoLongerCancellable,
    UnknownJob,
}
#[derive(Default)]
pub struct DisplayModel {
    rows: Vec<Row>,
}

fn counter(
    old_done: Option<SafeNumber>,
    old_total: Option<SafeNumber>,
    done: Option<SafeNumber>,
    total: Option<SafeNumber>,
) -> bool {
    let v = |n: Option<SafeNumber>| n.map(u64::from);
    let (a, b, c, d) = (v(old_done), v(old_total), v(done), v(total));
    if matches!((c,d), (Some(x),Some(y)) if x>y) {
        return false;
    }
    if let Some(x) = a {
        if c.is_none_or(|y| y < x) {
            return false;
        }
    }
    // Total established by authoritative plan, cannot regress or change in a running job.
    if let Some(x) = b {
        if d != Some(x) {
            return false;
        }
    }
    true
}
fn progress_valid(old: Option<&Progress>, next: Option<&Progress>) -> bool {
    match (old, next) {
        (Some(_), None) => false,
        (_, None) => true,
        (o, Some(n)) => {
            counter(
                o.and_then(|x| x.processed_bytes),
                o.and_then(|x| x.total_bytes),
                n.processed_bytes,
                n.total_bytes,
            ) && counter(
                o.and_then(|x| x.processed_entries),
                o.and_then(|x| x.total_entries),
                n.processed_entries,
                n.total_entries,
            )
        }
    }
}
impl DisplayModel {
    /// Fixture correlation only, receives existing real contract JobRef,
    /// never allocates IDs or reserves a real operation slot.
    pub fn register_fixture(&mut self, job_ref: JobRef) -> Result<(), Refusal> {
        if job_ref.kind != JobKind::Transfer {
            return Err(Refusal::UnsupportedKind);
        }
        if self.rows.iter().any(|r| r.job_ref == job_ref) {
            return Err(Refusal::Duplicate);
        }
        if self.rows.len() >= MAX_ROWS {
            return Err(Refusal::Full);
        }
        self.rows.push(Row {
            job_ref,
            seq: 0,
            phase: Phase::Queued,
            progress: None,
        });
        Ok(())
    }
    pub fn row(&self, job_ref: &JobRef) -> Option<&Row> {
        self.rows.iter().find(|r| &r.job_ref == job_ref)
    }
    /// Fixture-only authoritative observations. An advisory renderer event
    /// does not prove publication; future trusted adapter must verify it.
    pub fn observe_fixture(&mut self, event: Observation) -> Result<(), Refusal> {
        let i = self
            .rows
            .iter()
            .position(|r| r.job_ref == event.job_ref)
            .ok_or(Refusal::UnknownJob)?;
        let current = &self.rows[i];
        let seq = u64::from(event.seq);
        if seq <= current.seq {
            return Err(Refusal::StaleEvent);
        }
        if !current.phase.allows(event.phase) {
            return Err(Refusal::InvalidTransition);
        }
        if event.phase.active()
            && self
                .rows
                .iter()
                .enumerate()
                .any(|(j, r)| j != i && r.phase.active())
        {
            return Err(Refusal::Busy);
        }
        if !progress_valid(current.progress.as_ref(), event.progress.as_ref()) {
            return Err(Refusal::InvalidProgress);
        }
        if matches!(
            event.phase,
            Phase::Verifying | Phase::Verified | Phase::Published | Phase::VerifiedUnpublished
        ) && !event
            .progress
            .as_ref()
            .is_some_and(|p| p.processed_bytes.is_some() && p.processed_bytes == p.total_bytes)
        {
            return Err(Refusal::InvalidProgress);
        }
        self.rows[i] = Row {
            job_ref: event.job_ref,
            seq,
            phase: event.phase,
            progress: event.progress,
        };
        Ok(())
    }
    /// A pure opinion for a button/status, no execution or cancellation token.
    pub fn cancellation_opinion(&self, job_ref: &JobRef) -> CancelOpinion {
        match self.row(job_ref).map(|r| r.phase) {
            None => CancelOpinion::UnknownJob,
            Some(Phase::Queued | Phase::Selecting | Phase::Running | Phase::Verifying) => {
                CancelOpinion::OnlyRequestToOwner
            }
            // Verified is conservative: publisher could already have committed.
            _ => CancelOpinion::NoLongerCancellable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn job(id: &str) -> JobRef {
        serde_json::from_value(json!({"kind":"transfer","id":id})).unwrap()
    }
    fn event(j: &JobRef, seq: u64, phase: Phase, progress: Option<Progress>) -> Observation {
        Observation {
            job_ref: j.clone(),
            seq: SafeNumber::try_from(seq).unwrap(),
            phase,
            progress,
        }
    }
    fn progress(done: u64, total: u64) -> Option<Progress> {
        Some(Progress {
            processed_bytes: Some(SafeNumber::try_from(done).unwrap()),
            total_bytes: Some(SafeNumber::try_from(total).unwrap()),
            processed_entries: None,
            total_entries: None,
        })
    }
    #[test]
    fn exact_contract_fixture_same_job_across_phases() {
        let entries: Vec<Observation> =
            serde_json::from_str(include_str!("fixtures/p11_022_job_sequence.json")).unwrap();
        let id = entries[0].job_ref.clone();
        let mut m = DisplayModel::default();
        m.register_fixture(id.clone()).unwrap();
        for entry in entries {
            assert_eq!(entry.job_ref, id);
            let phase = entry.phase;
            m.observe_fixture(entry).unwrap();
            assert_eq!(m.row(&id).unwrap().phase, phase);
            if phase == Phase::Verifying {
                assert_eq!(
                    m.cancellation_opinion(&id),
                    CancelOpinion::OnlyRequestToOwner
                );
            }
        }
        assert_eq!(m.row(&id).unwrap().phase, Phase::Published);
        assert_eq!(
            m.cancellation_opinion(&id),
            CancelOpinion::NoLongerCancellable
        );
    }
    #[test]
    fn stale_wrong_and_duplicate_ids_rejected_without_state_change() {
        let a = job("job_a");
        let b = job("job_b");
        let mut m = DisplayModel::default();
        m.register_fixture(a.clone()).unwrap();
        assert_eq!(m.register_fixture(a.clone()), Err(Refusal::Duplicate));
        let before = m.row(&a).unwrap().clone();
        assert_eq!(
            m.observe_fixture(event(&b, 1, Phase::Selecting, None)),
            Err(Refusal::UnknownJob)
        );
        assert_eq!(
            m.observe_fixture(event(&a, 0, Phase::Selecting, None)),
            Err(Refusal::StaleEvent)
        );
        assert_eq!(*m.row(&a).unwrap(), before);
        let wrong: JobRef = serde_json::from_value(json!({"kind":"scan","id":"job_a"})).unwrap();
        assert_eq!(m.register_fixture(wrong), Err(Refusal::UnsupportedKind));
    }
    #[test]
    fn one_active_fixture_job_and_bound_queue() {
        let mut m = DisplayModel::default();
        let a = job("a");
        let b = job("b");
        m.register_fixture(a.clone()).unwrap();
        m.register_fixture(b.clone()).unwrap();
        m.observe_fixture(event(&a, 1, Phase::Selecting, None))
            .unwrap();
        assert_eq!(
            m.observe_fixture(event(&b, 1, Phase::Selecting, None)),
            Err(Refusal::Busy)
        );
        assert_eq!(m.row(&b).unwrap().phase, Phase::Queued);
        for i in 2..MAX_ROWS {
            m.register_fixture(job(&format!("j{i}"))).unwrap();
        }
        assert_eq!(m.register_fixture(job("extra")), Err(Refusal::Full));
        m.observe_fixture(event(&a, 2, Phase::Cancelled, None))
            .unwrap();
        m.observe_fixture(event(&b, 1, Phase::Selecting, None))
            .unwrap();
    }
    #[test]
    fn malformed_progress_and_premature_success_refused() {
        let a = job("a");
        let mut m = DisplayModel::default();
        m.register_fixture(a.clone()).unwrap();
        assert_eq!(
            m.observe_fixture(event(&a, 1, Phase::Published, None)),
            Err(Refusal::InvalidTransition)
        );
        m.observe_fixture(event(&a, 1, Phase::Selecting, None))
            .unwrap();
        m.observe_fixture(event(&a, 2, Phase::Running, progress(2, 10)))
            .unwrap();
        for p in [progress(1, 10), progress(11, 10), progress(2, 11), None] {
            assert_eq!(
                m.observe_fixture(event(&a, 3, Phase::Running, p)),
                Err(Refusal::InvalidProgress)
            );
        }
        assert_eq!(
            m.observe_fixture(event(&a, 3, Phase::Verifying, progress(2, 10))),
            Err(Refusal::InvalidProgress)
        );
        m.observe_fixture(event(&a, 3, Phase::Running, progress(10, 10)))
            .unwrap();
        assert_eq!(m.row(&a).unwrap().phase, Phase::Running); // 100% is not success
        assert_eq!(
            m.observe_fixture(event(&a, 4, Phase::Published, progress(10, 10))),
            Err(Refusal::InvalidTransition)
        );
    }
    #[test]
    fn cancel_opinion_does_not_change_state_and_uncertain_is_terminal() {
        let a = job("a");
        let mut m = DisplayModel::default();
        m.register_fixture(a.clone()).unwrap();
        let before = m.row(&a).unwrap().clone();
        assert_eq!(
            m.cancellation_opinion(&a),
            CancelOpinion::OnlyRequestToOwner
        );
        assert_eq!(*m.row(&a).unwrap(), before);
        m.observe_fixture(event(&a, 1, Phase::Selecting, None))
            .unwrap();
        m.observe_fixture(event(&a, 2, Phase::Running, None))
            .unwrap();
        m.observe_fixture(event(&a, 3, Phase::Uncertain, None))
            .unwrap();
        assert_eq!(
            m.cancellation_opinion(&a),
            CancelOpinion::NoLongerCancellable
        );
        assert_eq!(
            m.observe_fixture(event(&a, 4, Phase::Running, None)),
            Err(Refusal::InvalidTransition)
        );
    }
    #[test]
    fn wire_rejects_unsafe_numbers_and_unknown_fields() {
        assert!(serde_json::from_value::<Observation>(json!({"job_ref":{"kind":"transfer","id":"a"},"seq":9007199254740992u64,"phase":"running","progress":null})).is_err());
        assert!(serde_json::from_value::<Observation>(json!({"job_ref":{"kind":"transfer","id":"a"},"seq":1,"phase":"running","progress":null,"source":"not-authority"})).is_err());
    }
}
