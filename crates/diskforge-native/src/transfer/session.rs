//! Native worker and explicit selection permit. No caller-supplied paths via IPC.
use super::{journal::Journal, *};
#[cfg(windows)]
use std::thread;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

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
}
impl PreparedTransfer {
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
    prepare_transfer_mode(source, dest, false)
}
/// Separate native-only mode for conserving conflicting versions. The chosen
/// filename is fixed before the confirmation and the common worker rechecks it.
pub fn prepare_distinct_transfer(
    source: PathBuf,
    dest: PathBuf,
) -> Result<PreparedTransfer, String> {
    prepare_transfer_mode(source, dest, true)
}
/// Single-file backup is the same distinct copy, but bounded by the
/// existing restoration limit before any native confirmation/publication.
pub fn prepare_sync_backup(source: PathBuf, dest: PathBuf) -> Result<PreparedTransfer, String> {
    let plan = prepare_distinct_transfer(source, dest)?;
    check_backup_size(plan.size)?;
    Ok(plan)
}
fn check_backup_size(size: u64) -> Result<(), String> {
    if size > super::reports::MAX_RESTORE_BYTES {
        Err(
            "Sauvegarde mono-fichier limitée à 1 Gio pour permettre une récupération vérifiée."
                .into(),
        )
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod backup_tests {
    use super::*;
    #[test]
    fn backup_size_limits_match_recovery() {
        assert!(check_backup_size(0).is_ok());
        assert!(check_backup_size(super::super::reports::MAX_RESTORE_BYTES).is_ok());
        assert!(check_backup_size(super::super::reports::MAX_RESTORE_BYTES + 1).is_err());
    }
}
fn prepare_transfer_mode(
    source: PathBuf,
    dest: PathBuf,
    distinct: bool,
) -> Result<PreparedTransfer, String> {
    #[cfg(windows)]
    {
        if !journal::safe_display_path(&source) || !journal::safe_display_path(&dest) {
            return Err("Chemin de confirmation ambigu ou non représentable.".into());
        }
        let file = windows::open_source(&source)?;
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
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        let available = windows::available(&dir, &dest)?;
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
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (source, dest, distinct);
        Err("Transfert natif V0.4 réservé à Windows NTFS local.".into())
    }
}

#[derive(Default)]
struct Inner {
    selecting: bool,
    active: Option<CancellationToken>,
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
        Ok(self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?
            .current
            .clone())
    }
    pub fn cancel(&self, id: u64) -> Result<(), String> {
        let inner = self
            .0
            .lock()
            .map_err(|_| "État du transfert indisponible.")?;
        if inner.current.as_ref().is_none_or(|r| r.id != id) {
            return Err("Identifiant de transfert inconnu.".into());
        }
        let token = inner.active.as_ref().ok_or("Aucun transfert actif.")?;
        token.cancel();
        Ok(())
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
    /// Call only after explicit native confirmation of the preview.
    pub fn start(
        mut self,
        mut plan: PreparedTransfer,
        journal_path: &Path,
    ) -> Result<TransferSnapshot, String> {
        #[cfg(not(windows))]
        {
            let _ = (&mut self, &mut plan, journal_path);
            return Err("Transfert natif non disponible sur ce système.".into());
        }
        #[cfg(windows)]
        {
            windows::revalidate_source(&plan.source, &plan.source_path, plan.size)?;
            let available = windows::available(&plan.destination, &plan.dest_path)?;
            journal::require_absent(&plan.destination, &plan.name)
                .map_err(|e| format!("Destination refusée : {e}"))?;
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
            let state = self.state.clone();
            let cancel_worker = cancel.clone();
            let mut inner = self
                .state
                .0
                .lock()
                .map_err(|_| "État du transfert indisponible.")?;
            inner.active = Some(cancel);
            inner.current = Some(active_record.clone());
            let job=thread::Builder::new().name("diskforge-transfer".into()).spawn(move|| {
                let worker_state=state.clone();let id=record.id;let fallback=record.clone();
                let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||journal::execute_with_publisher(&journal,record,&mut plan.source,&plan.destination,&plan.name,available,&cancel_worker,|p| {if let Ok(mut inner)=worker_state.0.lock(){if let Some(current)=inner.current.as_mut().filter(|r|r.id==id){current.copied_bytes=p.copied_bytes;}}},windows::publish)));
                let terminal=match result {Ok(Ok(record))=>record,other=>{let mut known=journal.get(id).unwrap_or(fallback);known.status="failed".into();known.error=Some(match other{Ok(Err(e))=>e,_=>"Transfert interrompu : résultat incertain, consulter le journal.".into()});known}};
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
