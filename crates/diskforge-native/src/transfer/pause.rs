//! Cooperative in-memory pause of the one active native copy. No persisted
//! resume token, new authority, new file, path, counter, or process restart.
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::{
    io,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferPhase {
    Copying,
    PauseRequested,
    Paused,
    ResumeRequested,
    Finalizing,
    Publishing,
    PauseExpired,
}
struct State {
    phase: TransferPhase,
    requested: Option<Instant>,
    remaining: Duration,
    revalidate: bool,
}
#[derive(Clone)]
pub(super) struct PauseControl(Arc<(Mutex<State>, Condvar)>, Option<u64>);
impl Default for PauseControl {
    fn default() -> Self {
        Self::with_limit(Duration::from_secs(120))
    }
}
impl PauseControl {
    fn with_limit(remaining: Duration) -> Self {
        Self(
            Arc::new((
                Mutex::new(State {
                    phase: TransferPhase::Copying,
                    requested: None,
                    remaining,
                    revalidate: false,
                }),
                Condvar::new(),
            )),
            None,
        )
    }
    #[cfg(any(windows, test))]
    pub(super) fn with_copy_rate(rate: u64) -> Self {
        let mut control = Self::default();
        control.1 = Some(rate);
        control
    }
    pub(super) fn copy_rate(&self) -> Option<u64> {
        self.1
    }
    #[cfg(test)]
    pub(super) fn test_limit(duration: Duration) -> Self {
        Self::with_limit(duration)
    }
    pub(super) fn phase(&self) -> Result<TransferPhase, String> {
        let (mutex, _) = &*self.0;
        mutex
            .lock()
            .map(|s| s.phase)
            .map_err(|_| "Contrôle de copie indisponible.".into())
    }
    pub(super) fn request(&self, paused: bool) -> Result<(), String> {
        let (mutex, cond) = &*self.0;
        let mut s = mutex
            .lock()
            .map_err(|_| "Contrôle de copie indisponible.")?;
        let now = Instant::now();
        if paused {
            if s.requested.is_some() {
                return Ok(());
            }
            if s.phase != TransferPhase::Copying || s.remaining.is_zero() {
                return Err("La phase actuelle ne permet pas de pause.".into());
            }
            s.requested = Some(now);
            s.phase = TransferPhase::PauseRequested;
        } else {
            let started = s.requested.ok_or("Aucune pause en attente ni active.")?;
            let elapsed = now.saturating_duration_since(started);
            if elapsed >= s.remaining {
                return Err("Délai de pause expiré ; attendre l’arrêt natif.".into());
            }
            s.remaining = s.remaining.saturating_sub(elapsed);
            s.requested = None;
            // Even a very short pause request is revalidated at the next
            // checkpoint. No successful resume is claimed before checks.
            s.revalidate = true;
            s.phase = TransferPhase::ResumeRequested;
        }
        cond.notify_all();
        Ok(())
    }
    /// Serialize an accepted cancellation against entry into the atomic
    /// no-replace publication. Once publication is engaged, refusing cancel
    /// is honest: wait for the journal's real terminal result.
    pub(super) fn cancel(&self, token: &CancellationToken) -> Result<(), String> {
        let (mutex, cond) = &*self.0;
        let state = mutex
            .lock()
            .map_err(|_| "Contrôle de copie indisponible.")?;
        if state.phase == TransferPhase::Publishing {
            return Err("Publication déjà engagée ; attendre le résultat confirmé.".into());
        }
        token.cancel();
        cond.notify_all();
        Ok(())
    }
    pub(super) fn begin_publication(&self, token: &CancellationToken) -> io::Result<()> {
        let (mutex, _) = &*self.0;
        let mut state = mutex
            .lock()
            .map_err(|_| io::Error::other("Contrôle de copie indisponible."))?;
        super::cancelled(token)?;
        if state.phase != TransferPhase::Finalizing {
            return Err(io::Error::other("Phase de publication incompatible."));
        }
        state.phase = TransferPhase::Publishing;
        Ok(())
    }
    pub(super) fn checkpoint(
        &self,
        cancel: &CancellationToken,
        finishing: bool,
        revalidate: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        let (mutex, cond) = &*self.0;
        let mut state = mutex
            .lock()
            .map_err(|_| io::Error::other("Contrôle de copie indisponible."))?;
        loop {
            super::cancelled(cancel)?;
            if let Some(start) = state.requested {
                let elapsed = start.elapsed();
                if elapsed >= state.remaining {
                    state.phase = TransferPhase::PauseExpired;
                    cancel.cancel();
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Pause cumulée expirée ; copie interrompue sans publication.",
                    ));
                }
                state.phase = TransferPhase::Paused;
                let wait = state
                    .remaining
                    .saturating_sub(elapsed)
                    .min(Duration::from_millis(50));
                state = cond
                    .wait_timeout(state, wait)
                    .map_err(|_| io::Error::other("Contrôle de copie indisponible."))?
                    .0;
            } else {
                let validate = std::mem::take(&mut state.revalidate);
                if validate {
                    state.phase = TransferPhase::ResumeRequested;
                    drop(state);
                    super::cancelled(cancel)?;
                    revalidate()?;
                    super::cancelled(cancel)?;
                    state = mutex
                        .lock()
                        .map_err(|_| io::Error::other("Contrôle de copie indisponible."))?;
                }
                state.phase = if finishing {
                    TransferPhase::Finalizing
                } else {
                    TransferPhase::Copying
                };
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_budget_is_cumulative_and_repeated_request_does_not_reset() {
        let gate = PauseControl::test_limit(Duration::from_secs(10));
        gate.request(true).unwrap();
        let (lock, _) = &*gate.0;
        {
            let mut s = lock.lock().unwrap();
            s.requested = Some(Instant::now() - Duration::from_secs(6));
        }
        gate.request(true).unwrap();
        gate.request(false).unwrap();
        assert!(lock.lock().unwrap().remaining <= Duration::from_secs(4));
        let cancel = CancellationToken::default();
        gate.checkpoint(&cancel, false, || Ok(())).unwrap();
        assert_eq!(gate.phase().unwrap(), TransferPhase::Copying);
        gate.request(true).unwrap();
        {
            let mut s = lock.lock().unwrap();
            s.requested = Some(Instant::now() - Duration::from_secs(5));
        }
        assert!(gate.request(false).is_err());
        let err = gate
            .checkpoint(&cancel, false, || panic!("expired pause cannot resume"))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(cancel.is_cancelled());
        assert_eq!(gate.phase().unwrap(), TransferPhase::PauseExpired);
    }
}
