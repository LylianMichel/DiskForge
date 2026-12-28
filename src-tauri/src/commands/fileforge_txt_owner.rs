//! Dedicated TXT owner lifecycle. No UI, IPC, or production read authority.
use std::sync::{Arc, Mutex};

#[derive(Default, PartialEq, Eq)]
enum Document {
    #[default]
    Fresh,
    Loading,
    Ready,
    Stopped,
}

#[derive(Default)]
struct State {
    document: Document,
    next_attempt: u64,
    active: Option<u64>,
}

#[derive(Clone, Default)]
pub(crate) struct TxtOwnerState(Arc<Mutex<State>>);

pub(super) struct TxtOwnerLease {
    state: TxtOwnerState,
    generation: u64,
}

impl TxtOwnerState {
    pub(super) fn page_load(&self, label: &str, finished: bool, trusted: bool) {
        if label != "main" {
            return;
        }
        if let Ok(mut state) = self.0.lock() {
            state.active = None;
            state.document = match (&state.document, finished, trusted) {
                (Document::Fresh, false, true) => Document::Loading,
                (Document::Loading, true, true) => Document::Ready,
                // PageLoad has no stable document ID. On reload, overlap,
                // unmatched completion or bad origin, require a new host.
                _ => Document::Stopped,
            };
        }
    }

    pub(super) fn close(&self, label: &str) {
        if label == "main" {
            if let Ok(mut state) = self.0.lock() {
                state.active = None;
                state.document = Document::Stopped;
            }
        }
    }

    pub(super) fn begin(&self, label: &str, trusted: bool) -> Option<TxtOwnerLease> {
        let mut state = self.0.lock().ok()?;
        if label != "main"
            || !trusted
            || state.document != Document::Ready
            || state.active.is_some()
        {
            return None;
        }
        let Some(generation) = state.next_attempt.checked_add(1) else {
            state.document = Document::Stopped;
            return None;
        };
        state.next_attempt = generation;
        state.active = Some(generation);
        Some(TxtOwnerLease {
            state: self.clone(),
            generation,
        })
    }
}

impl TxtOwnerLease {
    pub(super) fn current(&self, label: &str, trusted: bool) -> Option<u64> {
        let state = self.state.0.lock().ok()?;
        (label == "main"
            && trusted
            && state.document == Document::Ready
            && state.active == Some(self.generation))
        .then_some(self.generation)
    }
}

impl Drop for TxtOwnerLease {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.0.lock() {
            if state.active == Some(self.generation) {
                state.active = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> TxtOwnerState {
        let state = TxtOwnerState::default();
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        state
    }

    #[test]
    fn secondary_bad_origin_and_reentry_do_not_get_a_lease() {
        let state = ready();
        assert!(state.begin("secondary", true).is_none());
        assert!(state.begin("main", false).is_none());
        let lease = state.begin("main", true).unwrap();
        assert_eq!(lease.current("main", true), Some(1));
        assert!(lease.current("main", false).is_none());
        assert!(state.begin("main", true).is_none());
        state.close("secondary");
        assert_eq!(lease.current("main", true), Some(1));
        drop(lease);
        assert_eq!(
            state.begin("main", true).unwrap().current("main", true),
            Some(2)
        );
    }

    #[test]
    fn reload_stops_owner_and_delayed_finished_cannot_reopen() {
        let state = ready();
        let lease = state.begin("main", true).unwrap();
        state.page_load("main", false, true);
        assert!(lease.current("main", true).is_none());
        state.page_load("main", true, true);
        assert!(state.begin("main", true).is_none());
    }

    #[test]
    fn closed_or_unpaired_document_stays_refused() {
        let state = ready();
        let lease = state.begin("main", true).unwrap();
        state.close("main");
        assert!(lease.current("main", true).is_none());
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        assert!(state.begin("main", true).is_none());

        let state = TxtOwnerState::default();
        state.page_load("main", true, true);
        assert!(state.begin("main", true).is_none());
    }
}
