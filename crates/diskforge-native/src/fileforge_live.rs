//! Runtime FileForge read-only navigation. The only root authority is a folder
//! chosen by the trusted native picker. Scan/duplicate selections supply only
//! navigation hints resolved from a current complete native report on the Rust side.
pub use crate::fileforge::association_policy::AssociationRefusal;
use crate::fileforge::association_policy::{evaluate, Observation};
use crate::{
    fileforge::NativeCatalog,
    fileforge_session::resume::{PaneSession, ResumeStore, SessionPreview, SessionRevision},
    visualization, FileFilters, NativeScanState,
};
use diskforge_domain::{
    fileforge::{
        EntryRef, FileCatalog, FileError, FileItem, Identifier, ListRequest, MAX_PAGE_ITEMS,
    },
    EntryKind,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnalysisOrigin {
    Treemap {
        scan_id: u64,
        block_index: usize,
    },
    FileResult {
        scan_id: u64,
        sort: String,
        page: usize,
        large_only: bool,
        filters: FileFilters,
        row_index: usize,
    },
    Duplicate {
        scan_id: u64,
        job_id: u64,
        group_index: usize,
        member_index: usize,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EntryReference {
    pub root_id: String,
    pub id: String,
}
impl EntryReference {
    pub(crate) fn domain(&self) -> Result<EntryRef, FileError> {
        EntryRef::new(&self.root_id, &self.id)
    }
}
impl From<&EntryRef> for EntryReference {
    fn from(entry: &EntryRef) -> Self {
        Self {
            root_id: entry.root_id.as_str().into(),
            id: entry.id.as_str().into(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageRequest {
    pub root_id: String,
    pub parent: Option<EntryReference>,
    pub offset: usize,
    pub limit: usize,
}
#[derive(Debug, Serialize)]
pub struct CatalogueEntry {
    pub entry_ref: EntryReference,
    pub display_path: String,
    pub kind: &'static str,
    pub size_bytes: Option<u64>,
    pub modified_unix_seconds: Option<i64>,
}
fn kind_label(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::File => "file",
        EntryKind::Directory => "directory",
        EntryKind::Symlink => "symlink",
        EntryKind::Unknown => "unknown",
    }
}
impl From<&FileItem> for CatalogueEntry {
    fn from(item: &FileItem) -> Self {
        Self {
            entry_ref: item.entry_ref().into(),
            display_path: item.display_path().into(),
            kind: kind_label(item.kind()),
            size_bytes: item.size_bytes(),
            modified_unix_seconds: item.modified_unix_seconds(),
        }
    }
}
#[derive(Debug, Serialize)]
pub struct CataloguePage {
    pub items: Vec<CatalogueEntry>,
    pub offset: usize,
    pub total: usize,
}
#[derive(Debug, Serialize)]
pub struct EntryMetadata {
    pub entry_ref: EntryReference,
    pub label: String,
    pub kind: &'static str,
    pub size_bytes: Option<u64>,
    pub modified_unix_seconds: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct Breadcrumb {
    pub label: String,
    pub entry_ref: Option<EntryReference>,
}
#[derive(Debug, Serialize)]
pub struct LiveSelection {
    pub root_id: String,
    pub initial_parent: Option<EntryReference>,
}
/// Candidate result for a fresh native selection. Newly observed references
/// and layout only; never the persisted fingerprints or paths.
#[derive(Debug, Serialize)]
pub struct LiveResumedSession {
    pub root_id: String,
    pub layout: crate::fileforge_session::SessionLayout,
    pub tabs: Vec<Option<EntryReference>>,
    pub right: Option<EntryReference>,
    pub tab_sessions: Vec<PaneSession<EntryReference>>,
    pub right_session: Option<PaneSession<EntryReference>>,
}
fn domain_pane(pane: &PaneSession<EntryReference>) -> Result<PaneSession<EntryRef>, String> {
    // Reject oversized renderer-shaped input before conversion or catalog access.
    if pane.history.is_empty()
        || pane.history.len() > diskforge_domain::fileforge::MAX_NAV_HISTORY
        || pane.cursor >= pane.history.len()
        || pane.favorites.len() > diskforge_domain::fileforge::MAX_BOOKMARKS
    {
        return Err("Session FileForge incohérente.".into());
    }
    Ok(PaneSession {
        history: pane
            .history
            .iter()
            .map(|reference| reference.as_ref().map(EntryReference::domain).transpose())
            .collect::<Result<_, _>>()
            .map_err(message)?,
        cursor: pane.cursor,
        favorites: pane
            .favorites
            .iter()
            .map(EntryReference::domain)
            .collect::<Result<_, _>>()
            .map_err(message)?,
    })
}
fn live_pane(pane: &PaneSession<EntryRef>) -> PaneSession<EntryReference> {
    PaneSession {
        history: pane
            .history
            .iter()
            .map(|reference| reference.as_ref().map(Into::into))
            .collect(),
        cursor: pane.cursor,
        favorites: pane.favorites.iter().map(Into::into).collect(),
    }
}
/// Native-only preview handle for one owner generation. The private Arc
/// identifies a single explicit preview, even when its persisted content is
/// unchanged. It cannot be serialized or reconstructed by a renderer.
#[derive(Clone, Debug)]
pub struct NativeResumePreview {
    preview: SessionPreview,
    witness: Arc<()>,
}
impl NativeResumePreview {
    pub fn summary(&self) -> &SessionPreview {
        &self.preview
    }
}
struct PendingResume {
    witness: Arc<()>,
    store: ResumeStore,
    app_dir: PathBuf,
    revision: SessionRevision,
}
#[derive(Default)]
struct Session {
    selecting: bool,
    catalog: Option<NativeCatalog>,
    pending_resume: Option<PendingResume>,
    #[cfg(windows)]
    txt_witness: Arc<()>,
}
#[derive(Clone, Default)]
pub struct NativeFileForgeState(Arc<Mutex<Session>>);

/// Private-to-Rust list of previously observed root-level TXT choices.
/// No renderer IDs, paths, serialization, or cloneable selection authority.
#[cfg(windows)]
pub struct NativeTxtChoices {
    session: Arc<Mutex<Session>>,
    witness: Arc<()>,
    candidates: Vec<crate::fileforge::TxtCandidate>,
}
#[cfg(windows)]
impl NativeTxtChoices {
    pub fn labels(&self) -> impl Iterator<Item = (&str, u64)> {
        self.candidates
            .iter()
            .map(|item| (item.label.as_str(), item.size))
    }
}
/// One explicit native choice; not a consent or permission to read/launch.
#[cfg(windows)]
pub struct NativeTxtSelection {
    session: Arc<Mutex<Session>>,
    witness: Arc<()>,
    candidate: crate::fileforge::TxtCandidate,
}
#[cfg(windows)]
impl NativeTxtSelection {
    pub(crate) fn entry(&self) -> &EntryRef {
        &self.candidate.entry
    }
}

fn message(error: FileError) -> String {
    // Don't expose raw OS errors, unselected names or paths.
    match error {
        FileError::AccessDenied => "Accès au dossier refusé.",
        FileError::OutsideRoot => "La référence ne correspond pas au dossier sélectionné.",
        FileError::NotFound | FileError::NotDirectory => "Entrée ou dossier indisponible.",
        FileError::InvalidId | FileError::InvalidPage | FileError::InvalidDisplay => {
            "Référence, nom ou pagination non pris en charge."
        }
        _ => "Dossier indisponible, modifié ou limite de navigation atteinte.",
    }
    .into()
}
impl NativeFileForgeState {
    fn lock(&self) -> Result<MutexGuard<'_, Session>, String> {
        self.0
            .lock()
            .map_err(|_| "Session FileForge indisponible.".into())
    }
    pub fn begin_selection(&self) -> Result<NativeSelectionPermit, String> {
        let mut session = self.lock()?;
        if session.selecting {
            return Err("Une sélection FileForge est déjà en cours.".into());
        }
        // A normal chooser is not a continuation of a saved-session preview,
        // even if it is cancelled or later selects the exact same root.
        session.pending_resume = None;
        #[cfg(windows)]
        {
            session.txt_witness = Arc::new(());
        }
        session.selecting = true;
        Ok(NativeSelectionPermit {
            state: self.clone(),
            committed: false,
        })
    }
    /// One explicit resume action consumes the exact preview from this
    /// owner, without accepting a store, app path, or document revision from
    /// the caller. A stale/foreign preview cannot start a picker.
    pub fn begin_resume_selection(
        &self,
        preview: &NativeResumePreview,
    ) -> Result<NativeResumeSelectionPermit, String> {
        let mut session = self.lock()?;
        if session.selecting || session.catalog.is_some() {
            return Err("Fermez la sélection FileForge avant la reprise.".into());
        }
        let pending = session
            .pending_resume
            .take()
            .filter(|pending| Arc::ptr_eq(&pending.witness, &preview.witness))
            .ok_or("Rechargez l’aperçu de la session FileForge.")?;
        #[cfg(windows)]
        {
            session.txt_witness = Arc::new(());
        }
        session.selecting = true;
        Ok(NativeResumeSelectionPermit {
            selection: NativeSelectionPermit {
                state: self.clone(),
                committed: false,
            },
            pending,
        })
    }
    pub(crate) fn with_catalog<T>(
        &self,
        id: &str,
        f: impl FnOnce(&NativeCatalog) -> Result<T, FileError>,
    ) -> Result<T, String> {
        let session = self.lock()?;
        if session.selecting {
            return Err("Sélection FileForge en cours.".into());
        }
        let catalog = session
            .catalog
            .as_ref()
            .filter(|catalog| catalog.root_id().as_str() == id)
            .ok_or("Sélection FileForge absente ou obsolète.")?;
        f(catalog).map_err(message)
    }
    pub fn list(&self, input: PageRequest) -> Result<CataloguePage, String> {
        let request = ListRequest::new(
            Identifier::new(&input.root_id).map_err(message)?,
            input
                .parent
                .as_ref()
                .map(EntryReference::domain)
                .transpose()
                .map_err(message)?,
            input.offset,
            input.limit,
        )
        .map_err(message)?;
        self.with_catalog(&input.root_id, |catalog| {
            let page = catalog.list(&request)?;
            Ok(CataloguePage {
                items: page.items.iter().map(Into::into).collect(),
                offset: page.offset,
                total: page.total,
            })
        })
    }
    /// Metadata-only preflight. No system association provider is enabled, no
    /// source bytes are read, and no result can authorize an external open.
    pub fn preflight_external_open(&self, reference: &EntryReference) -> AssociationRefusal {
        self.preflight_external_open_with(reference, || None)
    }

    fn preflight_external_open_with(
        &self,
        reference: &EntryReference,
        observe: impl FnOnce() -> Option<(Observation, Observation)>,
    ) -> AssociationRefusal {
        let Ok(entry) = reference.domain() else {
            return AssociationRefusal::EntryUnavailable;
        };
        self.with_catalog(&reference.root_id, |catalog| {
            let item = catalog.metadata(&entry)?;
            let plain_txt = Path::new(item.display_path())
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.rsplit_once('.'))
                .is_some_and(|(stem, ext)| {
                    !stem.is_empty() && !stem.contains('.') && ext.eq_ignore_ascii_case("txt")
                });
            if item.kind() != EntryKind::File || !plain_txt {
                return Ok(AssociationRefusal::UnsupportedEntry);
            }
            Ok(match observe() {
                Some((first, second)) => evaluate(&first, &second),
                None => AssociationRefusal::UnavailableOrUncertain,
            })
        })
        .unwrap_or(AssociationRefusal::EntryUnavailable)
    }

    /// Native-only snapshot. A new attempt revokes older choices, including
    /// on failure. Never call this from IPC or a renderer-driven callback.
    #[cfg(windows)]
    pub fn observed_txt_choices(&self) -> Result<NativeTxtChoices, String> {
        let mut session = self.lock()?;
        session.txt_witness = Arc::new(());
        if session.selecting {
            return Err("Sélection FileForge en cours.".into());
        }
        let catalog = session
            .catalog
            .as_ref()
            .ok_or("Sélection FileForge absente ou obsolète.")?;
        let candidates = catalog.observed_txt_choices().map_err(message)?;
        Ok(NativeTxtChoices {
            session: self.0.clone(),
            witness: session.txt_witness.clone(),
            candidates,
        })
    }

    /// The entire snapshot is consumed even if the native choice is invalid.
    #[cfg(windows)]
    pub fn select_observed_txt(
        &self,
        choices: NativeTxtChoices,
        index: usize,
    ) -> Result<NativeTxtSelection, String> {
        let selection = NativeTxtSelection {
            session: choices.session,
            witness: choices.witness,
            candidate: choices
                .candidates
                .into_iter()
                .nth(index)
                .ok_or("Choix TXT indisponible.")?,
        };
        self.with_txt_selection(&selection, |_| Ok(()))?;
        Ok(selection)
    }

    /// Check the exact native session and previously observed file identity
    /// under the session lock, then hold the catalogue for the operation.
    /// No lock is kept by the caller while a native dialog is displayed.
    #[cfg(windows)]
    pub(crate) fn with_txt_selection<T>(
        &self,
        selection: &NativeTxtSelection,
        f: impl FnOnce(&NativeCatalog) -> Result<T, FileError>,
    ) -> Result<T, String> {
        if !Arc::ptr_eq(&self.0, &selection.session) {
            return Err("Sélection FileForge absente ou obsolète.".into());
        }
        let session = self.lock()?;
        if session.selecting || !Arc::ptr_eq(&session.txt_witness, &selection.witness) {
            return Err("Sélection FileForge absente ou obsolète.".into());
        }
        let catalog = session
            .catalog
            .as_ref()
            .filter(|catalog| catalog.root_id() == &selection.entry().root_id)
            .ok_or("Sélection FileForge absente ou obsolète.")?;
        catalog
            .validate_txt_candidate(&selection.candidate)
            .map_err(message)?;
        f(catalog).map_err(message)
    }

    /// Native owner-thread identity predicate, no selection or read authority.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn txt_owner_window_current(handle: usize) -> bool {
        crate::fileforge::edits::owner_thread_is_current(handle)
    }

    /// Native-only neutral invitation, no source or catalogue input.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn invite_txt_choice_on_owner_thread(handle: usize) -> bool {
        crate::fileforge::edits::invite_txt_choice_on_owner_thread(handle)
    }

    /// Native-only private menu; must consume this same snapshot afterward.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn pick_txt_index_on_owner_thread(
        handle: usize,
        choices: &NativeTxtChoices,
    ) -> Option<usize> {
        crate::fileforge::edits::pick_txt_index_on_owner_thread(handle, choices)
    }

    /// Internal desktop bridge. The input is consumed; a serde EntryReference
    /// is insufficient. The compiled native gate still returns only refusal.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn confirm_txt_source_on_owner_thread(
        &self,
        selection: NativeTxtSelection,
        current_owner: impl Fn() -> Option<(usize, u64)>,
    ) -> &'static str {
        crate::fileforge::edits::run_from_desktop(self, selection, current_owner)
    }
    pub fn inspect(&self, reference: EntryReference) -> Result<EntryMetadata, String> {
        let entry = reference.domain().map_err(message)?;
        self.with_catalog(&reference.root_id, |catalog| {
            let item = catalog.metadata(&entry)?;
            let label = Path::new(item.display_path())
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or(FileError::InvalidDisplay)?
                .to_owned();
            Ok(EntryMetadata {
                entry_ref: reference.clone(),
                label,
                kind: kind_label(item.kind()),
                size_bytes: item.size_bytes(),
                modified_unix_seconds: item.modified_unix_seconds(),
            })
        })
    }
    pub fn breadcrumb(
        &self,
        root_id: String,
        parent: Option<EntryReference>,
    ) -> Result<Vec<Breadcrumb>, String> {
        let domain = parent
            .as_ref()
            .map(EntryReference::domain)
            .transpose()
            .map_err(message)?;
        self.with_catalog(&root_id, |catalog| {
            Ok(catalog
                .breadcrumb(domain.as_ref())?
                .into_iter()
                .map(|(label, entry)| Breadcrumb {
                    label,
                    entry_ref: entry.as_ref().map(Into::into),
                })
                .collect())
        })
    }
    /// Compatibility for older native fixtures only; the full session entry
    /// point below is the only production persistence candidate.
    #[cfg(test)]
    pub(crate) fn save_resume_session(
        &self,
        store: &crate::fileforge_session::resume::ResumeStore,
        app_dir: &Path,
        root_id: &str,
        layout: crate::fileforge_session::SessionLayout,
        tabs: &[Option<EntryReference>],
        right: Option<EntryReference>,
    ) -> Result<(), String> {
        layout.validate()?;
        if tabs.len() != layout.tabs.len() {
            return Err("Session FileForge incohérente.".into());
        }
        let tabs = tabs
            .iter()
            .map(|reference| reference.as_ref().map(EntryReference::domain).transpose())
            .collect::<Result<Vec<_>, _>>()
            .map_err(message)?;
        let right = right
            .as_ref()
            .map(EntryReference::domain)
            .transpose()
            .map_err(message)?;
        self.with_catalog(root_id, |catalog| {
            Ok(store.save_selected(app_dir, catalog, layout, &tabs, right))
        })?
    }
    /// The future trusted native chooser can preview/clear structural state only
    /// when the previous root is closed and no picker is in progress. This
    /// lock also excludes a concurrent selection while the store is read.
    pub fn preview_workspace_session(
        &self,
        store: &ResumeStore,
        app_dir: &Path,
    ) -> Result<Option<NativeResumePreview>, String> {
        let mut session = self.lock()?;
        if session.selecting || session.catalog.is_some() {
            return Err("Fermez la sélection FileForge avant la reprise.".into());
        }
        session.pending_resume = None;
        let Some(preview) = store.preview_workspace(app_dir)? else {
            return Ok(None);
        };
        let witness = Arc::new(());
        session.pending_resume = Some(PendingResume {
            witness: witness.clone(),
            store: store.clone(),
            app_dir: app_dir.to_path_buf(),
            revision: preview.revision.clone(),
        });
        Ok(Some(NativeResumePreview { preview, witness }))
    }
    /// One explicitly requested native interaction, shared by the dormant
    /// desktop adapter and fixtures. Neither callback is a renderer-provided
    /// path/approval: the desktop adapter supplies its trusted native dialogs.
    /// No picker runs unless the native summary was accepted.
    pub fn resume_with_confirmation(
        &self,
        store: &ResumeStore,
        app_dir: &Path,
        confirm: impl FnOnce(&SessionPreview) -> bool,
        choose: impl FnOnce() -> Result<Option<PathBuf>, String>,
    ) -> Result<Option<LiveResumedSession>, String> {
        let Some(preview) = self.preview_workspace_session(store, app_dir)? else {
            return Ok(None);
        };
        let permit = self.begin_resume_selection(&preview)?;
        if !confirm(preview.summary()) {
            return Ok(None);
        }
        let Some(selected) = choose()? else {
            return Ok(None);
        };
        permit.finish_resume(&selected).map(Some)
    }

    pub fn clear_workspace_session(
        &self,
        store: &ResumeStore,
        app_dir: &Path,
    ) -> Result<(), String> {
        let mut session = self.lock()?;
        if session.selecting || session.catalog.is_some() {
            return Err("Fermez la sélection FileForge avant d’effacer la session.".into());
        }
        session.pending_resume = None;
        store.clear(app_dir)
    }
    /// Persist full pane snapshots from this exact selected root only. No path,
    /// saved root ID, history authority or operation request is accepted.
    pub fn save_workspace_session(
        &self,
        store: &ResumeStore,
        app_dir: &Path,
        root_id: &str,
        layout: crate::fileforge_session::SessionLayout,
        tabs: &[PaneSession<EntryReference>],
        right: Option<PaneSession<EntryReference>>,
    ) -> Result<(), String> {
        layout.validate()?;
        if tabs.len() != layout.tabs.len() || right.is_some() != layout.right_mode.is_some() {
            return Err("Session FileForge incohérente.".into());
        }
        let tabs = tabs
            .iter()
            .map(domain_pane)
            .collect::<Result<Vec<_>, _>>()?;
        let right = right.as_ref().map(domain_pane).transpose()?;
        self.with_catalog(root_id, |catalog| {
            Ok(store.save_workspace(app_dir, catalog, layout, &tabs, right))
        })?
    }
    pub fn close(&self, root_id: String) -> Result<(), String> {
        let mut session = self.lock()?;
        if session.selecting
            || !session
                .catalog
                .as_ref()
                .is_some_and(|c| c.root_id().as_str() == root_id)
        {
            return Err("Sélection FileForge absente ou obsolète.".into());
        }
        session.catalog = None;
        session.pending_resume = None;
        #[cfg(windows)]
        {
            session.txt_witness = Arc::new(());
        }
        Ok(())
    }
}
impl NativeFileForgeState {
    /// Hold the selected catalog while a metadata-only service checks its
    /// existing root binding. This path remains Rust-side and never grants
    /// permission to read file contents or create a new scan.
    pub(crate) fn with_validated_root<T>(
        &self,
        id: &str,
        callback: impl FnOnce(&Path) -> Result<T, String>,
    ) -> Result<T, String> {
        self.with_catalog(id, |catalog| {
            let path = catalog.checked_root_path()?;
            Ok(callback(path))
        })?
    }
}
pub struct NativeSelectionPermit {
    state: NativeFileForgeState,
    committed: bool,
}
/// Only the dedicated resume chooser can commit a persisted session. Dropping
/// this permit (cancellation or refusal) releases the selection, but never
/// re-arms a consumed preview or changes persisted state.
pub struct NativeResumeSelectionPermit {
    selection: NativeSelectionPermit,
    pending: PendingResume,
}
impl NativeResumeSelectionPermit {
    /// The caller must pass the independent native chooser result, never a
    /// persisted or renderer path. The candidate desktop entry point is gated.
    /// A closed root is mandatory; commit only after every location reconciles.
    pub fn finish_resume(mut self, selected_root: &Path) -> Result<LiveResumedSession, String> {
        {
            let session = self.selection.state.lock()?;
            if !session.selecting || session.catalog.is_some() {
                return Err("Fermez la sélection FileForge avant la reprise.".into());
            }
        }
        let catalog = NativeCatalog::from_selected_root(selected_root).map_err(message)?;
        let resumed = self
            .pending
            .store
            .restore_workspace(&self.pending.app_dir, catalog, &self.pending.revision)?
            .ok_or("Aucune session FileForge enregistrée.")?;
        let output = LiveResumedSession {
            root_id: resumed.catalog.root_id().as_str().into(),
            layout: resumed.layout,
            tabs: resumed
                .tabs
                .iter()
                .map(|r| r.as_ref().map(Into::into))
                .collect(),
            right: resumed.right.as_ref().map(Into::into),
            tab_sessions: resumed.tab_sessions.iter().map(live_pane).collect(),
            right_session: resumed.right_session.as_ref().map(live_pane),
        };
        let mut session = self.selection.state.lock()?;
        if !session.selecting || session.catalog.is_some() {
            return Err("Sélection expirée ou déjà ouverte.".into());
        }
        session.catalog = Some(resumed.catalog);
        session.selecting = false;
        self.selection.committed = true;
        Ok(output)
    }
}
impl NativeSelectionPermit {
    /// Pass only a path returned by the native chooser. An observed result is
    /// checked again *after* chooser returns; it cannot choose the root itself.
    pub fn finish(
        mut self,
        selected_root: &Path,
        origin: Option<AnalysisOrigin>,
        scans: &NativeScanState,
    ) -> Result<LiveSelection, String> {
        let resolved = origin
            .as_ref()
            .map(|hint| resolve_origin(scans, hint))
            .transpose()?;
        if resolved.as_ref().is_some_and(|r| selected_root != r.root) {
            return Err("Sélectionnez exactement la racine du scan natif actuel.".into());
        }
        let catalog = NativeCatalog::from_selected_root(selected_root).map_err(message)?;
        let parent = match &resolved {
            Some(target) => resolve_in_catalog(&catalog, selected_root, target).map_err(message)?,
            None => {
                catalog
                    .list(
                        &ListRequest::new(catalog.root_id().clone(), None, 0, 1)
                            .map_err(message)?,
                    )
                    .map_err(message)?;
                None
            }
        };
        // Reconfirm the report has not changed during inspection.
        if let Some(hint) = &origin {
            if Some(resolve_origin(scans, hint)?) != resolved {
                return Err("Analyse devenue obsolète.".into());
            }
        }
        let output = LiveSelection {
            root_id: catalog.root_id().as_str().into(),
            initial_parent: parent.as_ref().map(Into::into),
        };
        let mut session = self.state.lock()?;
        if !session.selecting {
            return Err("Sélection expirée.".into());
        }
        session.catalog = Some(catalog);
        session.selecting = false;
        self.committed = true;
        Ok(output)
    }
}
impl Drop for NativeSelectionPermit {
    fn drop(&mut self) {
        if !self.committed {
            if let Ok(mut session) = self.state.lock() {
                session.selecting = false;
            }
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ResolvedOrigin {
    root: PathBuf,
    target_name: PathBuf,
    file: bool,
}
// Backend-owned lookups only: no renderer path field. Every index is bound
// to the same complete, uncached native scan; duplicate jobs must also match.
fn resolve_origin(
    scans: &NativeScanState,
    hint: &AnalysisOrigin,
) -> Result<ResolvedOrigin, String> {
    let mut inner = scans.lock()?;
    inner.refresh();
    let scan_id = match hint {
        AnalysisOrigin::Treemap { scan_id, .. }
        | AnalysisOrigin::FileResult { scan_id, .. }
        | AnalysisOrigin::Duplicate { scan_id, .. } => *scan_id,
    };
    if inner.selecting || inner.active.is_some() {
        return Err("Analyse devenue obsolète.".into());
    }
    let report = inner
        .latest
        .as_ref()
        .filter(|s| s.scan_id == scan_id && s.status == "completed" && s.complete && !s.cached)
        .ok_or("Un scan natif complet et actuel est requis.")?;
    let (observed, file) = match hint {
        AnalysisOrigin::Treemap { block_index, .. } => (
            report
                .visualization
                .as_ref()
                .and_then(|v| v.folders.get(*block_index))
                .and_then(|b| b.path.clone())
                .ok_or("Bloc de dossier indisponible.")?,
            false,
        ),
        AnalysisOrigin::FileResult {
            sort,
            page,
            large_only,
            filters,
            row_index,
            ..
        } => (
            visualization::page_files(
                scan_id,
                &inner.index.files,
                sort,
                *page,
                *large_only,
                filters,
            )?
            .files
            .get(*row_index)
            .map(|file| file.path.clone())
            .ok_or("Résultat indisponible.")?,
            true,
        ),
        AnalysisOrigin::Duplicate {
            job_id,
            group_index,
            member_index,
            ..
        } => (
            inner
                .duplicate_result
                .as_ref()
                .filter(|(id, source_scan, _)| id == job_id && *source_scan == scan_id)
                .and_then(|(_, _, result)| result.as_ref().ok())
                .filter(|result| result.complete)
                .and_then(|result| result.groups.get(*group_index))
                .and_then(|group| group.paths.get(*member_index))
                .cloned()
                .ok_or("Résultat de doublons incomplet ou indisponible.")?,
            true,
        ),
    };
    Ok(ResolvedOrigin {
        root: PathBuf::from(&report.root),
        target_name: PathBuf::from(observed),
        file,
    })
}
fn find_observed(
    catalog: &NativeCatalog,
    parent: Option<EntryRef>,
    name: &str,
) -> Result<FileItem, FileError> {
    let mut offset = 0;
    loop {
        let page = catalog.list(&ListRequest::new(
            catalog.root_id().clone(),
            parent.clone(),
            offset,
            MAX_PAGE_ITEMS,
        )?)?;
        for entry in &page.items {
            if Path::new(entry.display_path())
                .file_name()
                .and_then(|n| n.to_str())
                == Some(name)
            {
                return catalog.metadata(entry.entry_ref());
            }
        }
        offset += page.items.len();
        if offset >= page.total || page.items.is_empty() {
            return Err(FileError::NotFound);
        }
    }
}
fn resolve_in_catalog(
    catalog: &NativeCatalog,
    root: &Path,
    target: &ResolvedOrigin,
) -> Result<Option<EntryRef>, FileError> {
    let suffix = target
        .target_name
        .strip_prefix(root)
        .map_err(|_| FileError::OutsideRoot)?;
    let names = suffix
        .components()
        .map(|component| match component {
            Component::Normal(name) => name.to_str().ok_or(FileError::InvalidDisplay),
            _ => Err(FileError::OutsideRoot),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() > 64 || (target.file && names.is_empty()) {
        return Err(FileError::OutsideRoot);
    }
    let mut parent = None;
    for (index, name) in names.iter().enumerate() {
        let entry = find_observed(catalog, parent.clone(), name)?;
        if target.file && index + 1 == names.len() {
            if entry.kind() != EntryKind::File {
                return Err(FileError::NotFound);
            }
        } else {
            if entry.kind() != EntryKind::Directory {
                return Err(FileError::NotDirectory);
            }
            parent = Some(entry.entry_ref().clone());
        }
    }
    // Never open a file; merely list its revalidated parent.
    catalog.list(&ListRequest::new(
        catalog.root_id().clone(),
        parent.clone(),
        0,
        1,
    )?)?;
    Ok(parent)
}

impl NativeFileForgeState {
    /// Confirm only a plan prepared inside the current chosen catalog. The
    /// caller is the native dialog, never a renderer-supplied confirmation.
    pub fn edit(
        &self,
        scans: &NativeScanState,
        request: crate::fileforge_edits::NativeEditRequest,
        confirm: impl FnOnce(&crate::fileforge_edits::EditPreview) -> bool,
    ) -> Result<crate::fileforge_edits::NativeEditResult, String> {
        let name = request.validated_name()?;
        #[cfg(not(windows))]
        {
            let _ = (name, scans, confirm);
            return Err("Création et renommage natifs réservés à Windows NTFS local.".into());
        }
        #[cfg(windows)]
        {
            use crate::fileforge_edits::NativeEditResult;
            // Reuse the catalog reservation: no other root can replace this
            // selection or expose stale observations while confirmation waits.
            let permit = self.begin_selection()?;
            let root_id = request.root_id().to_owned();
            let plan = {
                let session = self.lock()?;
                let catalog = session
                    .catalog
                    .as_ref()
                    .filter(|c| c.root_id().as_str() == root_id)
                    .ok_or("Sélection FileForge absente ou obsolète.")?;
                catalog.prepare_edit(&request, &name)?
            };
            if !confirm(plan.preview()) {
                return Ok(NativeEditResult {
                    root_id,
                    status: "cancelled",
                    selection_revoked: false,
                    invalidated_analysis: Default::default(),
                    message: "Action annulée avant toute écriture.",
                });
            }
            let mut session = self.lock()?;
            let catalog = session
                .catalog
                .as_ref()
                .filter(|c| c.root_id().as_str() == root_id)
                .ok_or("Sélection FileForge absente ou obsolète.")?;
            // Catalog -> scan lock order, also used by the search projection.
            // Revalidate the exact prepared plan AFTER both locks are held.
            // Invalidate shared memory before the effect, even when the
            // kernel attempt is refused or publication cannot be confirmed.
            let (success, invalidated_analysis) =
                scans.with_fileforge_edit(|| plan.revalidate(catalog), || plan.apply().is_ok())?;
            // After any attempted kernel mutation, invalidate the entire
            // catalog, including when publication cannot be verified.
            session.catalog = None;
            drop(session);
            drop(permit);
            Ok(NativeEditResult {
                root_id,
                status: if success { "applied" } else { "uncertain" },
                selection_revoked: true,
                invalidated_analysis,
                message: if success {
                    "Action vérifiée. Sélectionnez de nouveau la racine. Si une analyse était chargée, relancez-la explicitement."
                } else {
                    "Résultat non confirmé ou action refusée. Resélectionnez la racine et vérifiez les noms ; aucun second essai automatique. Relancez explicitement une analyse si nécessaire."
                },
            })
        }
    }
}

#[cfg(test)]
mod association_preflight_tests {
    use super::*;
    use crate::fileforge::association_policy::{ObservedString, Presence};
    use std::{
        cell::Cell,
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["note.txt", "other.bin"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn metadata_preflight_refuses_stale_or_unsupported_before_observation() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("df-metadata-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let fixture = Fixture(path);
        for name in ["note.txt", "other.bin"] {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(fixture.0.join(name))
                .unwrap();
        }
        let scans = NativeScanState::default();
        let state = NativeFileForgeState::default();
        let select = || {
            state
                .begin_selection()
                .unwrap()
                .finish(&fixture.0, None, &scans)
                .unwrap()
        };
        let refs = |root_id: String| {
            state
                .list(PageRequest {
                    root_id,
                    parent: None,
                    offset: 0,
                    limit: 10,
                })
                .unwrap()
                .items
        };
        let previous = refs(select().root_id);
        let current = refs(select().root_id);
        let old = &previous
            .iter()
            .find(|row| row.display_path.ends_with("note.txt"))
            .unwrap()
            .entry_ref;
        let entry = &current
            .iter()
            .find(|row| row.display_path.ends_with("note.txt"))
            .unwrap()
            .entry_ref;
        let unsupported = &current
            .iter()
            .find(|row| row.display_path.ends_with("other.bin"))
            .unwrap()
            .entry_ref;
        let calls = Cell::new(0);
        let fake = || {
            calls.set(calls.get() + 1);
            let value = || Observation {
                executable: ObservedString::Value(r"C:\Fixture\reader.exe".into()),
                command: ObservedString::Value(r#""C:\Fixture\reader.exe" "%1""#.into()),
                indirect: [Presence::Present; 7],
            };
            Some((value(), value()))
        };
        assert_eq!(
            state.preflight_external_open_with(old, fake),
            AssociationRefusal::EntryUnavailable
        );
        assert_eq!(
            state.preflight_external_open_with(unsupported, fake),
            AssociationRefusal::UnsupportedEntry
        );
        let unknown = EntryReference {
            root_id: entry.root_id.clone(),
            id: "entry-999999".into(),
        };
        assert_eq!(
            state.preflight_external_open_with(&unknown, fake),
            AssociationRefusal::EntryUnavailable
        );
        assert_eq!(calls.get(), 0);
        assert_eq!(
            state.preflight_external_open(entry),
            AssociationRefusal::UnavailableOrUncertain
        );
        assert_eq!(
            state.preflight_external_open_with(entry, fake),
            AssociationRefusal::Delegated
        );
        assert_eq!(calls.get(), 1);
        fs::remove_file(fixture.0.join("note.txt")).unwrap();
        assert_eq!(
            state.preflight_external_open_with(entry, fake),
            AssociationRefusal::EntryUnavailable
        );
        assert_eq!(calls.get(), 1);
    }
}

#[cfg(all(windows, test))]
mod native_txt_choices_tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "df-native-txt-choice-{}-{nonce}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn observe(&self, state: &NativeFileForgeState) -> String {
            let id = state
                .begin_selection()
                .unwrap()
                .finish(&self.0, None, &NativeScanState::default())
                .unwrap()
                .root_id;
            state
                .list(PageRequest {
                    root_id: id.clone(),
                    parent: None,
                    offset: 0,
                    limit: 50,
                })
                .unwrap();
            id
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            // Remove only names this fixture creates; never recurse.
            for name in [
                "alpha.txt",
                "beta.TXT",
                "other.bin",
                "double.name.txt",
                "oversize.txt",
                "unobserved.txt",
                "linked.txt",
                "alias.txt",
                "old.txt",
                "second.txt",
            ] {
                let _ = fs::remove_file(self.0.join(name));
            }
            for index in 0..65 {
                let _ = fs::remove_file(self.0.join(format!("note-{index}.txt")));
            }
            let _ = fs::remove_file(self.0.join("nested").join("secret.txt"));
            let _ = fs::remove_dir(self.0.join("nested"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    fn two_files(fixture: &Fixture) {
        fs::write(fixture.0.join("alpha.txt"), b"fixture").unwrap();
        fs::write(fixture.0.join("beta.TXT"), b"text").unwrap();
        fs::write(fixture.0.join("other.bin"), b"text").unwrap();
        fs::write(fixture.0.join("double.name.txt"), b"text").unwrap();
        fs::create_dir(fixture.0.join("nested")).unwrap();
        fs::write(fixture.0.join("nested").join("secret.txt"), b"text").unwrap();
    }

    #[test]
    fn p11_013_native_txt_choices_are_observed_bounded_and_one_shot() {
        let fixture = Fixture::new();
        two_files(&fixture);
        let state = NativeFileForgeState::default();
        state
            .begin_selection()
            .unwrap()
            .finish(&fixture.0, None, &NativeScanState::default())
            .unwrap();
        // finish() has already observed the initial root page.
        assert_eq!(state.observed_txt_choices().unwrap().labels().count(), 2);
        fs::write(fixture.0.join("unobserved.txt"), b"new").unwrap();
        // A newly created file must not be added by this snapshot.
        assert_eq!(state.observed_txt_choices().unwrap().labels().count(), 2);
        // Both metadata-only candidates and refusals use already observed
        // entries. The nested TXT is deliberately observed but not offered.
        fs::write(fixture.0.join("oversize.txt"), vec![b'x'; 256 * 1024 + 1]).unwrap();
        fs::write(fixture.0.join("linked.txt"), b"x").unwrap();
        fs::hard_link(fixture.0.join("linked.txt"), fixture.0.join("alias.txt")).unwrap();
        let root = fixture.observe(&state);
        let nested = state
            .list(PageRequest {
                root_id: root.clone(),
                parent: None,
                offset: 0,
                limit: 50,
            })
            .unwrap()
            .items
            .into_iter()
            .find(|item| item.display_path.ends_with("nested"))
            .unwrap()
            .entry_ref;
        state
            .list(PageRequest {
                root_id: root,
                parent: Some(nested),
                offset: 0,
                limit: 50,
            })
            .unwrap();
        let choices = state.observed_txt_choices().unwrap();
        assert_eq!(
            choices.labels().collect::<Vec<_>>(),
            vec![("alpha.txt", 7), ("beta.TXT", 4), ("unobserved.txt", 3)]
        );
        assert!(state.select_observed_txt(choices, usize::MAX).is_err());
        let choices = state.observed_txt_choices().unwrap();
        let selection = state.select_observed_txt(choices, 0).unwrap();
        assert!(state.with_txt_selection(&selection, |_| Ok(())).is_ok());
        // A fresh snapshot invalidates even a selected but unconsumed token.
        let _new = state.observed_txt_choices().unwrap();
        assert!(state.with_txt_selection(&selection, |_| Ok(())).is_err());
    }

    #[test]
    fn p11_013_native_txt_choices_refuse_foreign_cancelled_and_closed_sessions() {
        let fixture = Fixture::new();
        two_files(&fixture);
        let state = NativeFileForgeState::default();
        let root = fixture.observe(&state);
        let foreign = NativeFileForgeState::default();
        fixture.observe(&foreign);
        assert!(foreign
            .select_observed_txt(state.observed_txt_choices().unwrap(), 0)
            .is_err());

        let choices = state.observed_txt_choices().unwrap();
        let cancelled = state.begin_selection().unwrap();
        drop(cancelled);
        assert!(state.select_observed_txt(choices, 0).is_err());
        let choices = state.observed_txt_choices().unwrap();
        let selection = state.select_observed_txt(choices, 0).unwrap();
        assert!(foreign.with_txt_selection(&selection, |_| Ok(())).is_err());
        state.close(root).unwrap();
        assert!(state.with_txt_selection(&selection, |_| Ok(())).is_err());

        fixture.observe(&state);
        let choices = state.observed_txt_choices().unwrap();
        let selection = state.select_observed_txt(choices, 0).unwrap();
        fixture.observe(&state);
        assert!(state.with_txt_selection(&selection, |_| Ok(())).is_err());
    }

    #[test]
    fn p11_013_native_txt_choices_refuse_same_size_replacement_and_overflow() {
        let fixture = Fixture::new();
        two_files(&fixture);
        let state = NativeFileForgeState::default();
        fixture.observe(&state);
        let choices = state.observed_txt_choices().unwrap();
        fs::rename(fixture.0.join("alpha.txt"), fixture.0.join("old.txt")).unwrap();
        fs::write(fixture.0.join("alpha.txt"), b"fixture").unwrap();
        assert!(state.select_observed_txt(choices, 0).is_err());

        // Re-observe the new identity, then replace after the native choice.
        fixture.observe(&state);
        let choices = state.observed_txt_choices().unwrap();
        let selection = state.select_observed_txt(choices, 0).unwrap();
        fs::rename(fixture.0.join("alpha.txt"), fixture.0.join("second.txt")).unwrap();
        fs::write(fixture.0.join("alpha.txt"), b"fixture").unwrap();
        assert!(state.with_txt_selection(&selection, |_| Ok(())).is_err());

        let fixture = Fixture::new();
        for index in 0..65 {
            fs::write(fixture.0.join(format!("note-{index}.txt")), b"fixture").unwrap();
        }
        let state = NativeFileForgeState::default();
        fixture.observe(&state);
        assert!(state.observed_txt_choices().is_err());
    }
}
