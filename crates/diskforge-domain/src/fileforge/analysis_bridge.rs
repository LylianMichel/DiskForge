//! Proposed read-only bridge. No path, scanner handle, IPC or native catalog
//! adapter is introduced. Native integration awaits DFU-012 and both gates.
use super::{
    DualPane, EntryRef, FileCatalog, FileError, Identifier, Location, NavigationError, Navigator,
};
use crate::EntryKind;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnalysisSource {
    TreemapDirectory {
        scan: Identifier,
        bucket: Identifier,
    },
    DuplicateMember {
        scan: Identifier,
        job: Identifier,
        member: Identifier,
    },
    FileResult {
        scan: Identifier,
        row: Identifier,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnalysisRef {
    pub generation: Identifier,
    pub source: AnalysisSource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnavailableReason {
    Cached,
    HistoricalReport,
    Demo,
    AggregateOnly,
    GroupOnly,
    PartialOrRunning,
    StaleGeneration,
    MissingOrChanged,
    OutsideSelectedRoot,
    ProtectedOrLink,
    NoNativeBinding,
}

/// A presentation-only row cannot be converted into a live reference from
/// its label, displayed path, aggregate/group index, or stored report.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnalysisSelection {
    Candidate(AnalysisRef),
    Unavailable(UnavailableReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedDirectory {
    pub source: AnalysisRef,
    pub location: Location,
}

/// Future native registry, never a renderer-supplied mapping. It must reject
/// unknown, stale, partial, report/cache and demo refs, and bind an observed
/// directory (or actual parent of a file) to the current catalog's root.
/// No native implementation exists yet; mocks cannot claim native authority.
pub trait AnalysisDirectoryRegistry {
    fn resolve_current_directory(
        &self,
        source: &AnalysisRef,
    ) -> Result<ResolvedDirectory, UnavailableReason>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BridgeError {
    Unavailable(UnavailableReason),
    Catalog(FileError),
    RefusedNavigation(NavigationError),
    PanelUnavailable,
}
impl From<FileError> for BridgeError {
    fn from(value: FileError) -> Self {
        Self::Catalog(value)
    }
}
impl From<NavigationError> for BridgeError {
    fn from(value: NavigationError) -> Self {
        Self::RefusedNavigation(value)
    }
}

/// On success only, add a tab through the existing navigator. Resolving a
/// reference is insufficient by itself: metadata and listing are validated
/// again against the provided catalog. The caller must pass the selected
/// panel's currently owned native catalog (or an explicitly labelled fixture
/// during tests), never one synthesized from a report or string path.
pub fn open_analysis_tab(
    navigator: &mut Navigator,
    catalog: &impl FileCatalog,
    registry: &impl AnalysisDirectoryRegistry,
    selection: &AnalysisSelection,
    tab_id: Identifier,
) -> Result<(), BridgeError> {
    let source = match selection {
        AnalysisSelection::Unavailable(reason) => return Err(BridgeError::Unavailable(*reason)),
        AnalysisSelection::Candidate(source) => source,
    };
    let resolved = registry
        .resolve_current_directory(source)
        .map_err(BridgeError::Unavailable)?;
    if &resolved.source != source {
        return Err(BridgeError::Unavailable(UnavailableReason::StaleGeneration));
    }
    // The bridge is scoped to the current panel/root, not a way to jump
    // into another catalog through an analysis row. A new root needs the
    // normal explicit native selection and navigation flow.
    if navigator
        .active_tab()
        .is_some_and(|tab| tab.current().root_id() != resolved.location.root_id())
    {
        return Err(BridgeError::Unavailable(
            UnavailableReason::OutsideSelectedRoot,
        ));
    }
    if let Location::Directory(entry) = &resolved.location {
        validate_directory(catalog, entry)?;
    }
    navigator.open_tab(catalog, tab_id, resolved.location)?;
    Ok(())
}

/// Adapter to the existing #105 state. The active pane, not a renderer-supplied
/// pane ID, receives the new tab. No focus or visibility state is altered.
pub fn open_analysis_tab_active(
    panes: &mut DualPane,
    catalog: &impl FileCatalog,
    registry: &impl AnalysisDirectoryRegistry,
    selection: &AnalysisSelection,
    tab_id: Identifier,
) -> Result<(), BridgeError> {
    let active = panes.active_pane();
    let navigator = panes
        .panel_mut(active)
        .ok_or(BridgeError::PanelUnavailable)?;
    open_analysis_tab(navigator, catalog, registry, selection, tab_id)
}

fn validate_directory(catalog: &impl FileCatalog, entry: &EntryRef) -> Result<(), BridgeError> {
    let item = catalog.metadata(entry)?;
    if item.entry_ref() != entry {
        return Err(BridgeError::Unavailable(UnavailableReason::StaleGeneration));
    }
    if item.kind() != EntryKind::Directory {
        return Err(BridgeError::Unavailable(UnavailableReason::ProtectedOrLink));
    }
    Ok(())
}
