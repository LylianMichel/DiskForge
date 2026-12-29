//! Native worker and explicit selection permit. No caller-supplied paths via IPC.
use super::{journal::Journal, pause::PauseControl, *};
#[cfg(windows)]
use std::thread;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[cfg(any(windows, test))]
pub(super) fn worker_error_observation(
    journal: &Journal,
    fallback: TransferRecord,
    error: String,
) -> TransferRecord {
    let mut known = match journal.get(fallback.id) {
        Ok(mut durable) => match durable.status.as_str() {
            // Verification was persisted, but completion is not established.
            "verified" => {
                durable.error = Some(error);
                return durable;
            }
            "published" | "verified_unpublished" | "interrupted" | "failed" => return durable,
            "planned" | "copying" => durable,
            _ => fallback,
        },
        Err(_) => fallback,
    };
    // The worker exited without a durable terminal outcome. Report the
    // observation as incomplete, without claiming verification or failure.
    known.status = "planned".into();
    known.phase = None;
    known.error = Some(error);
    known
}

/// Explicit, finite logical byte budget for one native backup. Not a
/// persistent quota, reservation, retained bytes counter or volume limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupQuota(u32);
const QUOTA_ERROR: &str = "Quota de sauvegarde dépassé.";
const CAPACITY_ERROR: &str = "Espace disponible insuffisant pour la sauvegarde (marge incluse).";
impl BackupQuota {
    pub fn from_mib(mib: u32) -> Result<Self, String> {
        if [64, 256, 1024].contains(&mib) {
            Ok(Self(mib))
        } else {
            Err("Quota de sauvegarde invalide.".into())
        }
    }
    pub fn mib(self) -> u32 {
        self.0
    }
    pub fn bytes(self) -> u64 {
        u64::from(self.0) * 1024 * 1024
    }
    fn check(self, size: u64) -> Result<(), String> {
        if size > self.bytes() || size > super::reports::MAX_RESTORE_BYTES {
            Err(QUOTA_ERROR.into())
        } else {
            Ok(())
        }
    }
    pub(super) fn check_capacity(self, size: u64, available: u64) -> Result<(), String> {
        self.check(size)?;
        if size
            .checked_add(SPACE_MARGIN)
            .is_none_or(|required| required > available)
        {
            Err(CAPACITY_ERROR.into())
        } else {
            Ok(())
        }
    }
}

pub type TransferSnapshot = TransferRecord;

pub struct PreparedTransfer {
    source_path: PathBuf,
    dest_path: PathBuf,
    #[cfg(windows)]
    source: File,
    #[cfg(windows)]
    destination: Dir,
    name: String,
    size: u64,
    available: u64,
    #[cfg(windows)]
    origin: TransferOrigin,
    #[cfg(windows)]
    backup_quota: Option<BackupQuota>,
    #[cfg(windows)]
    selected_at: std::time::Instant,
    #[cfg(windows)]
    scheduled_digest: Option<[u8; 32]>,
    #[cfg(all(windows, test))]
    fixture_expired: bool,
}
impl PreparedTransfer {
    // The test-only injection can only expire authority, never extend it. It
    // avoids a subtraction before the runner's monotonic clock origin.
    #[cfg(all(windows, test))]
    pub(super) fn expire_for_fixture(&mut self) {
        self.fixture_expired = true;
    }

    #[cfg(windows)]
    fn schedule_expired(&self) -> bool {
        #[cfg(test)]
        if self.fixture_expired {
            return true;
        }
        self.selected_at.elapsed() >= std::time::Duration::from_secs(180)
    }

    #[cfg(windows)]
    pub(super) fn attach_schedule_digest(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<(), String> {
        if self.backup_quota.is_none() || self.size > 64 * 1024 * 1024 {
            return Err("Sauvegarde planifiée limitée à un fichier de 64 Mio.".into());
        }
        windows::revalidate_source(&self.source, &self.source_path, self.size)?;
        self.scheduled_digest = Some(
            super::scheduled_backup::snapshot_digest(&mut self.source, self.size, cancel)
                .map_err(|e| e.to_string())?,
        );
        Ok(())
    }

    /// Queue accepts only ordinary copies. No backup/restore or mutation.
    pub(super) fn queue_copy_info(&self) -> Result<(u64, std::time::Instant), String> {
        #[cfg(windows)]
        {
            if self.origin == TransferOrigin::Unknown && self.backup_quota.is_none() {
                return Ok((self.size, self.selected_at));
            }
        }
        Err("Seule une copie locale ordinaire est admissible.".into())
    }
    pub fn preview(&self) -> String {
        format!("Copier le fichier :\n{}\n\nVers :\n{}\n\nTaille : {} octets ; espace disponible : {} octets.\nL’original est conservé. Aucun écrasement. Seul le flux principal est copié, pas les ACL ni les métadonnées étendues.\nConfirmer la copie ?",self.source_path.display(),self.dest_path.join(&self.name).display(),self.size,self.available)
    }
}

/// Generate exactly one confirmed, unused destination name before any write.
/// Never use a renderer path/name, silently truncate, or retry after confirmation.
#[cfg(any(windows, test))]
pub(super) fn choose_distinct_name(dir: &Dir, original: &str) -> Result<String, String> {
    if !journal::safe_name(original) {
        return Err("Nom source non autorisé.".into());
    }
    let path = Path::new(original);
    let stem = path
        .file_stem()
        .and_then(|v| v.to_str())
        .ok_or("Nom source invalide.")?;
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .map(|v| format!(".{v}"))
        .unwrap_or_default();
    for index in 1..=100 {
        let candidate = format!("{stem} - copie distincte {index:03}{extension}");
        if !journal::safe_name(&candidate) {
            return Err("Nom de copie distincte trop long ou non autorisé.".into());
        }
        match journal::require_absent(dir, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Destination refusée : {e}")),
        }
    }
    Err("Aucun nom distinct libre parmi les 100 candidats. Choisissez un autre dossier.".into())
}
/// Must be called only after native selection of one file and destination folder.
pub fn prepare_transfer(source: PathBuf, dest: PathBuf) -> Result<PreparedTransfer, String> {
    prepare_transfer_mode(source, dest, false, None)
}
/// Separate native-only mode for conserving conflicting versions. The chosen
/// filename is fixed before the confirmation and the common worker rechecks it.
pub fn prepare_distinct_transfer(
    source: PathBuf,
    dest: PathBuf,
) -> Result<PreparedTransfer, String> {
    prepare_transfer_mode(source, dest, true, None)
}
/// Single-file backup is the same distinct copy, but bounded by the
/// existing restoration limit before any native confirmation/publication.
pub fn prepare_sync_backup(source: PathBuf, dest: PathBuf) -> Result<PreparedTransfer, String> {
    prepare_sync_backup_with_quota(source, dest, BackupQuota::from_mib(1024)?)
}
pub fn prepare_sync_backup_with_quota(
    source: PathBuf,
    dest: PathBuf,
    quota: BackupQuota,
) -> Result<PreparedTransfer, String> {
    prepare_transfer_mode(source, dest, true, Some(quota))
}
#[cfg(test)]
mod backup_tests {
    use super::*;
    #[test]
    fn backup_size_limits_match_recovery_and_capacity() {
        for value in [64, 256, 1024] {
            let quota = BackupQuota::from_mib(value).unwrap();
            assert!(quota.check(0).is_ok());
            assert!(quota.check(quota.bytes()).is_ok());
            assert_eq!(quota.check(quota.bytes() + 1).unwrap_err(), QUOTA_ERROR);
            assert!(quota
                .check_capacity(quota.bytes(), quota.bytes() + SPACE_MARGIN)
                .is_ok());
            assert_eq!(
                quota
                    .check_capacity(quota.bytes(), quota.bytes() + SPACE_MARGIN - 1)
                    .unwrap_err(),
                CAPACITY_ERROR
            );
        }
        assert_eq!(
            BackupQuota::from_mib(1024).unwrap().bytes(),
            super::super::reports::MAX_RESTORE_BYTES
        );
        for value in [0, 1, 63, 65, 1025, u32::MAX] {
            assert!(BackupQuota::from_mib(value).is_err());
        }
        assert!(BackupQuota::from_mib(1024)
            .unwrap()
            .check(u64::MAX)
            .is_err());
    }
}
fn prepare_transfer_mode(
    source: PathBuf,
    dest: PathBuf,
    distinct: bool,
    backup_quota: Option<BackupQuota>,
) -> Result<PreparedTransfer, String> {
    #[cfg(windows)]
    {
        if !journal::safe_display_path(&source) || !journal::safe_display_path(&dest) {
            return Err("Chemin de confirmation ambigu ou non représentable.".into());
        }
        let file = windows::open_source(&source)?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        if let Some(quota) = backup_quota {
            quota.check(size)?;
        }
        let dir = windows::open_destination(&dest)?;
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Nom source invalide")?
            .to_owned();
        let name = if distinct {
            choose_distinct_name(&dir, &name)?
        } else {
            name
        };
        journal::require_absent(&dir, &name).map_err(|e| format!("Destination refusée : {e}"))?;
        let available = windows::available(&dir, &dest)?;
        if let Some(quota) = backup_quota {
            quota.check_capacity(size, available)?;
        }
        if size > crate::JS_MAX || size.checked_add(SPACE_MARGIN).is_none_or(|n| n > available) {
            return Err("Espace insuffisant ou taille hors limite.".into());
        }
        Ok(PreparedTransfer {
            source_path: source,
            dest_path: dest,
            source: file,
            destination: dir,
            name,
            size,
            available,
            origin: if distinct {
                TransferOrigin::SyncForgeDistinct
            } else {
                TransferOrigin::Unknown
            },
            backup_quota,
            selected_at: std::time::Instant::now(),
            scheduled_digest: None,
            #[cfg(test)]
            fixture_expired: false,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (source, dest, distinct, backup_quota);
        Err("Transfert natif V0.4 réservé à Windows NTFS local.".into())
    }
}

struct ActiveTransfer {
    cancel: CancellationToken,
    pause: PauseControl,
}
#[derive(Default)]
struct Inner {
    selecting: bool,
    active: Option<ActiveTransfer>,
    current: Option<TransferRecord>,
}
#[derive(Clone, Default)]
pub struct NativeTransferState(Arc<Mutex<Inner>>);
impl NativeTransferState {
    pub fn begin_selection(&self) -> Result<SelectionPermit, String> {
        let mut inner = self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?;
        if inner.selecting || inner.active.is_some() {
            return Err("Un transfert ou une sélection est déjà en cours.".into());
        }
        inner.selecting = true;
        Ok(SelectionPermit {
            state: self.clone(),
            started: false,
        })
    }
    pub fn snapshot(&self) -> Result<Option<TransferSnapshot>, String> {
        let inner = self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?;
        let mut current = inner.current.clone();
        if let (Some(record), Some(active)) = (&mut current, &inner.active) {
            record.phase = Some(active.pause.phase()?);
        }
        Ok(current)
    }
    pub fn cancel(&self, id: u64) -> Result<(), String> {
        let inner = self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?;
        if inner.current.as_ref().is_none_or(|r| r.id != id) {
            return Err("Identifiant de transfert inconnu.".into());
        }
        let active = inner.active.as_ref().ok_or("Aucun transfert actif.")?;
        active.pause.cancel(&active.cancel)
    }
    pub fn set_paused(&self, id: u64, paused: bool) -> Result<(), String> {
        let inner = self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?;
        if inner.current.as_ref().is_none_or(|r| r.id != id) {
            return Err("Identifiant de transfert inconnu.".into());
        }
        let active = inner.active.as_ref().ok_or("Aucun transfert actif.")?;
        if active.cancel.is_cancelled() {
            return Err("Annulation déjà demandée.".into());
        }
        active.pause.request(paused)
    }
}
pub struct SelectionPermit {
    state: NativeTransferState,
    started: bool,
}
impl Drop for SelectionPermit {
    fn drop(&mut self) {
        if !self.started {
            if let Ok(mut inner) = self.state.0.lock() {
                inner.selecting = false;
            }
        }
    }
}
impl SelectionPermit {
    #[cfg(windows)]
    pub(super) fn owner(&self) -> NativeTransferState {
        self.state.clone()
    }
    /// Call only after explicit native confirmation of the preview.
    pub fn start(
        self,
        plan: PreparedTransfer,
        journal_path: &Path,
    ) -> Result<TransferSnapshot, String> {
        self.start_with_rate(plan, journal_path, None)
    }
    pub(super) fn start_with_rate(
        mut self,
        mut plan: PreparedTransfer,
        journal_path: &Path,
        scheduled_rate: Option<u64>,
    ) -> Result<TransferSnapshot, String> {
        #[cfg(not(windows))]
        {
            let _ = (&mut self, &mut plan, journal_path, scheduled_rate);
            return Err("Transfert natif non disponible sur ce système.".into());
        }
        #[cfg(windows)]
        {
            if scheduled_rate.is_some() != plan.scheduled_digest.is_some() {
                return Err("Plan de sauvegarde planifiée incohérent.".into());
            }
            if scheduled_rate.is_some() {
                super::scheduled_backup::check_rate(scheduled_rate.unwrap())
                    .map_err(|e| e.to_string())?;
                if plan.schedule_expired() {
                    return Err("Sélection planifiée expirée.".into());
                }
            }
            windows::revalidate_source(&plan.source, &plan.source_path, plan.size)?;
            let available = windows::available(&plan.destination, &plan.dest_path)?;
            journal::require_absent(&plan.destination, &plan.name)
                .map_err(|e| format!("Destination refusée : {e}"))?;
            if let Some(quota) = plan.backup_quota {
                quota.check_capacity(plan.size, available)?;
            }
            if plan
                .size
                .checked_add(SPACE_MARGIN)
                .is_none_or(|n| n > available)
            {
                return Err("Espace disponible insuffisant.".into());
            }
            let journal = Journal::open(journal_path)?;
            let record = journal.plan_with_origin(
                plan.source_path.to_str().ok_or("Chemin source invalide")?,
                plan.dest_path
                    .join(&plan.name)
                    .to_str()
                    .ok_or("Chemin cible invalide")?,
                plan.size,
                plan.origin,
            )?;
            let mut active_record = record.clone();
            active_record.status = "copying".into();
            let cancel = CancellationToken::default();
            let pause = scheduled_rate
                .map(PauseControl::with_copy_rate)
                .unwrap_or_default();
            active_record.phase = Some(TransferPhase::Copying);
            let worker_pause = pause.clone();
            let state = self.state.clone();
            let cancel_worker = cancel.clone();
            let mut inner = self
                .state
                .0
                .lock()
                .map_err(|_| "État du transfert indisponible.")?;
            inner.active = Some(ActiveTransfer { cancel, pause });
            inner.current = Some(active_record.clone());
            let job=thread::Builder::new().name("diskforge-transfer".into()).spawn(move|| {
                let worker_state=state.clone();let id=record.id;let fallback=record.clone();
                let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    // For a budgeted backup, revalidate free space and both
                    // selected identities again in the worker immediately
                    // before any content write, never trust the earlier free
                    // space snapshot. A refused preflight is journalled with
                    // no part, no write, no new destination.
                    if let Some(expected_digest)=plan.scheduled_digest {
                        if plan.schedule_expired()
                            || super::scheduled_backup::snapshot_digest(&mut plan.source,plan.size,&cancel_worker).ok()!=Some(expected_digest)
                            || plan.schedule_expired()
                        {
                            return journal::fail_preflight(&journal,record,"Sélection planifiée expirée ou empreinte modifiée.",cancel_worker.is_cancelled());
                        }
                    }
                    let free=if let Some(quota)=plan.backup_quota{
                        let check=windows::revalidate_source(&plan.source,&plan.source_path,plan.size)
                            .and_then(|_|windows::available(&plan.destination,&plan.dest_path))
                            .and_then(|fresh|quota.check_capacity(plan.size,fresh).map(|_|fresh));
                        match check{
                            Ok(fresh) if !cancel_worker.is_cancelled()=>fresh,
                            Ok(_)=>return journal::fail_preflight(&journal,record,"Annulation avant écriture.",true),
                            Err(_)=>return journal::fail_preflight(&journal,record,"Préflight sauvegarde refusé : capacité ou sélection modifiée.",cancel_worker.is_cancelled()),
                        }
                    }else{available};
                    let dest_path=&plan.dest_path;
                    let budgeted=plan.backup_quota.is_some();
                    let source_path=&plan.source_path;
                    let final_name=&plan.name;
                    let expected=plan.size;
                    let scheduled_digest=plan.scheduled_digest;
                    journal::execute_with_pause(&journal,record,&mut plan.source,&plan.destination,final_name,free,&cancel_worker,Some(&worker_pause),|source,dir,part|{
                        // Revalidation after every resumed checkpoint, using
                        // only the held, independently confirmed native handles.
                        windows::revalidate_source(source,source_path,expected).map_err(io::Error::other)?;
                        let remaining=if let Some((file,name,copied))=part{
                            if copied>expected||file.metadata()?.len()!=copied{
                                return Err(io::Error::new(io::ErrorKind::InvalidData,"Taille du partiel modifiée pendant la pause."));
                            }
                            let observation=PartialCopy{name:name.into(),bytes:copied,file:file.try_clone()?};
                            windows::revalidate_partial(dir,&observation)?;
                            expected-copied
                        }else{expected};
                        let free=windows::available(dir,dest_path).map_err(io::Error::other)?;
                        if remaining.checked_add(SPACE_MARGIN).is_none_or(|required|required>free){
                            return Err(io::Error::new(io::ErrorKind::StorageFull,"Capacité insuffisante à la reprise."));
                        }
                        journal::require_absent(dir,final_name)
                    },|p| {if let Ok(mut inner)=worker_state.0.lock(){if let Some(current)=inner.current.as_mut().filter(|r|r.id==id){current.copied_bytes=p.copied_bytes;}}},|part,dir,_name|{
                        if let Some(expected_digest)=scheduled_digest {
                            if super::scheduled_backup::snapshot_digest(&mut part.file,expected,&cancel_worker)?!=expected_digest {
                                return Err(io::Error::new(io::ErrorKind::InvalidData,"Empreinte planifiée différente avant publication."));
                            }
                        }
                        // Confirm the same destination/part again before the
                        // unchanged no-replacement publisher, after any pause.
                        let free=windows::available(dir,dest_path).map_err(io::Error::other)?;
                        if budgeted&&free<SPACE_MARGIN{return Err(io::Error::new(io::ErrorKind::StorageFull,"Marge de sécurité indisponible avant publication."));}
                        windows::revalidate_partial(dir,part)?;
                        Ok(())
                    },windows::publish)
                }));
                let terminal=match result {
                    Ok(Ok(record))=>record,
                    other=>worker_error_observation(&journal, fallback, match other {
                        Ok(Err(error))=>error,
                        _=>"Transfert interrompu : résultat incertain, consulter le journal.".into(),
                    }),
                };
                if let Ok(mut inner)=state.0.lock(){inner.current=Some(terminal);inner.active=None;}
            });
            if job.is_err() {
                inner.active = None;
                inner.current = None;
                return Err("Worker indisponible ; consultez le journal local.".into());
            }
            inner.selecting = false;
            self.started = true;
            Ok(active_record)
        }
    }
}

pub fn recent_transfers(path: &Path) -> Result<Vec<TransferRecord>, String> {
    Journal::open(path)?.recent()
}

#[cfg(test)]
mod pause_state_tests {
    use super::*;
    #[test]
    fn only_exact_active_job_controls_pause() {
        let state = NativeTransferState::default();
        assert!(state.set_paused(99, true).is_err());
        let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let mut row = journal.plan("source", "dest", 0).unwrap();
        let id = row.id;
        row.status = "copying".into();
        {
            let mut inner = state.0.lock().unwrap();
            inner.current = Some(row);
            inner.active = Some(ActiveTransfer {
                cancel: CancellationToken::default(),
                pause: PauseControl::default(),
            });
        }
        assert!(state.set_paused(id + 1, true).is_err());
        state.set_paused(id, true).unwrap();
        assert_eq!(
            state.snapshot().unwrap().unwrap().phase,
            Some(TransferPhase::PauseRequested)
        );
        state.set_paused(id, false).unwrap();
        assert_eq!(
            state.snapshot().unwrap().unwrap().phase,
            Some(TransferPhase::ResumeRequested)
        );
        state.cancel(id).unwrap();
        assert!(state.set_paused(id, true).is_err());
    }
}
