//! Candidate native-only single-file one-shot backup. No IPC, persisted grant,
//! background startup, automatic retry or user-facing activation. The caller
//! must hold the shared selection permit and explicitly confirm the preview.
use super::{
    sync_schedule::{NativeScheduleState, ScheduleOptions},
    *,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub(super) fn check_rate(rate: u64) -> io::Result<()> {
    if [1, 4, 16].into_iter().any(|m| rate == m * 1024 * 1024) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Débit planifié refusé.",
        ))
    }
}

pub(super) fn block_delay(bytes: usize, rate: u64) -> io::Result<Duration> {
    check_rate(rate)?;
    if bytes == 0 || bytes > BLOCK_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Bloc planifié refusé.",
        ));
    }
    // Round up to avoid ever granting a block earlier than the configured cap.
    Ok(Duration::from_nanos(
        (bytes as u64 * 1_000_000_000).div_ceil(rate),
    ))
}

#[cfg(any(windows, test))]
pub(super) fn snapshot_digest(
    source: &mut File,
    size: u64,
    cancel: &CancellationToken,
) -> io::Result<[u8; 32]> {
    if size > 64 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Taille planifiée refusée.",
        ));
    }
    let before = source.metadata()?;
    if !before.is_file() || before.len() != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Sélection modifiée.",
        ));
    }
    source.seek(SeekFrom::Start(0))?;
    let hash = hash_exact(source, size, cancel)?;
    let after = source.metadata()?;
    if after.len() != size || before.modified()? != after.modified()? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Sélection modifiée.",
        ));
    }
    source.seek(SeekFrom::Start(0))?;
    Ok(hash)
}

/// Separate, single-use waiting-to-worker cancellation authority. The caller
/// never receives the raw worker token, so cancellation after dispatch always
/// uses the existing atomic publication barrier.
enum ControlPhase {
    Fresh,
    #[cfg(any(windows, test))]
    Waiting(CancellationToken),
    #[cfg(windows)]
    Active(NativeTransferState, u64),
    #[cfg(any(windows, test))]
    Finished,
}
#[derive(Clone)]
pub struct BackupScheduleControl(Arc<Mutex<ControlPhase>>);
impl Default for BackupScheduleControl {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(ControlPhase::Fresh)))
    }
}
impl BackupScheduleControl {
    #[cfg(any(windows, test))]
    fn begin(&self) -> Result<CancellationToken, String> {
        let mut phase = self
            .0
            .lock()
            .map_err(|_| "Contrôle planifié indisponible.")?;
        if !matches!(*phase, ControlPhase::Fresh) {
            return Err("Contrôle planifié déjà utilisé.".into());
        }
        let cancel = CancellationToken::default();
        *phase = ControlPhase::Waiting(cancel.clone());
        Ok(cancel)
    }
    #[cfg(any(windows, test))]
    fn require_fresh(&self) -> Result<(), String> {
        let phase = self
            .0
            .lock()
            .map_err(|_| "Contrôle planifié indisponible.")?;
        if !matches!(*phase, ControlPhase::Fresh) {
            return Err("Contrôle planifié déjà utilisé.".into());
        }
        Ok(())
    }

    #[cfg(any(windows, test))]
    fn finish_unstarted(&self) -> Result<(), String> {
        let mut phase = self
            .0
            .lock()
            .map_err(|_| "Contrôle planifié indisponible.")?;
        if !matches!(*phase, ControlPhase::Fresh) {
            return Err("Contrôle planifié déjà utilisé.".into());
        }
        *phase = ControlPhase::Finished;
        Ok(())
    }

    pub fn cancel(&self) -> Result<(), String> {
        let phase = self
            .0
            .lock()
            .map_err(|_| "Contrôle planifié indisponible.")?;
        match &*phase {
            #[cfg(any(windows, test))]
            ControlPhase::Waiting(token) => {
                token.cancel();
                Ok(())
            }
            #[cfg(windows)]
            ControlPhase::Active(state, job) => state.cancel(*job),
            _ => Err("Aucune sauvegarde planifiée active.".into()),
        }
    }
}

fn confirmation_preview(
    quota: BackupQuota,
    options: ScheduleOptions,
    plan_preview: &str,
) -> String {
    format!(
        "Sauvegarde distincte unique après {} secondes actives, copie limitée à {} Mio/s.
         Quota choisi : {} Mio de données logiques ; plafond effectif par fichier : 64 Mio ; marge : 64 Kio.
         Le départ expire 180 secondes depuis la sélection : une pause d'attente n'étend pas cette fenêtre.
         Le nom cible est figé ; une collision tardive sera refusée. Aucun écrasement, aucune suppression, aucun nouveau nom automatique.
         Annuler pendant l'attente empêche le départ. Une annulation acceptée pendant la copie conserve le partiel identifiable s'il existe, sans le publier ; une publication déjà engagée ne peut pas être annulée.
         Aucune relance ni démarrage automatique, aucune sauvegarde complète de dossier. Les lectures de vérification peuvent dépasser le débit de copie.
         Confirmer les chemins ci-dessous.

{}",
        options.delay_seconds(),
        options.rate_mib(),
        quota.mib(),
        plan_preview,
    )
}

/// One consumed plan holding native handles and a fixed destination name.
/// Construction is Windows-only; not exposed to the renderer.
pub struct PreparedScheduledBackup {
    plan: PreparedTransfer,
    options: ScheduleOptions,
    // Same typed quota passed to the held native backup plan at construction.
    quota: BackupQuota,
}
impl PreparedScheduledBackup {
    #[cfg(all(windows, test))]
    pub(super) fn expire_for_fixture(&mut self) {
        self.plan.expire_for_fixture();
    }

    pub fn preview(&self) -> String {
        confirmation_preview(self.quota, self.options, &self.plan.preview())
    }

    /// Trusted Rust host only: the held plan is consumed and the exact native
    /// preview is presented once. There is intentionally no IPC command or
    /// renderer-supplied confirmation boolean. Refusing never starts a wait,
    /// creates a journal, or writes data.
    pub fn confirm_and_wait(
        self,
        permit: super::session::SelectionPermit,
        scheduler: &NativeScheduleState,
        journal: &Path,
        control: &BackupScheduleControl,
        confirm_native: impl FnOnce(&str) -> bool,
    ) -> Result<Option<TransferSnapshot>, String> {
        #[cfg(not(windows))]
        {
            let _ = (self, permit, scheduler, journal, control, confirm_native);
            Err("Sauvegarde planifiée native indisponible sur ce système.".into())
        }
        #[cfg(windows)]
        {
            control.require_fresh()?;
            if !confirm_native(&self.preview()) {
                control.finish_unstarted()?;
                return Ok(None);
            }
            self.wait_and_start(permit, scheduler, journal, control)
        }
    }

    /// Called only after native selection and an explicit native confirmation
    /// of the delay, rate, quota, fixed paths/name and single-file preview.
    /// Must be executed on a blocking worker. The caller retains the
    /// cancellation control, which serializes dispatch and cancellation. A shared
    /// selection permit prevents competing normal copies during the wait.
    fn wait_and_start(
        self,
        permit: super::session::SelectionPermit,
        scheduler: &NativeScheduleState,
        journal: &Path,
        control: &BackupScheduleControl,
    ) -> Result<Option<TransferSnapshot>, String> {
        #[cfg(not(windows))]
        {
            let _ = (self, permit, scheduler, journal, control);
            return Err("Sauvegarde planifiée native indisponible sur ce système.".into());
        }
        #[cfg(windows)]
        {
            let cancel = control.begin()?;
            let waiting = scheduler.begin(self.options).and_then(|scheduled| {
                let ready = scheduled.wait(&cancel)?;
                Ok((scheduled, ready))
            });
            // The handoff lock is shared with cancel(). A cancellation which
            // gets this lock first prevents dispatch; one arriving afterward
            // reaches the registered native worker/barrier, never its raw token.
            let mut phase = control
                .0
                .lock()
                .map_err(|_| "Contrôle planifié indisponible.")?;
            *phase = ControlPhase::Finished;
            let (scheduled, ready) = waiting?;
            if ready.is_some() || cancel.is_cancelled() {
                return Ok(None);
            }
            let owner = permit.owner();
            let result =
                permit.start_with_rate(self.plan, journal, Some(self.options.rate_bytes()));
            drop(scheduled);
            let record = result?;
            *phase = ControlPhase::Active(owner, record.id);
            Ok(Some(record))
        }
    }
}

/// A scheduled backup remains strictly smaller than the general 1 GiB bound.
/// The configured quota is separately rechecked by the existing native worker.
pub fn prepare_scheduled_backup(
    source: PathBuf,
    destination: PathBuf,
    quota: BackupQuota,
    options: ScheduleOptions,
    cancel: &CancellationToken,
) -> Result<PreparedScheduledBackup, String> {
    #[cfg(windows)]
    {
        let mut plan = prepare_sync_backup_with_quota(source, destination, quota)?;
        plan.attach_schedule_digest(cancel)?;
        Ok(PreparedScheduledBackup {
            plan,
            options,
            quota,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (source, destination, quota, options, cancel);
        Err("Sauvegarde planifiée native indisponible sur ce système.".into())
    }
}

/// Native host candidate, intentionally unregistered in the renderer. The host
/// must supply the actual Rust/native picker and confirmation callbacks, retain
/// the cancellation control, and enforce the owner-window lifecycle. No path,
/// confirmation, or automatic launch originates in renderer IPC.
pub fn choose_confirm_and_schedule_backup_native(
    state: &NativeTransferState,
    scheduler: &NativeScheduleState,
    journal: &Path,
    control: &BackupScheduleControl,
    quota: BackupQuota,
    options: ScheduleOptions,
    pick_source: impl FnOnce() -> Result<Option<PathBuf>, String>,
    pick_destination: impl FnOnce() -> Result<Option<PathBuf>, String>,
    confirm_native: impl FnOnce(&str) -> bool,
) -> Result<Option<TransferSnapshot>, String> {
    #[cfg(not(windows))]
    {
        let _ = (
            state,
            scheduler,
            journal,
            control,
            quota,
            options,
            pick_source,
            pick_destination,
            confirm_native,
        );
        Err("Sauvegarde planifiée native indisponible sur ce système.".into())
    }
    #[cfg(windows)]
    {
        control.require_fresh()?;
        let permit = state.begin_selection()?;
        let Some(source) = pick_source()? else {
            control.finish_unstarted()?;
            return Ok(None);
        };
        let Some(destination) = pick_destination()? else {
            control.finish_unstarted()?;
            return Ok(None);
        };
        let plan = prepare_scheduled_backup(
            source,
            destination,
            quota,
            options,
            &CancellationToken::default(),
        )?;
        plan.confirm_and_wait(permit, scheduler, journal, control, confirm_native)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waiting_cancel_is_single_use_and_never_accepted_before_or_after_waiting() {
        let c = BackupScheduleControl::default();
        assert!(c.cancel().is_err());
        let token = c.begin().unwrap();
        assert!(c.begin().is_err());
        c.cancel().unwrap();
        assert!(token.is_cancelled());
        *c.0.lock().unwrap() = ControlPhase::Finished;
        assert!(c.cancel().is_err());
        assert!(c.begin().is_err());
    }
    #[test]
    fn preview_shows_exact_quota_effective_bound_and_no_hidden_authority() {
        let options = ScheduleOptions::new(30, 4).unwrap();
        for quota_mib in [64, 256, 1024] {
            let preview = confirmation_preview(
                BackupQuota::from_mib(quota_mib).unwrap(),
                options,
                "fixture source ; fixture fixed target",
            );
            assert!(preview.contains(&format!("Quota choisi : {quota_mib} Mio")));
            assert!(preview.contains("plafond effectif par fichier : 64 Mio"));
            assert!(preview.contains("30 secondes actives"));
            assert!(preview.contains("4 Mio/s"));
            assert!(preview.contains("180 secondes depuis la sélection"));
            assert!(preview.contains("Aucun écrasement"));
            assert!(preview.contains("Annuler pendant l'attente empêche le départ"));
            assert!(preview.contains("publication déjà engagée ne peut pas être annulée"));
            assert!(preview.ends_with("fixture source ; fixture fixed target"));
        }
        let control = BackupScheduleControl::default();
        control.require_fresh().unwrap();
        control.finish_unstarted().unwrap();
        assert!(control.require_fresh().is_err());
        assert!(control.begin().is_err());
        assert!(control.cancel().is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn unsupported_host_invokes_neither_native_picker_nor_confirmation() {
        let control = BackupScheduleControl::default();
        let state = NativeTransferState::default();
        let result = choose_confirm_and_schedule_backup_native(
            &state,
            &NativeScheduleState::default(),
            Path::new("fixture-unused-journal.sqlite3"),
            &control,
            BackupQuota::from_mib(64).unwrap(),
            ScheduleOptions::new(15, 1).unwrap(),
            || panic!("unsupported host cannot pick a source"),
            || panic!("unsupported host cannot pick a destination"),
            |_| panic!("unsupported host cannot confirm"),
        );
        assert!(result.is_err());
        assert!(state.snapshot().unwrap().is_none());
        assert!(state.begin_selection().is_ok());
    }

    #[test]
    fn rate_limits_round_up_without_zero_or_unbounded_options() {
        assert_eq!(
            block_delay(65536, 1048576).unwrap(),
            Duration::from_millis(62) + Duration::from_micros(500)
        );
        assert_eq!(block_delay(1, 16777216).unwrap(), Duration::from_nanos(60));
        for rate in [0, 1, 1024 * 1024 + 1, u64::MAX] {
            assert!(block_delay(1, rate).is_err());
        }
        assert!(block_delay(0, 1048576).is_err());
        assert!(block_delay(BLOCK_BYTES + 1, 1048576).is_err());
    }
}
