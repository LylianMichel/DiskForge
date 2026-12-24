//! Native opt-in search over the *existing* current DiskForge scan index.
//! No second scanner, index, filesystem authorization, persistence or export.
//! Grant and exclusions contain only a scope and observed directory indices.
use crate::{
    fileforge_live::NativeFileForgeState, scan_index::ScanIndexData, visualization, FileFilters,
    FilePage, NativeScanState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Component, Path},
    sync::{Arc, Mutex, MutexGuard},
};

const DIRECTORY_PAGE_SIZE: usize = 50;
const MAX_EXCLUSIONS: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchScope {
    pub root_id: String,
    pub scan_id: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchQuery {
    pub scope: SearchScope,
    pub sort: String,
    pub page: usize,
    pub filters: FileFilters,
}
#[derive(Debug, Serialize)]
pub struct SearchPage {
    pub scope: SearchScope,
    pub page: FilePage,
}
#[derive(Debug, Serialize)]
pub struct DirectoryChoice {
    pub index: usize,
    pub display_path: String,
    pub excluded: bool,
}
#[derive(Debug, Serialize)]
pub struct DirectoryChoices {
    pub scope: SearchScope,
    pub page: usize,
    pub page_size: usize,
    pub total: usize,
    pub items: Vec<DirectoryChoice>,
}

struct Binding {
    scope: SearchScope,
    exclusions: BTreeSet<usize>,
}
#[derive(Default)]
struct State {
    last_revision: u64,
    bound: Option<Binding>,
}
#[derive(Clone, Default)]
pub struct NativeFileForgeSearchState(Arc<Mutex<State>>);

impl State {
    fn next_revision(&mut self) -> Result<u64, String> {
        let next = self
            .last_revision
            .checked_add(1)
            .and_then(crate::js_number)
            .ok_or("Nombre maximal de recherches atteint.")?;
        self.last_revision = next;
        Ok(next)
    }
    fn binding(&self, scope: &SearchScope) -> Result<&Binding, String> {
        self.bound
            .as_ref()
            .filter(|binding| binding.scope == *scope)
            .ok_or_else(|| "Recherche FileForge absente ou obsolète.".into())
    }
}
impl NativeFileForgeSearchState {
    fn lock(&self) -> Result<MutexGuard<'_, State>, String> {
        self.0
            .lock()
            .map_err(|_| "Recherche FileForge indisponible.".into())
    }
    /// Explicit opt-in; never starts a scan, discovers a root, loads a cache,
    /// or returns any file metadata. Existing selection and scan must match.
    pub fn enable(
        &self,
        root_id: String,
        scan_id: u64,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
    ) -> Result<SearchScope, String> {
        let mut state = self.lock()?;
        with_scope(&root_id, scan_id, fileforge, scans, |_, _| Ok(()))?;
        let scope = SearchScope {
            root_id,
            scan_id,
            revision: state.next_revision()?,
        };
        state.bound = Some(Binding {
            scope: scope.clone(),
            exclusions: BTreeSet::new(),
        });
        Ok(scope)
    }
    /// Exclusions act on metadata already observed by this exact live scan.
    /// No filesystem traversal or authorization derived from the query.
    pub fn query(
        &self,
        request: SearchQuery,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
    ) -> Result<SearchPage, String> {
        let state = self.lock()?;
        let binding = state.binding(&request.scope)?;
        let scope = &binding.scope;
        with_scope(
            &scope.root_id,
            scope.scan_id,
            fileforge,
            scans,
            |root, index| {
                let exclusions = binding
                    .exclusions
                    .iter()
                    .map(|id| {
                        index
                            .directories()
                            .get(*id)
                            .map(Path::new)
                            .filter(|directory| descendant(root, directory))
                            .ok_or("Dossier d’exclusion obsolète.")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let page = visualization::page_files_scoped(
                    scope.scan_id,
                    &index.files,
                    &request.sort,
                    request.page,
                    false,
                    &request.filters,
                    |file| {
                        let path = Path::new(&file.path);
                        descendant(root, path)
                            && !exclusions
                                .iter()
                                .any(|directory| path.starts_with(directory))
                    },
                )?;
                Ok(SearchPage {
                    scope: scope.clone(),
                    page,
                })
            },
        )
    }
    /// Bounded choice of directories from the same existing scan, not from
    /// an arbitrary renderer-supplied path. The root itself is not excludable.
    pub fn directories(
        &self,
        scope: SearchScope,
        page: usize,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
    ) -> Result<DirectoryChoices, String> {
        let state = self.lock()?;
        let binding = state.binding(&scope)?;
        let start = page
            .checked_mul(DIRECTORY_PAGE_SIZE)
            .ok_or("Page invalide.")?;
        with_scope(
            &scope.root_id,
            scope.scan_id,
            fileforge,
            scans,
            |root, index| {
                let mut total = 0usize;
                let mut items = Vec::new();
                for (id, name) in index.directories().iter().enumerate() {
                    if !descendant(root, Path::new(name)) {
                        continue;
                    }
                    if total >= start && items.len() < DIRECTORY_PAGE_SIZE {
                        items.push(DirectoryChoice {
                            index: id,
                            display_path: name.clone(),
                            excluded: binding.exclusions.contains(&id),
                        });
                    }
                    total += 1;
                }
                if start > total {
                    return Err("Page invalide.".into());
                }
                Ok(DirectoryChoices {
                    scope: scope.clone(),
                    page,
                    page_size: DIRECTORY_PAGE_SIZE,
                    total,
                    items,
                })
            },
        )
    }
    /// Change a bounded metadata exclusion and invalidate old paginations.
    /// Mutating the exclusion set never mutates the scanner or the disk.
    pub fn set_exclusion(
        &self,
        scope: SearchScope,
        directory_index: usize,
        excluded: bool,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
    ) -> Result<SearchScope, String> {
        let mut state = self.lock()?;
        let binding = state.binding(&scope)?;
        with_scope(
            &scope.root_id,
            scope.scan_id,
            fileforge,
            scans,
            |root, index| {
                index
                    .directories()
                    .get(directory_index)
                    .map(Path::new)
                    .filter(|path| descendant(root, path))
                    .ok_or_else(|| "Dossier d’exclusion indisponible.".into())
                    .map(|_| ())
            },
        )?;
        let previous = binding.exclusions.contains(&directory_index);
        if previous == excluded {
            return Ok(scope);
        }
        if excluded && binding.exclusions.len() >= MAX_EXCLUSIONS {
            return Err("Maximum de 64 exclusions atteint.".into());
        }
        let revision = state.next_revision()?;
        let bound = state.bound.as_mut().ok_or("Recherche indisponible.")?;
        if excluded {
            bound.exclusions.insert(directory_index);
        } else {
            bound.exclusions.remove(&directory_index);
        }
        bound.scope.revision = revision;
        Ok(bound.scope.clone())
    }
    /// Revoke this exact projection and drop all temporary exclusion state.
    /// Do not clear the shared DiskForge scan or its independently saved cache.
    pub fn clear(&self, scope: SearchScope) -> Result<(), String> {
        let mut state = self.lock()?;
        state.binding(&scope)?;
        state.bound = None;
        Ok(())
    }
}

fn descendant(root: &Path, candidate: &Path) -> bool {
    candidate.strip_prefix(root).ok().is_some_and(|suffix| {
        let mut components = suffix.components();
        matches!(components.next(), Some(Component::Normal(_)))
            && components.all(|component| matches!(component, Component::Normal(_)))
    })
}

fn with_scope<T>(
    root_id: &str,
    scan_id: u64,
    fileforge: &NativeFileForgeState,
    scans: &NativeScanState,
    callback: impl FnOnce(&Path, &ScanIndexData) -> Result<T, String>,
) -> Result<T, String> {
    // Lock order: projection, catalog, then scan. The catalog revalidates the
    // selected root identity; the scan lock pins the exact live report/index.
    fileforge.with_validated_root(root_id, |root| {
        let mut inner = scans.lock()?;
        inner.refresh();
        if inner.selecting || inner.active.is_some() {
            return Err("Analyse devenue obsolète.".into());
        }
        inner
            .latest
            .as_ref()
            .filter(|report| {
                report.scan_id == scan_id
                    && report.complete
                    && report.status == "completed"
                    && !report.cached
                    && Path::new(&report.root) == root
            })
            .ok_or("Un scan natif complet et actuel de cette même racine est requis.")?;
        callback(root, &inner.index)
    })
}
