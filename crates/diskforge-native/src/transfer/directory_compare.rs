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

    fn preview_sync(
        self,
        limits: ManifestLimits,
        cancel: &CancellationToken,
        history: Option<&Path>,
    ) -> Result<LocalSyncPreview, String> {
        if cancel.is_cancelled() {
            return Err("Aperçu annulé.".into());
        }
        require_same(&self.reference, &self.reference_path)?;
        require_same(&self.destination, &self.destination_path)?;
        require_disjoint(
            &self.reference,
            &self.reference_path,
            &self.destination,
            &self.destination_path,
        )?;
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
        require_same(&self.reference, &self.reference_path)?;
        require_same(&self.destination, &self.destination_path)?;
        require_disjoint(
            &self.reference,
            &self.reference_path,
            &self.destination,
            &self.destination_path,
        )?;
        if cancel.is_cancelled() {
            return Err("Aperçu annulé.".into());
        }
        let mut report = LocalSyncPreview::from_manifests(&source, &destination);
        if let Some(db) = history {
            use super::{
                directory_verify::observation_identity,
                sync_versions::{fingerprint, record},
            };
            let a = observation_identity(&self.reference)
                .map_err(|_| "Identité source indisponible.")?;
            let b = observation_identity(&self.destination)
                .map_err(|_| "Identité destination indisponible.")?;
            let source_key = selection_key(&self.reference_path)?.join("/");
            let destination_key = selection_key(&self.destination_path)?.join("/");
            let pair = fingerprint(&[
                b"diskforge-sync-pair-v1",
                &a,
                &b,
                source_key.as_bytes(),
                destination_key.as_bytes(),
            ]);
            report.history = Some(record(db, pair, &source, &destination, cancel)?);
            // After commit, cancellation cannot undo a metadata observation.
            return Ok(report);
        }
        if cancel.is_cancelled() {
            return Err("Aperçu annulé.".into());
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
}
