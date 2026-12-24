//! Pure synthetic state projection. No filesystem, DB, paths or replay effects.
const MAX_SAFE_INT: u64 = 9_007_199_254_740_991;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Copy,
    RestoreCopy,
    Rename,
    Move,
    Trash,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Queued,
    Selecting,
    Confirmed,
    Running,
    VerifiedUnpublished,
    Published,
    Interrupted,
    Uncertain,
    Failed,
    Cancelled,
    Refused,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MockProof {
    None,
    VerifiedSizeHash,
    PublishedNoReplace,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    None,
    Collision,
    Unavailable,
    AccessDenied,
    JournalFailure,
    Cancelled,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Event {
    pub job: u64,
    pub kind: Kind,
    pub seq: u64,
    pub phase: Phase,
    pub proof: MockProof,
    pub reason: Reason,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidId,
    WrongJob,
    Sequence,
    Inconsistent,
    Transition,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
    New,
    Duplicate,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryDecision {
    NotStartedReview,
    ReviewRequired,
    NewNativeSelectionAndConfirmationRequired,
    RecordedPublishedNeedsReview,
    NoAutomaticReplay,
}
#[derive(Default)]
pub struct Projection {
    last: Option<Event>,
}
impl Projection {
    pub fn last(&self) -> Option<Event> {
        self.last
    }
    pub fn apply(&mut self, e: Event) -> Result<Applied, Error> {
        if e.job == 0 || e.job > MAX_SAFE_INT || e.seq == 0 || e.seq > MAX_SAFE_INT {
            return Err(Error::InvalidId);
        }
        if let Some(old) = self.last {
            if old.job != e.job || old.kind != e.kind {
                return Err(Error::WrongJob);
            }
            if e.seq == old.seq {
                return if e == old {
                    Ok(Applied::Duplicate)
                } else {
                    Err(Error::Sequence)
                };
            }
            if old.seq.checked_add(1) != Some(e.seq) {
                return Err(Error::Sequence);
            }
            if !allowed(old.phase, e.phase) {
                return Err(Error::Transition);
            }
        } else if e.seq != 1 || e.phase != Phase::Queued {
            return Err(Error::Sequence);
        }
        if !consistent(e) {
            return Err(Error::Inconsistent);
        }
        self.last = Some(e);
        Ok(Applied::New)
    }
    pub fn after_restart(&self) -> RecoveryDecision {
        let Some(e) = self.last else {
            return RecoveryDecision::NotStartedReview;
        };
        if matches!(e.kind, Kind::Rename | Kind::Move | Kind::Trash) {
            return RecoveryDecision::NoAutomaticReplay;
        }
        match e.phase {
            Phase::Published => RecoveryDecision::RecordedPublishedNeedsReview,
            Phase::VerifiedUnpublished
            | Phase::Interrupted
            | Phase::Failed
            | Phase::Cancelled
            | Phase::Refused => RecoveryDecision::NewNativeSelectionAndConfirmationRequired,
            _ => RecoveryDecision::ReviewRequired,
        }
    }
}
fn allowed(before: Phase, after: Phase) -> bool {
    use Phase::*;
    match before {
        Queued => matches!(after, Selecting | Cancelled | Refused),
        Selecting => matches!(after, Confirmed | Cancelled | Refused | Failed),
        Confirmed => matches!(
            after,
            Running | Cancelled | Refused | Interrupted | Uncertain
        ),
        Running => matches!(
            after,
            Running | VerifiedUnpublished | Interrupted | Uncertain | Failed | Cancelled
        ),
        VerifiedUnpublished => matches!(after, Published | Interrupted | Uncertain | Failed),
        Published | Interrupted | Uncertain | Failed | Cancelled | Refused => false,
    }
}
fn consistent(e: Event) -> bool {
    use Phase::*;
    match e.phase {
        VerifiedUnpublished => {
            matches!(e.kind, Kind::Copy | Kind::RestoreCopy)
                && e.proof == MockProof::VerifiedSizeHash
                && e.reason == Reason::None
        }
        Published => {
            matches!(e.kind, Kind::Copy | Kind::RestoreCopy)
                && e.proof == MockProof::PublishedNoReplace
                && e.reason == Reason::None
        }
        Interrupted | Uncertain | Failed | Cancelled | Refused => {
            e.proof == MockProof::None && e.reason != Reason::None
        }
        _ => e.proof == MockProof::None && e.reason == Reason::None,
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Summary {
    pub synthetic: bool,
    pub job: u64,
    pub kind: Kind,
    pub seq: u64,
    pub phase: Phase,
    pub reason: Reason,
}
pub fn summary(p: &Projection) -> Option<Summary> {
    p.last().map(|e| Summary {
        synthetic: true,
        job: e.job,
        kind: e.kind,
        seq: e.seq,
        phase: e.phase,
        reason: e.reason,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn e(seq: u64, phase: Phase) -> Event {
        Event {
            job: 12,
            kind: Kind::Copy,
            seq,
            phase,
            proof: match phase {
                Phase::VerifiedUnpublished => MockProof::VerifiedSizeHash,
                Phase::Published => MockProof::PublishedNoReplace,
                _ => MockProof::None,
            },
            reason: match phase {
                Phase::Interrupted | Phase::Uncertain | Phase::Failed | Phase::Refused => {
                    Reason::Unknown
                }
                Phase::Cancelled => Reason::Cancelled,
                _ => Reason::None,
            },
        }
    }
    fn running() -> Projection {
        let mut p = Projection::default();
        for (i, phase) in [
            Phase::Queued,
            Phase::Selecting,
            Phase::Confirmed,
            Phase::Running,
        ]
        .into_iter()
        .enumerate()
        {
            p.apply(e(i as u64 + 1, phase)).unwrap();
        }
        p
    }
    #[test]
    fn proof() {
        let mut p = running();
        assert_eq!(p.apply(e(5, Phase::Published)), Err(Error::Transition));
        assert_eq!(
            p.apply(Event {
                proof: MockProof::None,
                ..e(5, Phase::VerifiedUnpublished)
            }),
            Err(Error::Inconsistent)
        );
        p.apply(e(5, Phase::VerifiedUnpublished)).unwrap();
        assert_eq!(
            p.after_restart(),
            RecoveryDecision::NewNativeSelectionAndConfirmationRequired
        );
        p.apply(e(6, Phase::Published)).unwrap();
        assert_eq!(
            p.after_restart(),
            RecoveryDecision::RecordedPublishedNeedsReview
        )
    }
    #[test]
    fn sequence() {
        let mut p = running();
        let before = p.last();
        assert_eq!(p.apply(e(4, Phase::Running)), Ok(Applied::Duplicate));
        assert_eq!(p.apply(e(4, Phase::Confirmed)), Err(Error::Sequence));
        assert_eq!(
            p.apply(e(6, Phase::VerifiedUnpublished)),
            Err(Error::Sequence)
        );
        assert_eq!(
            p.apply(Event {
                job: 13,
                ..e(5, Phase::Running)
            }),
            Err(Error::WrongJob)
        );
        assert_eq!(p.last(), before)
    }
    #[test]
    fn no_replay() {
        for phase in [
            Phase::Interrupted,
            Phase::Uncertain,
            Phase::Failed,
            Phase::Cancelled,
        ] {
            let mut p = running();
            p.apply(e(5, phase)).unwrap();
            assert_eq!(p.apply(e(6, Phase::Running)), Err(Error::Transition));
            assert_ne!(
                p.after_restart(),
                RecoveryDecision::RecordedPublishedNeedsReview
            )
        }
    }
    #[test]
    fn mutative() {
        for kind in [Kind::Rename, Kind::Move, Kind::Trash] {
            let mut p = Projection::default();
            for (i, phase) in [
                Phase::Queued,
                Phase::Selecting,
                Phase::Confirmed,
                Phase::Running,
            ]
            .into_iter()
            .enumerate()
            {
                p.apply(Event {
                    kind,
                    ..e(i as u64 + 1, phase)
                })
                .unwrap();
            }
            assert_eq!(
                p.apply(Event {
                    kind,
                    ..e(5, Phase::VerifiedUnpublished)
                }),
                Err(Error::Inconsistent)
            );
            assert_eq!(p.after_restart(), RecoveryDecision::NoAutomaticReplay)
        }
    }
    #[test]
    fn journal() {
        let mut p = running();
        p.apply(Event {
            reason: Reason::JournalFailure,
            ..e(5, Phase::Uncertain)
        })
        .unwrap();
        let s = summary(&p).unwrap();
        assert!(s.synthetic);
        assert_eq!(s.reason, Reason::JournalFailure);
        assert_eq!(p.after_restart(), RecoveryDecision::ReviewRequired);
        assert!(!format!("{s:?}").contains("path"))
    }
}
