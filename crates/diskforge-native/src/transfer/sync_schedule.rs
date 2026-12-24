//! Finite in-process scheduler. No persistence, startup, network or copy.
//! The caller owns the separately confirmed directory comparison permit.
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub struct ScheduleOptions {
    delay: Duration,
    rate: u64,
}
impl ScheduleOptions {
    pub fn new(delay_seconds: u32, rate_mib: u32) -> Result<Self, String> {
        if ![15, 30, 60].contains(&delay_seconds) || ![1, 4, 16].contains(&rate_mib) {
            return Err("Options de planification refusées.".into());
        }
        Ok(Self {
            delay: Duration::from_secs(delay_seconds as u64),
            rate: rate_mib as u64 * 1024 * 1024,
        })
    }
    #[cfg(test)]
    pub(super) fn test_option(delay: Duration) -> Self {
        Self {
            delay,
            rate: 1024 * 1024,
        }
    }
    pub fn delay_seconds(self) -> u64 {
        self.delay.as_secs()
    }
    pub fn rate_mib(self) -> u64 {
        self.rate / (1024 * 1024)
    }
    pub(super) fn rate_bytes(self) -> u64 {
        self.rate
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Waiting,
    Paused,
    Reading,
}
struct Active {
    phase: Phase,
    remaining: Duration,
    last: Instant,
    expires: Instant,
}
impl Active {
    fn tick(&mut self, now: Instant) {
        if self.phase == Phase::Waiting {
            self.remaining = self
                .remaining
                .saturating_sub(now.saturating_duration_since(self.last));
        }
        self.last = now;
    }
}
#[derive(Clone, Default)]
pub struct NativeScheduleState(Arc<Mutex<Option<Active>>>);
pub struct SchedulePermit {
    state: NativeScheduleState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleResult {
    Observed,
    Cancelled,
    ExpiredBeforeRead,
}
#[derive(Debug, Serialize)]
pub struct ScheduleReport {
    pub status: ScheduleResult,
    pub revision: Option<super::sync_versions::VersionSummary>,
}
impl NativeScheduleState {
    /// Called only after explicit native confirmation for this exact pair.
    pub fn begin(&self, options: ScheduleOptions) -> Result<SchedulePermit, String> {
        self.begin_window(options.delay, Duration::from_secs(180))
    }
    fn begin_window(&self, delay: Duration, wall: Duration) -> Result<SchedulePermit, String> {
        let mut active = self.0.lock().map_err(|_| "Planification indisponible.")?;
        if active.is_some() {
            return Err("Une planification est déjà active.".into());
        }
        let now = Instant::now();
        *active = Some(Active {
            phase: Phase::Waiting,
            remaining: delay,
            last: now,
            expires: now + wall,
        });
        Ok(SchedulePermit {
            state: self.clone(),
        })
    }
    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        let mut state = self.0.lock().map_err(|_| "Planification indisponible.")?;
        let a = state
            .as_mut()
            .ok_or("En attente de la confirmation native ou aucune planification active.")?;
        let now = Instant::now();
        a.tick(now);
        if a.phase == Phase::Reading || a.remaining.is_zero() || now >= a.expires {
            return Err(
                "La fenêtre d'attente est terminée : annulez la lecture si nécessaire.".into(),
            );
        }
        a.phase = if paused {
            Phase::Paused
        } else {
            Phase::Waiting
        };
        Ok(())
    }
}
impl SchedulePermit {
    /// Returns None when the single confirmed observation may begin.
    pub(super) fn wait(
        &self,
        cancel: &CancellationToken,
    ) -> Result<Option<ScheduleResult>, String> {
        loop {
            let duration = {
                let mut state = self
                    .state
                    .0
                    .lock()
                    .map_err(|_| "Planification indisponible.")?;
                let a = state.as_mut().ok_or("Planification absente.")?;
                let now = Instant::now();
                a.tick(now);
                if cancel.is_cancelled() {
                    return Ok(Some(ScheduleResult::Cancelled));
                }
                if now >= a.expires {
                    return Ok(Some(ScheduleResult::ExpiredBeforeRead));
                }
                if a.phase == Phase::Waiting && a.remaining.is_zero() {
                    a.phase = Phase::Reading;
                    return Ok(None);
                }
                Duration::from_millis(50)
                    .min(a.expires.saturating_duration_since(now))
                    .min(if a.phase == Phase::Waiting {
                        a.remaining
                    } else {
                        Duration::from_millis(50)
                    })
            };
            std::thread::sleep(duration);
        }
    }
}
impl Drop for SchedulePermit {
    fn drop(&mut self) {
        if let Ok(mut a) = self.state.0.lock() {
            *a = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_does_not_consume_delay_and_expiry_is_bounded() {
        let now = Instant::now();
        let mut active = Active {
            phase: Phase::Waiting,
            remaining: Duration::from_secs(10),
            last: now,
            expires: now + Duration::from_secs(100),
        };
        active.tick(now + Duration::from_secs(2));
        assert_eq!(active.remaining, Duration::from_secs(8));
        active.phase = Phase::Paused;
        active.tick(now + Duration::from_secs(50));
        assert_eq!(active.remaining, Duration::from_secs(8));
        active.phase = Phase::Waiting;
        active.tick(now + Duration::from_secs(53));
        assert_eq!(active.remaining, Duration::from_secs(5));
        let state = NativeScheduleState::default();
        assert!(state.set_paused(true).is_err());
        let p = state
            .begin_window(Duration::from_secs(5), Duration::from_millis(100))
            .unwrap();
        // Exercise the real pause/resume controls and prevent a stalled test
        // host consuming its short synthetic wall deadline before a control.
        {
            let mut guard = state.0.lock().unwrap();
            guard.as_mut().unwrap().expires = Instant::now() + Duration::from_secs(5);
        }
        state.set_paused(true).unwrap();
        state.set_paused(false).unwrap();
        state.set_paused(true).unwrap();
        assert!(state
            .begin_window(Duration::ZERO, Duration::from_secs(1))
            .is_err());
        {
            let mut guard = state.0.lock().unwrap();
            guard.as_mut().unwrap().expires = Instant::now();
        }
        assert_eq!(
            p.wait(&CancellationToken::default()).unwrap(),
            Some(ScheduleResult::ExpiredBeforeRead)
        );
        drop(p);
        let p = state
            .begin_window(Duration::ZERO, Duration::from_secs(5))
            .unwrap();
        assert_eq!(p.wait(&CancellationToken::default()).unwrap(), None);
        assert!(state.set_paused(true).is_err());
    }
    #[test]
    fn cancelled_never_becomes_ready_and_invalid_options_refused() {
        assert!(ScheduleOptions::new(0, 4).is_err());
        assert!(ScheduleOptions::new(15, 0).is_err());
        let state = NativeScheduleState::default();
        let p = state.begin(ScheduleOptions::new(15, 4).unwrap()).unwrap();
        let token = CancellationToken::default();
        token.cancel();
        assert_eq!(p.wait(&token).unwrap(), Some(ScheduleResult::Cancelled));
        drop(p);
        assert!(state.begin(ScheduleOptions::new(30, 16).unwrap()).is_ok());
    }
}
