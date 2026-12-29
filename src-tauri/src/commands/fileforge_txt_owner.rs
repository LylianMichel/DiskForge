//! Dedicated TXT owner lifecycle. No UI, IPC, or production read authority.
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const OFFER_LIFETIME: Duration = Duration::from_secs(30);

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
    next_offer: u64,
    offer: Option<u64>,
}

#[derive(Clone, Default)]
pub(crate) struct TxtOwnerState(Arc<Mutex<State>>);

pub(super) struct TxtOwnerLease {
    state: TxtOwnerState,
    generation: u64,
}

// A queued signal may reserve only this non-authoritative invitation.
// Neither source, catalogue, nor read lease is selected by a signal.
pub(super) struct TxtOwnerOffer {
    state: TxtOwnerState,
    generation: u64,
    expires: Instant,
}

impl TxtOwnerState {
    /// A native top-level navigation request precedes PageLoad::Started.
    /// Invalidate a loading or ready owner, even for the same trusted URL.
    /// The next navigation during loading overlaps the initial document.
    /// Do not require this event during the initial webview registration.
    pub(super) fn navigation_starting(&self, label: &str) {
        if label != "main" {
            return;
        }
        if let Ok(mut state) = self.0.lock() {
            if matches!(state.document, Document::Loading | Document::Ready) {
                state.active = None;
                state.offer = None;
                state.document = Document::Stopped;
            }
        }
    }

    pub(super) fn page_load(&self, label: &str, finished: bool, trusted: bool) {
        if label != "main" {
            return;
        }
        if let Ok(mut state) = self.0.lock() {
            state.active = None;
            state.offer = None;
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
                state.offer = None;
                state.document = Document::Stopped;
            }
        }
    }

    pub(super) fn reserve_offer(&self) -> Option<TxtOwnerOffer> {
        let mut state = self.0.lock().ok()?;
        if state.document != Document::Ready || state.active.is_some() || state.offer.is_some() {
            return None;
        }
        let Some(generation) = state.next_offer.checked_add(1) else {
            state.document = Document::Stopped;
            return None;
        };
        let expires = Instant::now().checked_add(OFFER_LIFETIME)?;
        state.next_offer = generation;
        state.offer = Some(generation);
        Some(TxtOwnerOffer {
            state: self.clone(),
            generation,
            expires,
        })
    }

    // Existing pure lease tests may obtain a lease directly. Production
    // must instead consume an accepted native invitation below.
    #[cfg(test)]
    pub(super) fn begin(&self, label: &str, trusted: bool) -> Option<TxtOwnerLease> {
        let mut state = self.0.lock().ok()?;
        if label != "main"
            || !trusted
            || state.document != Document::Ready
            || state.active.is_some()
            || state.offer.is_some()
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

impl TxtOwnerOffer {
    pub(super) fn current(&self, label: &str, trusted: bool) -> bool {
        self.state.0.lock().is_ok_and(|state| {
            label == "main"
                && trusted
                && state.document == Document::Ready
                && state.active.is_none()
                && state.offer == Some(self.generation)
                && Instant::now() < self.expires
        })
    }

    // Consume on all outcomes; transition atomically under one state lock.
    // Only the result of the independent native invitation may reach this
    // method from the coordinator. No IPC/renderer boolean is accepted.
    pub(super) fn accept(
        self,
        accepted: bool,
        label: &str,
        trusted: bool,
    ) -> Option<TxtOwnerLease> {
        let mut state = self.state.0.lock().ok()?;
        if state.offer != Some(self.generation) {
            return None;
        }
        state.offer = None;
        if !accepted
            || Instant::now() >= self.expires
            || label != "main"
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
            state: self.state.clone(),
            generation,
        })
    }
}

impl Drop for TxtOwnerOffer {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.0.lock() {
            if state.offer == Some(self.generation) {
                state.offer = None;
            }
        }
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

// The offer counter is separate from the authorization generation.
#[cfg(test)]
mod native_offer_tests {
    use super::*;
    use std::cell::Cell;

    fn ready() -> TxtOwnerState {
        let state = TxtOwnerState::default();
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        state
    }

    #[test]
    fn txt_navigation_start_revokes_same_url_offer_before_page_load() {
        let state = ready();
        let offer = state.reserve_offer().unwrap();
        assert!(offer.current("main", true));
        // NavigationStarting precedes ContentLoading. The current URL can
        // still be the same trusted URL; no PageLoad has been delivered.
        state.navigation_starting("main");
        assert!(!offer.current("main", true));
        assert!(offer.accept(true, "main", true).is_none());
        assert_eq!(state.0.lock().unwrap().next_attempt, 0);
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        assert!(state.reserve_offer().is_none());
    }

    #[test]
    fn txt_navigation_start_revokes_active_lease_before_page_load() {
        let state = ready();
        let lease = state
            .reserve_offer()
            .unwrap()
            .accept(true, "main", true)
            .unwrap();
        assert!(lease.current("main", true).is_some());
        state.navigation_starting("main");
        assert!(lease.current("main", true).is_none());
        drop(lease);
        assert!(state.reserve_offer().is_none());
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        assert!(state.reserve_offer().is_none());
    }

    #[test]
    fn txt_navigation_start_during_loading_refuses_late_completion() {
        let state = TxtOwnerState::default();
        state.navigation_starting("main");
        state.page_load("main", false, true);
        assert!(state.reserve_offer().is_none());

        // A second native navigation request invalidates the first loading
        // document before ContentLoading for the second request arrives.
        state.navigation_starting("main");
        state.page_load("main", true, true); // delayed first completion
        assert!(state.reserve_offer().is_none());
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        assert!(state.reserve_offer().is_none());
    }

    #[test]
    fn txt_navigation_start_stops_ready_owner_without_offer() {
        let state = ready();
        state.navigation_starting("main");
        assert!(state.reserve_offer().is_none());
        state.navigation_starting("main");
        state.page_load("main", false, true);
        state.page_load("main", true, true);
        assert!(state.reserve_offer().is_none());
    }

    #[test]
    fn txt_navigation_start_preserves_initial_load_and_secondary_owner() {
        let state = TxtOwnerState::default();
        state.navigation_starting("main");
        assert!(state.reserve_offer().is_none());
        state.page_load("main", false, true);
        state.navigation_starting("secondary");
        assert!(state.reserve_offer().is_none());
        state.page_load("main", true, true);
        let offer = state.reserve_offer().unwrap();
        state.navigation_starting("secondary");
        assert!(offer.current("main", true));
        let lease = offer.accept(true, "main", true).unwrap();
        state.navigation_starting("secondary");
        assert!(lease.current("main", true).is_some());
        drop(lease);
        assert!(state.reserve_offer().is_some());
    }

    #[test]
    fn txt_navigation_start_not_required_for_initial_load() {
        // The plugin hook may be absent before Tauri registers the webview.
        let state = ready();
        let lease = state
            .reserve_offer()
            .unwrap()
            .accept(true, "main", true)
            .unwrap();
        assert!(lease.current("main", true).is_some());
    }

    #[test]
    fn txt_offer_reservation_never_starts_lease_and_non_accept_consumes() {
        let state = ready();
        let offer = state.reserve_offer().unwrap();
        assert_eq!(state.0.lock().unwrap().active, None);
        assert!(state.reserve_offer().is_none());
        assert!(offer.current("main", true));
        assert!(!offer.current("secondary", true));
        assert!(!offer.current("main", false));
        assert!(offer.accept(false, "main", true).is_none());
        assert_eq!(state.0.lock().unwrap().next_attempt, 0);
        let offer = state.reserve_offer().unwrap();
        assert!(offer.accept(true, "secondary", true).is_none());
        assert_eq!(state.0.lock().unwrap().active, None);
        let offer = state.reserve_offer().unwrap();
        assert!(offer.accept(true, "main", false).is_none());
        assert_eq!(state.0.lock().unwrap().active, None);
        let accepted = state
            .reserve_offer()
            .unwrap()
            .accept(true, "main", true)
            .unwrap();
        assert_eq!(accepted.current("main", true), Some(1));
        assert!(state.reserve_offer().is_none());
        drop(accepted);
        assert!(state.reserve_offer().is_some());
    }

    #[test]
    fn txt_offer_reload_close_and_abandonment_refuse_before_lease() {
        for close in [false, true] {
            let state = ready();
            let offer = state.reserve_offer().unwrap();
            if close {
                state.close("main");
            } else {
                state.page_load("main", false, true);
                state.page_load("main", true, true);
            }
            assert!(!offer.current("main", true));
            assert!(offer.accept(true, "main", true).is_none());
            assert_eq!(state.0.lock().unwrap().next_attempt, 0);
            assert!(state.reserve_offer().is_none());
        }
        let state = ready();
        let first = state.reserve_offer().unwrap();
        state.close("secondary");
        assert!(first.current("main", true));
        drop(first);
        let later = state.reserve_offer().unwrap();
        assert!(later.current("main", true));
        assert_eq!(state.0.lock().unwrap().active, None);
        drop(later);
        // No acceptance was delivered for either offer.
        let count = Cell::new(0);
        if state
            .reserve_offer()
            .unwrap()
            .accept(false, "main", true)
            .is_some()
        {
            count.set(count.get() + 1);
        }
        assert_eq!(count.get(), 0);
        let mut expired = state.reserve_offer().unwrap();
        expired.expires = Instant::now();
        assert!(!expired.current("main", true));
        assert!(expired.accept(true, "main", true).is_none());
        assert_eq!(state.0.lock().unwrap().next_attempt, 0);
    }
}
