//! #114 Pure search-request projection. IDs are fictional correlations only.
//! No path, scanner, I/O, executable operation or authority.
pub const FIXTURE_ROW_LIMIT: u64 = 250_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeStamp {
    pub root_id: String,
    pub generation: u64,
    pub exclusion_revision: u64,
}
impl ScopeStamp {
    pub fn valid(&self) -> bool {
        !self.root_id.is_empty()
            && self.root_id.len() <= 64
            && self
                .root_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            && (1..=9_007_199_254_740_991).contains(&self.generation)
            && (1..=9_007_199_254_740_991).contains(&self.exclusion_revision)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub scope: ScopeStamp,
    pub query_seq: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    MetadataSnapshot,
    LiveExplicitFixture,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    Live,
    Cached,
    Partial,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    CancelRequested,
    Completed,
    Partial,
    Cancelled,
    Unavailable,
    NeedsReview,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchView {
    pub stamp: Stamp,
    pub mode: Mode,
    pub provenance: Provenance,
    pub state: State,
    pub observed: u64,
}
impl SearchView {
    pub fn exhaustive_in_scope(&self) -> bool {
        self.state == State::Completed && self.provenance == Provenance::Live
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Count(u64),
    Completed(u64),
    Partial(u64),
    Cancelled(u64),
    Unavailable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidScope,
    ExplicitFixtureIntentRequired,
    InvalidProvenance,
    Exhausted,
    Stale,
    InvalidTransition,
    InvalidCount,
}
#[derive(Default)]
pub struct RequestModel {
    next: u64,
    current: Option<SearchView>,
}
impl RequestModel {
    /// An artificial intent marker, NEVER actual native consent.
    /// Calling this does not launch a scanner or authorize anything.
    pub fn begin_fixture(
        &mut self,
        scope: ScopeStamp,
        mode: Mode,
        provenance: Provenance,
        explicit_fixture_intent: bool,
    ) -> Result<Stamp, Error> {
        if !scope.valid() {
            return Err(Error::InvalidScope);
        }
        if mode == Mode::LiveExplicitFixture {
            if !explicit_fixture_intent {
                return Err(Error::ExplicitFixtureIntentRequired);
            }
            if provenance != Provenance::Live {
                return Err(Error::InvalidProvenance);
            }
        }
        let next = self
            .next
            .checked_add(1)
            .filter(|v| *v <= 9_007_199_254_740_991)
            .ok_or(Error::Exhausted)?;
        let stamp = Stamp {
            scope,
            query_seq: next,
        };
        self.next = next;
        self.current = Some(SearchView {
            stamp: stamp.clone(),
            mode,
            provenance,
            state: State::Running,
            observed: 0,
        });
        Ok(stamp)
    }
    pub fn view(&self) -> Option<&SearchView> {
        self.current.as_ref()
    }
    fn current_for(&mut self, stamp: &Stamp) -> Result<&mut SearchView, Error> {
        self.current
            .as_mut()
            .filter(|v| &v.stamp == stamp)
            .ok_or(Error::Stale)
    }
    /// Model a user request, not the actual worker cancellation.
    pub fn request_cancel_fixture(&mut self, stamp: &Stamp) -> Result<(), Error> {
        let v = self.current_for(stamp)?;
        match v.state {
            State::Running => {
                v.state = State::CancelRequested;
                Ok(())
            }
            State::CancelRequested => Ok(()),
            _ => Err(Error::InvalidTransition),
        }
    }
    pub fn observe_fixture(&mut self, stamp: &Stamp, obs: Observation) -> Result<(), Error> {
        let v = self.current_for(stamp)?;
        if !matches!(v.state, State::Running | State::CancelRequested) {
            return Err(Error::InvalidTransition);
        }
        let count = match obs {
            Observation::Count(n)
            | Observation::Completed(n)
            | Observation::Partial(n)
            | Observation::Cancelled(n) => n,
            Observation::Unavailable => v.observed,
        };
        if count < v.observed || count > FIXTURE_ROW_LIMIT {
            return Err(Error::InvalidCount);
        }
        // After a cancellation request, counts/late completion do not become
        // live results. The actual owner must report outcome; no fake cancel.
        if v.state == State::CancelRequested {
            match obs {
                Observation::Cancelled(n) => {
                    v.observed = n;
                    v.state = State::Cancelled;
                    v.provenance = Provenance::Partial;
                    return Ok(());
                }
                Observation::Unavailable | Observation::Completed(_) | Observation::Partial(_) => {
                    v.state = State::NeedsReview;
                    v.provenance = Provenance::Partial;
                    return Ok(());
                }
                Observation::Count(_) => return Err(Error::InvalidTransition),
            }
        }
        match obs {
            Observation::Count(n) => v.observed = n,
            Observation::Completed(n) => {
                v.observed = n;
                v.state = State::Completed;
            }
            Observation::Partial(n) => {
                v.observed = n;
                v.state = State::Partial;
                v.provenance = Provenance::Partial;
            }
            Observation::Cancelled(n) => {
                v.observed = n;
                v.state = State::Cancelled;
                v.provenance = Provenance::Partial;
            }
            Observation::Unavailable => {
                v.state = State::Unavailable;
                v.provenance = Provenance::Partial;
            }
        }
        Ok(())
    }
    /// Exclusions/scope reset invalidates all prior callbacks, no worker action.
    pub fn invalidate_fixture(&mut self) {
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> ScopeStamp {
        ScopeStamp {
            root_id: "R1".into(),
            generation: 1,
            exclusion_revision: 1,
        }
    }
    #[test]
    fn no_live_intent_or_cached_live_scope_rejected() {
        let mut m = RequestModel::default();
        assert_eq!(
            m.begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Live, false),
            Err(Error::ExplicitFixtureIntentRequired)
        );
        assert_eq!(
            m.begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Cached, true),
            Err(Error::InvalidProvenance)
        );
        assert!(m.view().is_none());
    }
    #[test]
    fn stale_query_and_exclusion_revision_invalidated() {
        let mut m = RequestModel::default();
        let a = m
            .begin_fixture(scope(), Mode::MetadataSnapshot, Provenance::Live, false)
            .unwrap();
        let mut bscope = scope();
        bscope.exclusion_revision = 2;
        let b = m
            .begin_fixture(bscope, Mode::MetadataSnapshot, Provenance::Live, false)
            .unwrap();
        assert_ne!(a, b);
        assert_eq!(
            m.observe_fixture(&a, Observation::Completed(2)),
            Err(Error::Stale)
        );
        assert_eq!(m.view().unwrap().observed, 0);
        m.invalidate_fixture();
        assert_eq!(
            m.observe_fixture(&b, Observation::Count(1)),
            Err(Error::Stale)
        );
    }
    #[test]
    fn cancellation_acknowledgement_and_late_complete_are_distinct() {
        let mut m = RequestModel::default();
        let a = m
            .begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Live, true)
            .unwrap();
        m.observe_fixture(&a, Observation::Count(3)).unwrap();
        m.request_cancel_fixture(&a).unwrap();
        assert_eq!(m.view().unwrap().state, State::CancelRequested);
        assert_eq!(
            m.observe_fixture(&a, Observation::Count(4)),
            Err(Error::InvalidTransition)
        );
        m.observe_fixture(&a, Observation::Cancelled(3)).unwrap();
        assert_eq!(m.view().unwrap().state, State::Cancelled);
        assert!(!m.view().unwrap().exhaustive_in_scope());
        let b = m
            .begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Live, true)
            .unwrap();
        m.request_cancel_fixture(&b).unwrap();
        m.observe_fixture(&b, Observation::Completed(3)).unwrap();
        assert_eq!(m.view().unwrap().state, State::NeedsReview);
        assert!(!m.view().unwrap().exhaustive_in_scope());
    }
    #[test]
    fn partial_cached_unknown_and_zero_are_distinct() {
        let mut m = RequestModel::default();
        let a = m
            .begin_fixture(scope(), Mode::MetadataSnapshot, Provenance::Cached, false)
            .unwrap();
        m.observe_fixture(&a, Observation::Completed(0)).unwrap();
        assert!(!m.view().unwrap().exhaustive_in_scope());
        let b = m
            .begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Live, true)
            .unwrap();
        m.observe_fixture(&b, Observation::Partial(3)).unwrap();
        assert!(!m.view().unwrap().exhaustive_in_scope());
        let c = m
            .begin_fixture(scope(), Mode::LiveExplicitFixture, Provenance::Live, true)
            .unwrap();
        m.observe_fixture(&c, Observation::Completed(0)).unwrap();
        assert!(m.view().unwrap().exhaustive_in_scope());
    }
    #[test]
    fn invalid_count_no_mutation() {
        let mut m = RequestModel::default();
        let a = m
            .begin_fixture(scope(), Mode::MetadataSnapshot, Provenance::Live, false)
            .unwrap();
        m.observe_fixture(&a, Observation::Count(3)).unwrap();
        let before = m.view().unwrap().clone();
        assert_eq!(
            m.observe_fixture(&a, Observation::Count(2)),
            Err(Error::InvalidCount)
        );
        assert_eq!(
            m.observe_fixture(&a, Observation::Count(FIXTURE_ROW_LIMIT + 1)),
            Err(Error::InvalidCount)
        );
        assert_eq!(*m.view().unwrap(), before);
    }
}
