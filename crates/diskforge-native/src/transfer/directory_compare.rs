//! Native-only preparation and read-only comparison of two explicitly selected folders.
use super::directory_verify::{
    capture_manifest, safe_name, same_directory, verify_directory, DirectoryVerification,
    ManifestLimits,
};
use super::sync_preview::LocalSyncPreview;
use cap_std::fs::Dir;
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirectoryComparisonReport {
    pub entry_count: usize,
    pub file_count: usize,
    pub total_bytes: u64,
}

impl From<DirectoryVerification> for DirectoryComparisonReport {
    fn from(report: DirectoryVerification) -> Self {
        Self {
            entry_count: report.entry_count,
            file_count: report.file_count,
            total_bytes: report.total_bytes,
        }
    }
}

/// Lexical, conservative identity used only to refuse overlapping selections.
/// Do not canonicalize: that would follow links before validation.
fn selection_key(path: &Path) -> Result<Vec<String>, String> {
    if !path.is_absolute() {
        return Err("Choisissez un sous-dossier local.".into());
    }
    let mut parts = Vec::new();
    let mut has_name = false;
    for component in path.components() {
        match component {
            #[cfg(windows)]
            Component::Prefix(prefix) => {
                use std::path::Prefix;
                let letter = match prefix.kind() {
                    Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
                    _ => return Err("Lecteur local requis.".into()),
                };
                parts.push(format!("{}:", char::from(letter.to_ascii_uppercase())));
            }
            Component::RootDir => parts.push("/".into()),
            Component::Normal(name) => {
                let name = safe_name(name).map_err(|error| error.to_string())?;
                has_name = true;
                #[cfg(windows)]
                parts.push(name.to_ascii_lowercase());
                #[cfg(not(windows))]
                parts.push(name.to_owned());
            }
            _ => return Err("Chemin de sélection ambigu.".into()),
        }
    }
    if !has_name {
        return Err("Choisissez un sous-dossier, pas une racine de volume.".into());
    }
    Ok(parts)
}

fn open_selected(path: &Path) -> Result<Dir, String> {
    // Refuse ambiguous root components as well as unsafe children.
    selection_key(path)?;
    crate::volume::validate_local_folder(path)?;
    #[cfg(windows)]
    {
        // Same local NTFS + no-follow directory boundary as the existing transfer.
        super::windows::open_destination(path)
    }
    #[cfg(not(windows))]
    {
        diskforge_scanner::open_selected_root(path)
            .map_err(|kind| format!("Dossier refusé : {kind:?}."))
    }
}

fn require_same(opened: &Dir, path: &Path) -> Result<(), String> {
    let fresh = open_selected(path)?;
    if !same_directory(opened, &fresh).map_err(|error| error.to_string())? {
        return Err("Le dossier sélectionné a changé depuis la sélection.".into());
    }
    Ok(())
}

/// Check actual identities of ancestor directories too: aliases to the same
/// filesystem can make lexical overlap alone insufficient. No content read.
fn require_disjoint(
    reference: &Dir,
    reference_path: &Path,
    destination: &Dir,
    destination_path: &Path,
) -> Result<(), String> {
    for (other, selected) in [(reference, destination_path), (destination, reference_path)] {
        for ancestor in selected.ancestors().skip(1) {
            if !ancestor
                .components()
                .any(|c| matches!(c, Component::Normal(_)))
            {
                break;
            }
            #[cfg(windows)]
            let opened = open_selected(ancestor)?;
            // On Linux the selected path has already passed local mount
            // validation. An ancestor may itself be the (refused for content
            // selection) mount root; inspect only directory identity.
            #[cfg(not(windows))]
            let opened = diskforge_scanner::open_selected_root(ancestor)
                .map_err(|kind| format!("Parent non vérifiable : {kind:?}."))?;
            if same_directory(other, &opened).map_err(|error| error.to_string())? {
                return Err("Dossiers imbriqués (identité réelle).".into());
            }
        }
    }
    Ok(())
}

pub struct PreparedDirectoryComparison {
    reference_path: PathBuf,
    destination_path: PathBuf,
    reference: Dir,
    destination: Dir,
}

impl PreparedDirectoryComparison {
    /// Intended for the native confirmation dialog, not a persisted report.
    pub fn preview(&self) -> String {
        format!(
            "Comparer deux dossiers en lecture seule :\n\nRéférence :\n{}\n\nCible :\n{}\n\nFermez les applications qui utilisent ces dossiers. Les noms, types, dossiers vides, tailles et SHA-256 du flux principal sont comparés. Aucune copie, suppression ou modification n'est effectuée. Ni les ACL/flux secondaires ni le fonctionnement du logiciel ne sont validés. Limite de 10 minutes et 256 Gio par dossier, hors appel système bloqué.\n\nConfirmer la lecture ?",
            self.reference_path.display(),
            self.destination_path.display()
        )
    }

    pub fn sync_preview_text(&self) -> String {
        format!(
            "SyncForge : aperçu manuel, aucun transfert.\n\nSource :\n{}\n\nDestination :\n{}\n\nConfirmer la lecture exhaustive des noms, types, dossiers vides, tailles et SHA-256 du flux principal ? Les deux dossiers doivent rester inutilisés pendant la lecture. 256 Gio / 10 min par dossier, hors appel système bloqué. Aucun fichier copié, déplacé, supprimé ou écrasé ; ni plan exécutable ni preuve de restauration.",
            self.reference_path.display(), self.destination_path.display()
        )
    }

    #[cfg(windows)]
    pub fn schedule_text(&self, options: super::sync_schedule::ScheduleOptions) -> String {
        format!("SyncForge : une seule observation locale planifiée.\n\nSource :\n{}\n\nDestination :\n{}\n\nConfirmez ces dossiers exacts et une lecture différée après {} secondes actives d’attente. Plafond de lecture du contenu principal : {} Mio/s (pas un débit réseau). Pause/reprise seulement avant lecture ; expiration après 3 min même en pause. 20 000 entrées, 64 Mio et 60 secondes par dossier hors appel bloqué. Fermez les applications utilisant ces dossiers. Seules les métadonnées pseudonymisées d’une observation complète sont enregistrées localement. Aucun transfert, suppression, remplacement, tâche persistante, ni preuve de restauration.",self.reference_path.display(),self.destination_path.display(),options.delay_seconds(),options.rate_mib())
    }
    #[cfg(windows)]
    pub fn watch_text(&self) -> String {
        format!("SyncForge : surveiller temporairement deux dossiers locaux, pendant une fenêtre de 3 minutes ; le dernier rescan borné peut dépasser cette fenêtre et un appel système bloqué ne peut pas être interrompu.\n\nSource :\n{}\n\nDestination :\n{}\n\nLes notifications de changement déclenchent un rescan borné, avec réconciliation périodique même sans notification. Quatre observations maximum, chacune limitée à 20 000 entrées, 4 Gio et 15 secondes par dossier. Les métadonnées et empreintes pseudonymisées sont stockées dans l'index local ; aucun transfert, suppression, écrasement ou réseau. Arrêt à la fin de la session, à l'annulation ou en cas d'erreur. Confirmer ?",self.reference_path.display(),self.destination_path.display())
    }

    fn check_pair(&self) -> Result<(), String> {
        require_same(&self.reference, &self.reference_path)?;
        require_same(&self.destination, &self.destination_path)?;
        require_disjoint(
            &self.reference,
            &self.reference_path,
            &self.destination,
            &self.destination_path,
        )
    }
    fn capture_sync(
        &self,
        limits: ManifestLimits,
        cancel: &CancellationToken,
        history: Option<&Path>,
    ) -> Result<
        (
            super::directory_verify::DirectoryManifest,
            super::directory_verify::DirectoryManifest,
        ),
        String,
    > {
        if cancel.is_cancelled() {
            return Err("Observation annulée.".into());
        }
        self.check_pair()?;
        if let Some(db) = history {
            let db_key = selection_key(db)?;
            if db_key.starts_with(&selection_key(&self.reference_path)?)
                || db_key.starts_with(&selection_key(&self.destination_path)?)
            {
                return Err(
                    "Le dossier de données de l'application ne peut pas faire partie d'un index."
                        .into(),
                );
            }
            // Existing DB parents must not resolve inside either selected tree.
            // Reuse directory identity rather than relying solely on spelling.
            if let Some(parent) = db
                .parent()
                .and_then(|p| p.ancestors().find(|ancestor| ancestor.exists()))
            {
                let app_dir = open_selected(parent)?;
                require_disjoint(&self.reference, &self.reference_path, &app_dir, parent)?;
                require_disjoint(&self.destination, &self.destination_path, &app_dir, parent)?;
                if same_directory(&self.reference, &app_dir)
                    .map_err(|_| "Dossier non vérifiable.")?
                    || same_directory(&self.destination, &app_dir)
                        .map_err(|_| "Dossier non vérifiable.")?
                {
                    return Err("Le dossier de données de l'application est exclu.".into());
                }
            }
        }
        let source = capture_manifest(&self.reference, limits, cancel)
            .map_err(|error| format!("Source refusée : {error}"))?;
        let destination = capture_manifest(&self.destination, limits, cancel)
            .map_err(|error| format!("Destination refusée : {error}"))?;
        self.check_pair()?;
        if cancel.is_cancelled() {
            return Err("Observation annulée.".into());
        }
        Ok((source, destination))
    }

    fn pair_fingerprint(&self) -> Result<[u8; 32], String> {
        use super::{directory_verify::observation_identity, sync_versions::fingerprint};
        let a =
            observation_identity(&self.reference).map_err(|_| "Identité source indisponible.")?;
        let b = observation_identity(&self.destination)
            .map_err(|_| "Identité destination indisponible.")?;
        let source_key = selection_key(&self.reference_path)?.join("/");
        let destination_key = selection_key(&self.destination_path)?.join("/");
        Ok(fingerprint(&[
            b"diskforge-sync-pair-v1",
            &a,
            &b,
            source_key.as_bytes(),
            destination_key.as_bytes(),
        ]))
    }

    #[cfg(windows)]
    pub fn conflict_text(&self) -> String {
        format!("SyncForge : détecter les écarts et éditions concurrentes possibles à partir des états communs précédemment observés.\n\nSource :\n{}\n\nDestination :\n{}\n\nConfirmer une lecture native complète des noms, types, tailles et SHA-256 du flux principal, puis interrogation en lecture seule de l'index historique propre à cette paire. 20 000 entrées, 4 Gio, 60 secondes par dossier ; aucun historique créé, aucun transfert, suppression, remplacement ou résolution automatique. En l'absence de preuve commune, l'écart reste indéterminé.",self.reference_path.display(),self.destination_path.display())
    }

    fn preview_sync(
        &self,
        limits: ManifestLimits,
        cancel: &CancellationToken,
        history: Option<&Path>,
    ) -> Result<LocalSyncPreview, String> {
        let (source, destination) = self.capture_sync(limits, cancel, history)?;
        let mut report = LocalSyncPreview::from_manifests(&source, &destination);
        if let Some(db) = history {
            let pair = self.pair_fingerprint()?;
            report.history = Some(super::sync_versions::record(
                db,
                pair,
                &source,
                &destination,
                cancel,
            )?);
            // After commit, cancellation cannot undo a metadata observation.
            return Ok(report);
        }
        if cancel.is_cancelled() {
            return Err("Aperçu annulé.".into());
        }
        Ok(report)
    }

    fn conflicts(
        &self,
        db: &Path,
        cancel: &CancellationToken,
    ) -> Result<super::sync_conflicts::ConflictReport, String> {
        let limits = ManifestLimits {
            max_entries: 20_000,
            max_bytes: 4 * 1024 * 1024 * 1024,
            max_duration: std::time::Duration::from_secs(60),
            ..Default::default()
        };
        let (source, destination) = self.capture_sync(limits, cancel, Some(db))?;
        let pair = self.pair_fingerprint()?;
        let report = super::sync_conflicts::ConflictReport::analyze(
            db,
            pair,
            &source,
            &destination,
            cancel,
        )?;
        self.check_pair()?;
        if cancel.is_cancelled() {
            return Err("Analyse des conflits annulée.".into());
        }
        Ok(report)
    }

    fn execute(
        self,
        limits: ManifestLimits,
        cancel: &CancellationToken,
    ) -> Result<DirectoryComparisonReport, String> {
        if cancel.is_cancelled() {
            return Err("Vérification annulée.".into());
        }
        // Native dialog may have been open while paths changed. Reopen using
        // the same safe boundary and ensure the original handles still refer
        // to the selected directories before and after the observation.
        require_same(&self.reference, &self.reference_path)?;
        require_same(&self.destination, &self.destination_path)?;
        let expected = capture_manifest(&self.reference, limits, cancel)
            .map_err(|error| format!("Référence refusée : {error}"))?;
        let verified = verify_directory(&expected, &self.destination, limits, cancel)
            .map_err(|error| format!("Cible refusée : {error}"))?;
        require_same(&self.reference, &self.reference_path)?;
        require_same(&self.destination, &self.destination_path)?;
        if cancel.is_cancelled() {
            return Err("Vérification annulée.".into());
        }
        Ok(verified.into())
    }
}

/// SyncForge uses the same prepared boundary. Check ancestors before any dialog
/// confirming content reads; check again after confirmation and observation.
pub fn prepare_local_sync_preview(
    source: PathBuf,
    destination: PathBuf,
) -> Result<PreparedDirectoryComparison, String> {
    let plan = prepare_directory_comparison(source, destination)?;
    require_disjoint(
        &plan.reference,
        &plan.reference_path,
        &plan.destination,
        &plan.destination_path,
    )?;
    Ok(plan)
}

/// Call only after two explicit native folder selections. Preparation neither
/// enumerates children nor reads file contents. A native confirmation must
/// precede execution; an IPC renderer must never supply these paths.
pub fn prepare_directory_comparison(
    reference_path: PathBuf,
    destination_path: PathBuf,
) -> Result<PreparedDirectoryComparison, String> {
    let reference_key = selection_key(&reference_path)?;
    let destination_key = selection_key(&destination_path)?;
    if reference_key.starts_with(&destination_key) || destination_key.starts_with(&reference_key) {
        return Err("Choisissez deux dossiers distincts et non imbriqués.".into());
    }
    let reference = open_selected(&reference_path)?;
    let destination = open_selected(&destination_path)?;
    if same_directory(&reference, &destination).map_err(|error| error.to_string())? {
        return Err("La référence et la cible désignent le même dossier.".into());
    }
    Ok(PreparedDirectoryComparison {
        reference_path,
        destination_path,
        reference,
        destination,
    })
}

#[derive(Clone, Default)]
pub struct NativeDirectoryComparisonState(Arc<Mutex<Option<CancellationToken>>>);

impl NativeDirectoryComparisonState {
    /// Exclusive reservation includes the native selection/confirmation dialogs.
    pub fn begin(&self) -> Result<DirectoryComparisonPermit, String> {
        let mut active = self
            .0
            .lock()
            .map_err(|_| "État de vérification indisponible.")?;
        if active.is_some() {
            return Err("Une comparaison de dossiers est déjà en cours.".into());
        }
        let cancel = CancellationToken::default();
        *active = Some(cancel.clone());
        Ok(DirectoryComparisonPermit {
            state: self.clone(),
            cancel,
        })
    }

    pub fn cancel(&self) -> Result<(), String> {
        let active = self
            .0
            .lock()
            .map_err(|_| "État de vérification indisponible.")?;
        let token = active.as_ref().ok_or("Aucune comparaison active.")?;
        token.cancel();
        Ok(())
    }
}

pub struct DirectoryComparisonPermit {
    state: NativeDirectoryComparisonState,
    cancel: CancellationToken,
}
impl DirectoryComparisonPermit {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// The caller has displayed preview() and obtained native confirmation.
    pub fn execute(
        self,
        plan: PreparedDirectoryComparison,
    ) -> Result<DirectoryComparisonReport, String> {
        plan.execute(ManifestLimits::default(), &self.cancel)
    }
    /// Native confirmation explicitly allowed persistent local observations.
    pub fn record_sync(
        self,
        plan: PreparedDirectoryComparison,
        db: &Path,
    ) -> Result<LocalSyncPreview, String> {
        plan.preview_sync(ManifestLimits::default(), &self.cancel, Some(db))
    }
    /// One explicitly confirmed, finite watcher session. No background startup
    /// job, persistent path grant, synchronization or mutation of selected data.
    #[cfg(windows)]
    pub fn watch_sync(
        self,
        plan: PreparedDirectoryComparison,
        db: &Path,
    ) -> Result<super::sync_watch::WatchReport, String> {
        use super::sync_watch::{reconcile, windows::PairSignals, WatchLimits};
        if self.cancel.is_cancelled() {
            return Err("Surveillance annulée.".into());
        }
        plan.check_pair()?;
        let mut signals = PairSignals::open(&plan.reference_path, &plan.destination_path)?;
        plan.check_pair()?;
        let manifest_limits = ManifestLimits {
            max_entries: 20_000,
            max_bytes: 4 * 1024 * 1024 * 1024,
            max_duration: std::time::Duration::from_secs(15),
            ..Default::default()
        };
        Ok(reconcile(
            WatchLimits::default(),
            &self.cancel,
            |timeout| signals.wait(timeout),
            || {
                plan.preview_sync(manifest_limits, &self.cancel, Some(db))?
                    .history
                    .ok_or("Révision non confirmée.".into())
            },
        ))
    }
    pub fn schedule_sync(
        self,
        plan: PreparedDirectoryComparison,
        db: &Path,
        scheduler: super::sync_schedule::SchedulePermit,
        options: super::sync_schedule::ScheduleOptions,
    ) -> Result<super::sync_schedule::ScheduleReport, String> {
        use super::sync_schedule::{ScheduleReport, ScheduleResult};
        if let Some(status) = scheduler.wait(&self.cancel)? {
            return Ok(ScheduleReport {
                status,
                revision: None,
            });
        }
        let limits = ManifestLimits {
            max_entries: 20_000,
            max_bytes: 64 * 1024 * 1024,
            max_duration: std::time::Duration::from_secs(60),
            max_read_bytes_per_second: Some(options.rate_bytes()),
            ..Default::default()
        };
        let result = plan.preview_sync(limits, &self.cancel, Some(db));
        match result {
            Ok(report) => Ok(ScheduleReport {
                status: ScheduleResult::Observed,
                revision: Some(report.history.ok_or("Révision non confirmée.")?),
            }),
            Err(_) if self.cancel.is_cancelled() => Ok(ScheduleReport {
                status: ScheduleResult::Cancelled,
                revision: None,
            }),
            Err(error) => Err(error),
        }
    }

    /// Native-only explicit conflict observation; never creates or updates index.
    pub fn inspect_sync_conflicts(
        self,
        plan: PreparedDirectoryComparison,
        db: &Path,
    ) -> Result<super::sync_conflicts::ConflictReport, String> {
        plan.conflicts(db, &self.cancel)
    }
    /// Caller obtained native confirmation for this exact prepared pair.
    pub fn preview_sync(
        self,
        plan: PreparedDirectoryComparison,
    ) -> Result<LocalSyncPreview, String> {
        plan.preview_sync(ManifestLimits::default(), &self.cancel, None)
    }
}
impl Drop for DirectoryComparisonPermit {
    fn drop(&mut self) {
        if let Ok(mut active) = self.state.0.lock() {
            *active = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let uid = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root =
                std::env::temp_dir().join(format!("df-compare-{uid}-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            // The test alone canonicalizes its own synthetic root.
            Self(root.canonicalize().unwrap())
        }
        fn populate(&self) {
            fs::create_dir(self.0.join("empty")).unwrap();
            fs::write(self.0.join("fixture.bin"), b"abc").unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn native_selected_comparison_is_read_only_and_refuses_mismatch() {
        let reference = Fixture::new();
        let destination = Fixture::new();
        reference.populate();
        destination.populate();
        let state = NativeDirectoryComparisonState::default();
        let plan =
            prepare_directory_comparison(reference.0.clone(), destination.0.clone()).unwrap();
        assert!(plan.preview().contains("Aucune copie, suppression"));
        let report = state.begin().unwrap().execute(plan).unwrap();
        assert_eq!(
            report,
            DirectoryComparisonReport {
                entry_count: 2,
                file_count: 1,
                total_bytes: 3
            }
        );
        fs::write(destination.0.join("fixture.bin"), b"xyz").unwrap();
        let plan =
            prepare_directory_comparison(reference.0.clone(), destination.0.clone()).unwrap();
        assert!(state.begin().unwrap().execute(plan).is_err());
        assert_eq!(fs::read(reference.0.join("fixture.bin")).unwrap(), b"abc");
        assert_eq!(fs::read(destination.0.join("fixture.bin")).unwrap(), b"xyz");
        assert!(state.begin().is_ok());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn native_selection_rejects_same_nested_relative_and_root_paths() {
        let reference = Fixture::new();
        let nested = reference.0.join("nested");
        fs::create_dir(&nested).unwrap();
        assert!(prepare_directory_comparison(reference.0.clone(), reference.0.clone()).is_err());
        assert!(prepare_directory_comparison(reference.0.clone(), nested.clone()).is_err());
        assert!(prepare_directory_comparison(nested.clone(), reference.0.clone()).is_err());
        assert!(prepare_directory_comparison(PathBuf::from("relative"), nested.clone()).is_err());
        let root = reference.0.ancestors().last().unwrap().to_path_buf();
        assert!(prepare_directory_comparison(root, nested).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn native_selection_refuses_link_and_system_path() {
        let reference = Fixture::new();
        let destination = Fixture::new();
        let link = reference.0.join("link");
        std::os::unix::fs::symlink(&destination.0, &link).unwrap();
        assert!(prepare_directory_comparison(link, destination.0.clone()).is_err());
        assert!(
            prepare_directory_comparison(PathBuf::from("/etc"), destination.0.clone()).is_err()
        );
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn cancelled_or_dropped_selection_does_not_stick_and_missing_path_is_refused() {
        let reference = Fixture::new();
        let destination = Fixture::new();
        let state = NativeDirectoryComparisonState::default();
        let permit = state.begin().unwrap();
        assert!(state.begin().is_err());
        state.cancel().unwrap();
        assert!(permit.is_cancelled());
        let plan =
            prepare_directory_comparison(reference.0.clone(), destination.0.clone()).unwrap();
        assert!(permit.execute(plan).is_err());
        assert!(state.cancel().is_err());
        assert!(state.begin().is_ok());
        let plan =
            prepare_directory_comparison(reference.0.clone(), destination.0.clone()).unwrap();
        // Windows handles can deliberately prevent a rename; only assert the
        // revalidation path on Linux where an open directory can be renamed.
        #[cfg(target_os = "linux")]
        {
            let moved = destination.0.with_extension("moved-fixture");
            assert!(!moved.exists());
            fs::rename(&destination.0, &moved).unwrap();
            fs::create_dir(&destination.0).unwrap();
            assert!(state.begin().unwrap().execute(plan).is_err());
            // Move the fixture back without touching any non-fixture data.
            fs::remove_dir(&destination.0).unwrap();
            fs::rename(moved, &destination.0).unwrap();
        }
        #[cfg(windows)]
        drop(plan);
        assert!(
            prepare_directory_comparison(reference.0.join("missing"), destination.0.clone())
                .is_err()
        );
    }
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn bounded_reconciliation_uses_same_actual_manifest_and_index() {
        use super::super::sync_watch::{reconcile, WatchLimits, WatchStatus};
        use std::{cell::Cell, time::Duration};
        let src = Fixture::new();
        let dst = Fixture::new();
        let dbdir = Fixture::new();
        let db = dbdir.0.join("sync-versions.sqlite3");
        fs::write(src.0.join("a.txt"), b"first").unwrap();
        let plan = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        let cancel = CancellationToken::default();
        let writes = Cell::new(0);
        // Inject a dirty hint on Linux; the actual recapture, SQLite revision,
        // comparison and cancellation use the production implementation.
        let result = reconcile(
            WatchLimits {
                // Exercise three real SQLite captures, not a short wall-clock deadline.
                duration: WatchLimits::default().duration,
                periodic: Duration::from_millis(50),
                debounce: Duration::from_millis(5),
                max_observations: 3,
            },
            &cancel,
            |delay| match writes.get() {
                0 => {
                    fs::write(src.0.join("a.txt"), b"second").unwrap();
                    writes.set(1);
                    Ok(true)
                }
                1 => {
                    std::thread::sleep(delay);
                    Ok(false)
                }
                _ => Ok(false),
            },
            || {
                let result = plan
                    .preview_sync(ManifestLimits::default(), &cancel, Some(&db))?
                    .history
                    .unwrap();
                if result.revision == 3 {
                    cancel.cancel();
                }
                Ok(result)
            },
        );
        assert_eq!(result.status, WatchStatus::Cancelled);
        assert_eq!(result.observations, 3);
        assert!(result.notifications >= 1);
        let last = result.last_version.unwrap();
        assert_eq!(
            (last.revision, last.unchanged, last.history_count),
            (3, 1, 2)
        );
        assert_eq!(fs::read(src.0.join("a.txt")).unwrap(), b"second");
        assert!(fs::read_dir(&dst.0).unwrap().next().is_none());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn scheduled_observation_records_real_manifest_only_after_wait() {
        use super::super::sync_schedule::{NativeScheduleState, ScheduleOptions, ScheduleResult};
        use std::time::{Duration, Instant};
        let src = Fixture::new();
        let dst = Fixture::new();
        let data = Fixture::new();
        let db = data.0.join("sync-versions.sqlite3");
        fs::write(src.0.join("a.bin"), vec![5; 64 * 1024]).unwrap();
        let state = NativeDirectoryComparisonState::default();
        let scheduler = NativeScheduleState::default();
        let options = ScheduleOptions::test_option(Duration::from_millis(40));
        let permit = state.begin().unwrap();
        let prepared = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        let started = Instant::now();
        let scheduled = scheduler.begin(options).unwrap();
        let result = permit
            .schedule_sync(prepared, &db, scheduled, options)
            .unwrap();
        assert_eq!(result.status, ScheduleResult::Observed);
        assert!(
            started.elapsed() >= Duration::from_millis(80),
            "wait plus paced content block"
        );
        assert_eq!(result.revision.unwrap().revision, 1);
        assert_eq!(fs::read(src.0.join("a.bin")).unwrap(), vec![5; 64 * 1024]);
        assert!(fs::read_dir(&dst.0).unwrap().next().is_none());
        let before = fs::read(&db).unwrap();
        let permit = state.begin().unwrap();
        let prepared = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        let scheduled = scheduler.begin(options).unwrap();
        state.cancel().unwrap();
        let result = permit
            .schedule_sync(prepared, &db, scheduled, options)
            .unwrap();
        assert_eq!(result.status, ScheduleResult::Cancelled);
        assert_eq!(fs::read(&db).unwrap(), before);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn failed_reconciliation_preserves_last_confirmed_revision() {
        use super::super::sync_watch::{reconcile, WatchLimits, WatchStatus};
        use std::time::Duration;
        let src = Fixture::new();
        let dst = Fixture::new();
        let dbdir = Fixture::new();
        let db = dbdir.0.join("sync-versions.sqlite3");
        fs::write(src.0.join("a.txt"), b"safe").unwrap();
        let plan = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        let cancel = CancellationToken::default();
        let result = reconcile(
            WatchLimits {
                duration: Duration::from_secs(2),
                periodic: Duration::from_millis(20),
                debounce: Duration::from_millis(1),
                max_observations: 3,
            },
            &cancel,
            |_| {
                if !src.0.join("link").exists() {
                    std::os::unix::fs::symlink(&dst.0, src.0.join("link")).unwrap();
                }
                Ok(true)
            },
            || {
                Ok(plan
                    .preview_sync(ManifestLimits::default(), &cancel, Some(&db))?
                    .history
                    .unwrap())
            },
        );
        assert_eq!(result.status, WatchStatus::Unavailable);
        assert_eq!(result.observations, 1);
        assert_eq!(result.last_version.unwrap().revision, 1);
        fs::remove_file(src.0.join("link")).unwrap();
        assert_eq!(
            plan.preview_sync(ManifestLimits::default(), &cancel, Some(&db))
                .unwrap()
                .history
                .unwrap()
                .revision,
            2
        );
    }

    // The Windows watcher emits only dirty hints, not a path/event queue.
    // Model complete notification loss on actual filesystem fixtures: the
    // periodic reconciliation must discover both changes without any hint.
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn dfu018_periodic_rescan_recovers_lost_notifications_on_real_files() {
        use super::super::sync_versions::VersionSummary;
        use super::super::sync_watch::{reconcile, WatchLimits, WatchStatus};
        use std::{cell::Cell, time::Duration};

        let src = Fixture::new();
        let dst = Fixture::new();
        let data = Fixture::new();
        let db = data.0.join("sync-versions.sqlite3");
        let from = src.0.join("rename-from.txt");
        let renamed = src.0.join("rename-to.txt");
        let modified = src.0.join("modify.txt");
        fs::write(&from, b"rename-data").unwrap();
        fs::write(&modified, b"before-value").unwrap();
        fs::write(dst.0.join("unchanged.txt"), b"keep").unwrap();
        let plan = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        let cancel = CancellationToken::default();
        let changed = Cell::new(false);
        let observations = Cell::new(0);

        let result = reconcile(
            WatchLimits {
                duration: Duration::from_secs(8),
                periodic: Duration::from_millis(100),
                debounce: Duration::from_millis(20),
                max_observations: 3,
            },
            &cancel,
            |timeout| {
                if !changed.replace(true) {
                    assert_eq!(observations.get(), 1);
                    fs::write(&modified, b"latest-value").unwrap();
                    fs::rename(&from, &renamed).unwrap();
                }
                std::thread::sleep(timeout);
                // The input intentionally loses every notification. This is
                // not a claim that an actual OS notification queue overflowed.
                Ok(false)
            },
            || {
                let report = plan
                    .preview_sync(ManifestLimits::default(), &cancel, Some(&db))?
                    .history
                    .unwrap();
                observations.set(observations.get() + 1);
                match observations.get() {
                    1 => assert_eq!(
                        report,
                        VersionSummary {
                            revision: 1,
                            new_versions: 3,
                            unchanged: 0,
                            absent: 0,
                            history_count: 3
                        }
                    ),
                    2 => {
                        assert_eq!(
                            report,
                            VersionSummary {
                                revision: 2,
                                new_versions: 2,
                                unchanged: 1,
                                absent: 1,
                                history_count: 5
                            }
                        );
                        cancel.cancel();
                    }
                    _ => panic!("unexpected observation"),
                }
                Ok(report)
            },
        );

        assert!(changed.get());
        assert_eq!(result.status, WatchStatus::Cancelled);
        assert_eq!(result.observations, 2);
        assert_eq!(result.notifications, 0);
        assert_eq!(result.last_version.unwrap().revision, 2);
        assert_eq!(fs::read(&modified).unwrap(), b"latest-value");
        assert_eq!(fs::read(&renamed).unwrap(), b"rename-data");
        assert!(!from.exists());
        assert_eq!(fs::read(dst.0.join("unchanged.txt")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&dst.0).unwrap().count(), 1);
        drop(plan);
        println!("DFU018_PERIODIC_LOST_HINT_RECONCILIATION_PASS");
    }

    #[cfg(windows)]
    #[test]
    fn p14_014_windows_real_notifications_reconcile_same_size_modify_and_rename() {
        use super::super::sync_versions::VersionSummary;
        use super::super::sync_watch::{reconcile, windows::PairSignals, WatchLimits, WatchStatus};
        use std::{cell::Cell, time::Duration};

        let src = Fixture::new();
        let dst = Fixture::new();
        let data = Fixture::new();
        let db = data.0.join("sync-versions.sqlite3");
        let from = src.0.join("rename-from.txt");
        let renamed = src.0.join("rename-to.txt");
        let modified = src.0.join("modify.txt");
        fs::write(&from, b"rename-data").unwrap();
        fs::write(&modified, b"before-value").unwrap();
        fs::write(dst.0.join("unchanged.txt"), b"keep").unwrap();
        let plan = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        plan.check_pair().unwrap();
        let mut signals = PairSignals::open(&src.0, &dst.0).unwrap();
        plan.check_pair().unwrap();
        let cancel = CancellationToken::default();
        let mutated = Cell::new(false);
        let observations = Cell::new(0);
        let result = reconcile(
            WatchLimits {
                duration: Duration::from_secs(8),
                // Periodic fallback cannot trigger during this recipe.
                periodic: Duration::from_secs(30),
                debounce: Duration::from_millis(20),
                max_observations: 3,
            },
            &cancel,
            |timeout| {
                if !mutated.replace(true) {
                    assert_eq!(observations.get(), 1);
                    fs::write(&modified, b"latest-value").unwrap();
                    fs::rename(&from, &renamed).unwrap();
                }
                // Only real Win32 notifications can mark this observation dirty.
                signals.wait(timeout)
            },
            || {
                let report = plan
                    .preview_sync(ManifestLimits::default(), &cancel, Some(&db))?
                    .history
                    .unwrap();
                observations.set(observations.get() + 1);
                match observations.get() {
                    1 => assert_eq!(
                        report,
                        VersionSummary {
                            revision: 1,
                            new_versions: 3,
                            unchanged: 0,
                            absent: 0,
                            history_count: 3
                        }
                    ),
                    2 => {
                        assert_eq!(
                            report,
                            VersionSummary {
                                revision: 2,
                                new_versions: 2,
                                unchanged: 1,
                                absent: 1,
                                history_count: 5
                            }
                        );
                        cancel.cancel();
                    }
                    _ => panic!("unexpected observation"),
                }
                Ok(report)
            },
        );
        assert!(mutated.get());
        assert_eq!(result.status, WatchStatus::Cancelled);
        assert_eq!(result.observations, 2);
        assert!(result.notifications >= 1, "no actual Win32 notification");
        assert_eq!(result.last_version.unwrap().revision, 2);
        assert_eq!(fs::read(&modified).unwrap(), b"latest-value");
        assert_eq!(fs::read(&renamed).unwrap(), b"rename-data");
        assert!(!from.exists());
        assert_eq!(fs::read(dst.0.join("unchanged.txt")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&dst.0).unwrap().count(), 1);
        // Release native handles before fixture cleanup.
        drop(signals);
        drop(plan);
        println!("P14_014_WINDOWS_REAL_WATCH_RECONCILIATION_PASS");
    }

    #[cfg(windows)]
    #[test]
    fn windows_directory_notification_signals_actual_selected_fixture() {
        use super::super::sync_watch::windows::PairSignals;
        use std::time::{Duration, Instant};
        let src = Fixture::new();
        let dst = Fixture::new();
        let plan = prepare_local_sync_preview(src.0.clone(), dst.0.clone()).unwrap();
        plan.check_pair().unwrap();
        let mut signals = PairSignals::open(&src.0, &dst.0).unwrap();
        plan.check_pair().unwrap();
        fs::write(src.0.join("change.txt"), b"changed").unwrap();
        let start = Instant::now();
        let mut signalled = false;
        while start.elapsed() < Duration::from_secs(3) {
            if signals.wait(Duration::from_millis(100)).unwrap() {
                signalled = true;
                break;
            }
        }
        assert!(signalled, "Win32 did not signal the fixture change");
    }
}
