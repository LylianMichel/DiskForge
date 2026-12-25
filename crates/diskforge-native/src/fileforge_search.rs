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
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

const DIRECTORY_PAGE_SIZE: usize = 50;
const MAX_EXCLUSIONS: usize = 64;
const CANCELLED: &str = "Recherche FileForge annulée.";
const BUSY: &str = "Une recherche FileForge est déjà en cours.";

#[derive(Clone)]
struct QueryJob {
    id: u64,
    cancelled: Arc<AtomicBool>,
}
impl QueryJob {
    fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
fn valid_job(id: u64) -> Result<(), String> {
    if id == 0 || crate::js_number(id).is_none() {
        Err("Identifiant de recherche invalide.".into())
    } else {
        Ok(())
    }
}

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
    last_job: u64,
    active: Option<QueryJob>,
}
impl Binding {
    fn require_idle(&self) -> Result<(), String> {
        if self.active.is_some() {
            Err(BUSY.into())
        } else {
            Ok(())
        }
    }
    fn start(&mut self, id: u64) -> Result<QueryJob, String> {
        valid_job(id)?;
        self.require_idle()?;
        if id <= self.last_job {
            return Err("Recherche FileForge absente ou obsolète.".into());
        }
        let job = QueryJob {
            id,
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        self.last_job = id;
        self.active = Some(job.clone());
        Ok(job)
    }
    fn cancel(&mut self, id: u64) -> Result<(), String> {
        valid_job(id)?;
        if let Some(active) = &self.active {
            if active.id != id {
                return Err("Recherche FileForge absente ou obsolète.".into());
            }
            active.cancel();
        } else if id >= self.last_job {
            // Cancellation can reach the host before the query IPC. Tombstone
            // this identifier without allocation: its late start is refused.
            self.last_job = id;
        } else {
            return Err("Recherche FileForge absente ou obsolète.".into());
        }
        Ok(())
    }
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
    fn binding_mut(&mut self, scope: &SearchScope) -> Result<&mut Binding, String> {
        self.bound
            .as_mut()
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
        if let Some(binding) = state.bound.as_ref() {
            binding.require_idle()?;
        }
        with_scope(&root_id, scan_id, fileforge, scans, |_, _| Ok(()))?;
        let scope = SearchScope {
            root_id,
            scan_id,
            revision: state.next_revision()?,
        };
        state.bound = Some(Binding {
            scope: scope.clone(),
            exclusions: BTreeSet::new(),
            last_job: 0,
            active: None,
        });
        Ok(scope)
    }
    /// Exclusions act on metadata already observed by this exact live scan.
    /// No filesystem traversal or authorization derived from the query.
    pub fn query(
        &self,
        request: SearchQuery,
        job_id: u64,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
    ) -> Result<SearchPage, String> {
        self.query_with_checkpoint(request, job_id, fileforge, scans, || {})
    }
    fn query_with_checkpoint(
        &self,
        request: SearchQuery,
        job_id: u64,
        fileforge: &NativeFileForgeState,
        scans: &NativeScanState,
        observe: impl Fn(),
    ) -> Result<SearchPage, String> {
        let scope = request.scope;
        // Never hold the projection mutex for the expensive filter/sort.
        // Cancellation is independent of the catalog and scan locks.
        let (job, excluded) = {
            let mut state = self.lock()?;
            let binding = state.binding_mut(&scope)?;
            let job = binding.start(job_id)?;
            (job, binding.exclusions.clone())
        };
        let result = (|| {
            job.check()?;
            let page = with_scope(
                &scope.root_id,
                scope.scan_id,
                fileforge,
                scans,
                |root, index| {
                    job.check()?;
                    let exclusions = excluded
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
                    visualization::page_files_scoped_cancellable(
                        scope.scan_id,
                        &index.files,
                        &request.sort,
                        request.page,
                        &request.filters,
                        |file| {
                            let path = Path::new(&file.path);
                            descendant(root, path)
                                && !exclusions
                                    .iter()
                                    .any(|directory| path.starts_with(directory))
                        },
                        || {
                            job.check()?;
                            observe();
                            job.check()
                        },
                    )
                },
            )?;
            job.check()?;
            // A re-selection/scan can win the race once locks are released.
            // Revalidate the exact root identity and completed scan again.
            with_scope(&scope.root_id, scope.scan_id, fileforge, scans, |_, _| {
                job.check()
            })?;
            Ok(SearchPage {
                scope: scope.clone(),
                page,
            })
        })();
        let mut state = self.lock()?;
        let binding = state.binding_mut(&scope)?;
        if !binding.active.as_ref().is_some_and(|active| {
            active.id == job_id && Arc::ptr_eq(&active.cancelled, &job.cancelled)
        }) {
            return Err("Recherche FileForge absente ou obsolète.".into());
        }
        binding.active = None;
        job.check()?; // Cancel wins even after completion, before publication.
        result
    }
    /// Stop the exact ephemeral query, or tombstone its as-yet-unseen ID.
    /// No filesystem/scan locks are acquired; no shared scan is stopped.
    pub fn cancel(&self, scope: SearchScope, job_id: u64) -> Result<(), String> {
        self.lock()?.binding_mut(&scope)?.cancel(job_id)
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
        binding.require_idle()?;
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
        binding.require_idle()?;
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
        bound.last_job = 0;
        Ok(bound.scope.clone())
    }
    /// Revoke this exact projection and drop all temporary exclusion state.
    /// Do not clear the shared DiskForge scan or its independently saved cache.
    pub fn clear(&self, scope: SearchScope) -> Result<(), String> {
        let mut state = self.lock()?;
        let binding = state.binding(&scope)?;
        if let Some(job) = &binding.active {
            job.cancel();
        }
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
    // When held together, lock order is projection, catalog, then scan.
    // A querying job releases the projection before entering this helper.
    // The catalog revalidates root identity; the scan lock pins the live index.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "dfu-cancel-query-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn prepare(
        fixture: &Fixture,
    ) -> (
        NativeFileForgeSearchState,
        NativeFileForgeState,
        NativeScanState,
        SearchScope,
    ) {
        fs::create_dir(fixture.0.join("nested")).unwrap();
        fs::write(fixture.0.join("nested/fixture.txt"), b"fixture").unwrap();
        let scans = NativeScanState::default();
        let ff = NativeFileForgeState::default();
        let search = NativeFileForgeSearchState::default();
        let started = scans
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        let clock = Instant::now();
        loop {
            let snapshot = scans.snapshot(started.scan_id).unwrap();
            if snapshot.status != "running" {
                assert!(snapshot.complete);
                break;
            }
            assert!(clock.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
        }
        let selected = ff
            .begin_selection()
            .unwrap()
            .finish(&fixture.0, None, &scans)
            .unwrap();
        let scope = search
            .enable(selected.root_id, started.scan_id, &ff, &scans)
            .unwrap();
        (search, ff, scans, scope)
    }
    fn request(scope: SearchScope) -> SearchQuery {
        SearchQuery {
            scope,
            sort: "path-asc".into(),
            page: 0,
            filters: FileFilters::default(),
        }
    }

    #[test]
    fn native_job_cancellation_can_win_while_catalog_and_scan_locks_are_held() {
        let f = Fixture::new();
        let (search, ff, scans, scope) = prepare(&f);
        let first = AtomicBool::new(true);
        thread::scope(|threads| {
            let (entered_tx, entered_rx) = mpsc::channel();
            let (resume_tx, resume_rx) = mpsc::channel();
            let (worker_search, worker_ff, worker_scans, worker_scope) =
                (&search, &ff, &scans, scope.clone());
            let first = &first;
            let worker = threads.spawn(move || {
                worker_search.query_with_checkpoint(
                    request(worker_scope),
                    1,
                    worker_ff,
                    worker_scans,
                    || {
                        if first.swap(false, Ordering::Relaxed) {
                            entered_tx.send(()).unwrap();
                            resume_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                        }
                    },
                )
            });
            entered_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("native query reached engine");
            // The real query is stopped in its filter/sort engine while
            // holding root/scan locks. Cancel uses only its own short lock.
            let wrong_id = search.cancel(scope.clone(), 2);
            let rejected_parallel = search.query(request(scope.clone()), 2, &ff, &scans);
            let cancel = search.cancel(scope.clone(), 1);
            resume_tx.send(()).unwrap();
            let result = worker.join().unwrap();
            assert!(wrong_id.is_err());
            assert!(rejected_parallel.is_err());
            assert!(cancel.is_ok());
            assert_eq!(result.unwrap_err(), CANCELLED);
        });
        let result = search
            .query(request(scope.clone()), 2, &ff, &scans)
            .unwrap();
        assert_eq!(result.page.total, 1);
        assert!(result.page.files[0].path.ends_with("fixture.txt"));
        // Cancellation does not cancel or mutate the shared source scan.
        assert_eq!(
            scans
                .files(scope.scan_id, "path-asc", 0, false, &FileFilters::default())
                .unwrap()
                .total,
            1
        );
    }

    #[test]
    fn cancel_before_start_tombstones_only_exact_scope_and_no_partial_result() {
        let f = Fixture::new();
        let (search, ff, scans, scope) = prepare(&f);
        assert!(search.cancel(scope.clone(), 0).is_err());
        assert!(search.cancel(scope.clone(), u64::MAX).is_err());
        search.cancel(scope.clone(), 1).unwrap();
        assert!(search
            .query(request(scope.clone()), 1, &ff, &scans)
            .is_err());
        assert_eq!(
            search
                .query(request(scope.clone()), 2, &ff, &scans)
                .unwrap()
                .page
                .total,
            1
        );
        assert!(search.cancel(scope.clone(), 1).is_err());
        let pending = search
            .lock()
            .unwrap()
            .binding_mut(&scope)
            .unwrap()
            .start(3)
            .unwrap();
        search.clear(scope.clone()).unwrap();
        assert_eq!(pending.check().unwrap_err(), CANCELLED);
        let fresh = search
            .enable(scope.root_id.clone(), scope.scan_id, &ff, &scans)
            .unwrap();
        assert_ne!(scope, fresh);
        assert!(search.cancel(scope.clone(), 3).is_err());
        assert_eq!(
            search
                .query(request(fresh.clone()), 1, &ff, &scans)
                .unwrap()
                .page
                .total,
            1
        );
    }
}
