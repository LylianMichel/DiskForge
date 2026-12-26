//! Native scan sessions. The renderer never supplies a filesystem path.
#[cfg(feature = "application-inventory")]
pub mod application_inventory;
mod cache;
pub mod contracts;
pub mod directory_classification;
mod duplicates;
pub mod games;
pub mod migration_policy;
pub mod path_policy;
mod scan_index;
// Option santé : compilée uniquement par les tests, jamais par le runtime.
#[cfg(test)]
mod storage_health_probe;
pub mod transfer;
// Exact protocol limits for the cross-stage native unit fixture only.
#[cfg(test)]
#[path = "../tests/support/syncforge_protocol/wire.rs"]
mod syncforge_protocol;
pub use duplicates::{DuplicatePage, DuplicatePaths, DuplicateSummary, GroupDecision};
mod visualization;
mod volume;
pub mod volume_browse;
use diskforge_domain::{EntryKind, ScanStatus};
use diskforge_scanner::{
    start_scan, validate_selected_directory, CancellationToken, ScanLimits, ScanReport,
};
use scan_index::ScanIndexData;
pub use scan_index::ScanIndexReader;
use serde::Serialize;
use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    thread::JoinHandle,
};
pub use visualization::{FileFilters, FilePage, Visualization};
pub use volume::{list_native_volumes, NativeVolume};

const SAMPLE_LIMIT: usize = 100;
const JS_MAX: u64 = 9_007_199_254_740_991;

fn js_number(value: u64) -> Option<u64> {
    (value <= JS_MAX).then_some(value)
}

#[derive(Clone, Debug, Serialize)]
pub struct ScanStart {
    pub scan_id: u64,
    pub root: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SnapshotEntry {
    pub path: String,
    pub kind: String,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SnapshotIssue {
    pub path: String,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ScanSnapshot {
    pub scan_id: u64,
    pub root: String,
    pub status: &'static str,
    pub complete: bool,
    pub entry_count: usize,
    pub file_count: usize,
    pub logical_bytes: Option<u64>,
    pub allocated_bytes: Option<u64>,
    pub issue_count: usize,
    pub entries: Vec<SnapshotEntry>,
    pub issues: Vec<SnapshotIssue>,
    pub visualization: Option<Visualization>,
    pub scanned_at: Option<i64>,
    pub cached: bool,
}

impl ScanSnapshot {
    fn running(id: u64, root: String) -> Self {
        Self {
            scan_id: id,
            root,
            status: "running",
            complete: false,
            entry_count: 0,
            file_count: 0,
            logical_bytes: None,
            allocated_bytes: None,
            issue_count: 0,
            entries: Vec::new(),
            issues: Vec::new(),
            visualization: None,
            scanned_at: None,
            cached: false,
        }
    }

    fn issue(&mut self, path: String, kind: &str) {
        self.complete = false;
        self.issue_count += 1;
        if self.issues.len() < SAMPLE_LIMIT {
            self.issues.push(SnapshotIssue {
                path,
                kind: kind.into(),
            });
        }
    }

    fn from_report(id: u64, root: String, report: ScanReport) -> Self {
        let sizes = report.sizes();
        let visualization = if report.status == ScanStatus::Failed {
            None
        } else {
            visualization::build(&report)
        };
        let mut snapshot = Self::running(id, root);
        snapshot.status = match report.status {
            ScanStatus::Completed => "completed",
            ScanStatus::Cancelled => "cancelled",
            ScanStatus::Failed => "failed",
            // Unexpected non-terminal report is not represented as a live worker.
            ScanStatus::Pending | ScanStatus::Running => "failed",
        };
        snapshot.visualization = visualization;
        snapshot.scanned_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok());
        snapshot.complete = report.complete && snapshot.status == "completed";
        snapshot.entry_count = report.entries.len();
        snapshot.file_count = report
            .entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .count();
        for issue in report.issues {
            snapshot.issue(
                issue.path.to_string_lossy().into_owned(),
                &format!("{:?}", issue.kind),
            );
        }
        // Totals describe the observed entries; complete distinguishes a partial scan.
        // On failed scans, do not show zero as a measured result.
        if snapshot.status != "failed" {
            snapshot.logical_bytes = sizes.observed_logical_bytes.and_then(js_number);
            snapshot.allocated_bytes = sizes.observed_allocated_bytes.and_then(js_number);
            if sizes.observed_logical_bytes.is_none() {
                snapshot.issue(snapshot.root.clone(), "SizeUnknownOrOverflow");
            }
            if sizes
                .observed_logical_bytes
                .is_some_and(|size| js_number(size).is_none())
                || sizes
                    .observed_allocated_bytes
                    .is_some_and(|size| js_number(size).is_none())
            {
                snapshot.issue(snapshot.root.clone(), "UnsafeInteger");
            }
        }
        for (index, entry) in report.entries.into_iter().enumerate() {
            let size = entry.size.and_then(js_number);
            if entry.size.is_some() && size.is_none() {
                snapshot.issue(entry.path.clone(), "UnsafeInteger");
            }
            if index < SAMPLE_LIMIT {
                snapshot.entries.push(SnapshotEntry {
                    path: entry.path,
                    kind: match entry.kind {
                        EntryKind::File => "file",
                        EntryKind::Directory => "directory",
                        EntryKind::Symlink => "symlink",
                        EntryKind::Unknown => "unknown",
                    }
                    .into(),
                    size,
                });
            }
        }
        snapshot
    }
}

struct ActiveScan {
    id: u64,
    root: String,
    cancel: CancellationToken,
    worker: JoinHandle<ScanReport>,
}

#[derive(Default)]
struct Inner {
    selecting: bool,
    last_id: u64,
    active: Option<ActiveScan>,
    latest: Option<ScanSnapshot>,
    index: ScanIndexData,
    last_duplicate_id: u64,
    duplicate_active: Option<duplicates::ActiveDuplicates>,
    duplicate_result: Option<(u64, u64, Result<diskforge_scanner::DuplicateReport, ()>)>,
    duplicate_decisions: std::collections::BTreeMap<usize, GroupDecision>,
}

impl Inner {
    fn refresh(&mut self) {
        if self
            .duplicate_active
            .as_ref()
            .is_some_and(|job| job.worker.is_finished())
        {
            if let Some(job) = self.duplicate_active.take() {
                self.duplicate_result =
                    Some((job.id, job.scan_id, job.worker.join().map_err(|_| ())));
            }
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.worker.is_finished())
        {
            if let Some(active) = self.active.take() {
                self.latest = Some(match active.worker.join() {
                    Ok(report) => {
                        self.index = ScanIndexData::from_report(&report);
                        ScanSnapshot::from_report(active.id, active.root, report)
                    }
                    Err(_) => {
                        self.index = ScanIndexData::default();
                        let mut failed = ScanSnapshot::running(active.id, active.root);
                        failed.status = "failed";
                        failed.issue(failed.root.clone(), "WorkerFailed");
                        failed
                    }
                });
            }
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(job) = &self.duplicate_active {
            job.cancel.cancel();
        }
        if let Some(active) = &self.active {
            active.cancel.cancel();
        }
    }
}

#[derive(Clone, Default)]
pub struct NativeScanState(Arc<Mutex<Inner>>);

impl NativeScanState {
    fn lock(&self) -> Result<MutexGuard<'_, Inner>, String> {
        self.0
            .lock()
            .map_err(|_| "État du scanner indisponible.".into())
    }

    /// Reserve the picker slot before opening the native dialog.
    pub fn begin_selection(&self) -> Result<SelectionPermit, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if inner.selecting || inner.active.is_some() || inner.duplicate_active.is_some() {
            return Err("Un scan ou une sélection est déjà en cours.".into());
        }
        inner.selecting = true;
        Ok(SelectionPermit {
            state: self.clone(),
            started: false,
        })
    }

    /// Called only from the already confirmed handle-based FileForge edit.
    /// Callers hold the catalog reservation first (catalog -> scan lock order).
    /// Refuse rather than interfere with another picker/worker. Revalidate the
    /// prepared edit under both locks before invalidating anything. A rename
    /// or directory creation changes observed metadata; root aliases/ancestor
    /// identity cannot be inferred safely from the scan's display path, so
    /// conservatively discard the whole current RAM projection before the
    /// kernel attempt, even if its publication subsequently cannot be verified.
    /// Holding the scan lock through the attempt prevents a new worker from
    /// observing an intermediate state. No cache I/O, auto scan or ID reuse.
    #[cfg(any(windows, test))]
    pub(crate) fn with_fileforge_edit<T>(
        &self,
        revalidate: impl FnOnce() -> Result<(), String>,
        effect: impl FnOnce() -> T,
    ) -> Result<(T, fileforge_edits::InvalidatedAnalysis), String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if inner.selecting || inner.active.is_some() || inner.duplicate_active.is_some() {
            return Err(
                "Attendez la fin du scan ou de la vérification avant cette opération.".into(),
            );
        }
        revalidate()?;
        let invalidated = fileforge_edits::InvalidatedAnalysis {
            scan_id: inner.latest.take().map(|report| report.scan_id),
            duplicate_job_id: inner.duplicate_result.take().map(|(id, _, _)| id),
        };
        inner.index = ScanIndexData::default();
        inner.duplicate_decisions.clear();
        let result = effect();
        drop(inner);
        Ok((result, invalidated))
    }

    /// Metadata-only shared reader; no picker, filesystem or cache mutation.
    pub fn index_reader(&self) -> ScanIndexReader<'_> {
        ScanIndexReader::new(self)
    }

    pub fn snapshot(&self, id: u64) -> Result<ScanSnapshot, String> {
        self.index_reader().snapshot(id)
    }

    pub fn files(
        &self,
        id: u64,
        sort: &str,
        page: usize,
        large_only: bool,
        filters: &FileFilters,
    ) -> Result<FilePage, String> {
        self.index_reader()
            .files(id, sort, page, large_only, filters)
    }

    /// Persist only a complete, explicitly requested scan to the app-owned DB.
    pub fn save_cache(&self, id: u64, db: &Path) -> Result<(), String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if inner.active.is_some() || inner.selecting || inner.duplicate_active.is_some() {
            return Err("Attendez la fin du scan.".into());
        }
        let snapshot = inner
            .latest
            .as_ref()
            .filter(|s| s.scan_id == id && s.complete && s.status == "completed")
            .ok_or("Seul un scan complet peut être enregistré.")?;
        let data = inner.index.to_cache_data(snapshot)?;
        cache::save(db, &data)
    }

    /// Restore metadata without opening the recorded root or scanning files.
    pub fn load_cache(&self, db: &Path) -> Result<Option<ScanSnapshot>, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if inner.active.is_some() || inner.selecting || inner.duplicate_active.is_some() {
            return Err("Attendez la fin du scan.".into());
        }
        let Some(data) = cache::load(db)? else {
            return Ok(None);
        };
        let report = data.report()?;
        let id = inner
            .last_id
            .checked_add(1)
            .and_then(js_number)
            .ok_or("Nombre maximal de scans atteint.")?;
        let mut snapshot = ScanSnapshot::from_report(id, data.root.clone(), report);
        snapshot.scanned_at = Some(data.scanned_at);
        snapshot.cached = true;
        snapshot.allocated_bytes = None;
        inner.last_id = id;
        inner.index = ScanIndexData::from_cache(data);
        inner.latest = Some(snapshot.clone());
        inner.duplicate_result = None;
        inner.duplicate_decisions.clear();
        Ok(Some(snapshot))
    }

    /// Transactionally invalidate the on-disk cache; preserve the displayed in-memory
    /// report as before. A subsequent load cannot resurrect cleared metadata.
    pub fn clear_cache(&self, db: &Path) -> Result<(), String> {
        let _inner = self.lock()?;
        cache::clear(db)
    }

    pub fn cancel(&self, id: u64) -> Result<(), String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if let Some(active) = &inner.active {
            if active.id == id {
                active.cancel.cancel();
                return Ok(());
            }
        }
        if inner
            .latest
            .as_ref()
            .is_some_and(|snapshot| snapshot.scan_id == id)
        {
            return Ok(()); // Idempotent cancellation of the last finished scan.
        }
        Err("Identifiant de scan inconnu.".into())
    }
}

/// A permit is only consumed after the native folder picker returns a path.
/// Dropping it releases the selection on cancellation, validation failure or error.
pub struct SelectionPermit {
    state: NativeScanState,
    started: bool,
}

impl SelectionPermit {
    pub fn start(self, selected_root: PathBuf) -> Result<ScanStart, String> {
        validate_selection(&selected_root)?;
        let root = selected_root
            .to_str()
            .ok_or("Chemin non pris en charge.")?
            .to_owned();
        self.start_worker(root, move |cancel| {
            start_scan(selected_root, ScanLimits::default(), cancel)
        })
    }
    #[cfg(windows)]
    pub(crate) fn start_volume(
        self,
        binding: volume_browse::VolumeBinding,
        root: cap_std::fs::Dir,
        scope: diskforge_scanner::volume_scope::VolumeScope,
    ) -> Result<ScanStart, String> {
        let display = binding
            .root()
            .to_str()
            .ok_or("Lecteur non pris en charge.")?
            .to_owned();
        self.start_worker(display, move |cancel| {
            std::thread::Builder::new()
                .name("diskforge-scan".into())
                .spawn(move || {
                    use diskforge_scanner::{
                        scan_opened_volume_metadata, ScanIssue, ScanIssueKind,
                    };
                    let selected = binding.root().to_owned();
                    let failed = || ScanReport {
                        root: selected.clone(),
                        status: ScanStatus::Failed,
                        complete: false,
                        entries: vec![],
                        allocations: vec![],
                        issues: vec![ScanIssue {
                            path: selected.clone(),
                            kind: ScanIssueKind::VolumeIdentityChanged,
                        }],
                    };
                    if binding.reopen().is_err() {
                        return failed();
                    }
                    let result = scan_opened_volume_metadata(
                        &selected,
                        &root,
                        ScanLimits::default(),
                        &cancel,
                        &scope,
                    );
                    if binding.reopen().is_err() {
                        return failed();
                    }
                    result
                })
        })
    }
    fn start_worker(
        mut self,
        root: String,
        launch: impl FnOnce(CancellationToken) -> std::io::Result<JoinHandle<ScanReport>>,
    ) -> Result<ScanStart, String> {
        let mut inner = self.state.lock()?;
        if !inner.selecting || inner.active.is_some() {
            return Err("La sélection n'est plus disponible.".into());
        }
        let id = inner
            .last_id
            .checked_add(1)
            .and_then(js_number)
            .ok_or("Nombre maximal de scans atteint.")?;
        let cancel = CancellationToken::default();
        let worker = launch(cancel.clone()).map_err(|_| "Impossible de démarrer le scan.")?;
        inner.last_id = id;
        inner.latest = None; // Never keep previous result paths alongside a new scan.
        inner.duplicate_result = None;
        inner.duplicate_decisions.clear();
        inner.index = ScanIndexData::default();
        inner.active = Some(ActiveScan {
            id,
            root: root.clone(),
            cancel,
            worker,
        });
        inner.selecting = false;
        self.started = true;
        Ok(ScanStart { scan_id: id, root })
    }
}

impl Drop for SelectionPermit {
    fn drop(&mut self) {
        if !self.started {
            if let Ok(mut inner) = self.state.lock() {
                inner.selecting = false;
            }
        }
    }
}

fn validate_selection(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || !path
            .components()
            .any(|component| matches!(component, Component::Normal(_)))
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
        || path.to_str().is_none()
    {
        return Err("Choisissez un dossier local, pas une racine de disque.".into());
    }
    volume::validate_local_folder(path)?;
    // The scanner independently revalidates the selected root (no-follow handles).
    validate_selected_directory(path).map_err(|kind| format!("Dossier refusé : {kind:?}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use diskforge_domain::Entry;
    use diskforge_scanner::{ScanIssue, ScanIssueKind};
    use std::{
        fs,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let uid = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root =
                std::env::temp_dir().join(format!("diskforge-native-{uid}-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            fs::write(root.join("a.txt"), b"abc").unwrap();
            // The test alone canonicalizes its own synthetic directory.
            Self(root.canonicalize().unwrap())
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn wait_finished(state: &NativeScanState, id: u64) -> ScanSnapshot {
        let start = Instant::now();
        loop {
            let snapshot = state.snapshot(id).unwrap();
            if snapshot.status != "running" {
                return snapshot;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn duplicate_worker_requires_fresh_selection_and_pages_verified_paths() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("copy.txt"), b"abc").unwrap();
        fs::write(fixture.0.join("different.txt"), b"xyz").unwrap();
        let state = NativeScanState::default();
        assert!(state.start_duplicates(999).is_err());
        let start = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        assert!(wait_finished(&state, start.scan_id).complete);
        let job = state.start_duplicates(start.scan_id).unwrap();
        assert_eq!(job.status, "running");
        let now = Instant::now();
        let summary = loop {
            let summary = state.duplicate_summary(job.job_id).unwrap();
            if summary.status != "running" {
                break summary;
            }
            assert!(now.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(summary.complete, "{:?}", summary.issues);
        assert_eq!(
            (
                summary.candidate_count,
                summary.hashed_count,
                summary.group_count
            ),
            (3, 3, 1)
        );
        let page = state.duplicate_groups(job.job_id, 0).unwrap();
        assert_eq!((page.total, page.groups[0].path_count), (1, 2));
        let paths = state.duplicate_paths(job.job_id, 0, 0).unwrap();
        assert!(paths.paths.iter().all(|p| !p.ends_with("different.txt")));
        assert!(state.duplicate_paths(job.job_id, 99, 0).is_err());
        assert!(state.duplicate_groups(job.job_id, usize::MAX).is_err());
        assert_eq!(page.groups[0].decision, None);
        assert!(state
            .review_duplicate_group(job.job_id, 0, Some(0), false)
            .is_err());
        assert!(state
            .review_duplicate_group(job.job_id, 0, Some(2), true)
            .is_err());
        assert!(state
            .review_duplicate_group(job.job_id, 99, None, true)
            .is_err());
        let chosen = state
            .review_duplicate_group(job.job_id, 0, Some(0), true)
            .unwrap();
        assert_eq!(chosen.keep_index, Some(0));
        assert_eq!(
            state.duplicate_groups(job.job_id, 0).unwrap().groups[0].decision,
            Some(chosen)
        );
        let all = state
            .review_duplicate_group(job.job_id, 0, None, true)
            .unwrap();
        assert_eq!(all.keep_index, None);
        assert_eq!(fs::read(fixture.0.join("copy.txt")).unwrap(), b"abc");

        let next = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        wait_finished(&state, next.scan_id);
        assert!(state.duplicate_summary(job.job_id).is_err());
        assert!(state
            .review_duplicate_group(job.job_id, 0, None, true)
            .is_err());
        assert!(state.start_duplicates(start.scan_id).is_err());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn duplicate_review_rejects_partial_results() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("copy.txt"), b"abc").unwrap();
        fs::write(fixture.0.join("third.txt"), b"abc").unwrap();
        let state = NativeScanState::default();
        let scan = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        assert!(wait_finished(&state, scan.scan_id).complete);
        fs::write(fixture.0.join("third.txt"), b"modified").unwrap();
        let job = state.start_duplicates(scan.scan_id).unwrap();
        let start = Instant::now();
        let summary = loop {
            let result = state.duplicate_summary(job.job_id).unwrap();
            if result.status != "running" {
                break result;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(!summary.complete);
        assert_eq!(summary.group_count, 1);
        assert!(state
            .review_duplicate_group(job.job_id, 0, Some(0), true)
            .is_err());
        assert_eq!(fs::read(fixture.0.join("third.txt")).unwrap(), b"modified");
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn fileforge_edit_invalidates_live_ids_even_if_effect_is_uncertain() {
        use crate::{
            fileforge_live::{AnalysisOrigin, NativeFileForgeState},
            fileforge_search::{NativeFileForgeSearchState, SearchQuery},
        };
        let fixture = Fixture::new();
        let cache_dir = Fixture::new();
        let db = cache_dir.0.join("scan.sqlite3");
        fs::write(fixture.0.join("copy.txt"), b"abc").unwrap();
        let scans = NativeScanState::default();
        let old = scans
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap()
            .scan_id;
        assert!(wait_finished(&scans, old).complete);
        scans.save_cache(old, &db).unwrap();
        let saved = fs::read(&db).unwrap();
        let ff = NativeFileForgeState::default();
        let root = ff
            .begin_selection()
            .unwrap()
            .finish(&fixture.0, None, &scans)
            .unwrap()
            .root_id;
        let search = NativeFileForgeSearchState::default();
        let scope = search.enable(root.clone(), old, &ff, &scans).unwrap();
        let query = || SearchQuery {
            scope: scope.clone(),
            sort: "path-asc".into(),
            page: 0,
            filters: FileFilters::default(),
        };
        assert_eq!(search.query(query(), 1, &ff, &scans).unwrap().page.total, 2);
        let job = scans.start_duplicates(old).unwrap().job_id;
        let start = Instant::now();
        loop {
            let summary = scans.duplicate_summary(job).unwrap();
            if summary.status != "running" {
                assert!(summary.complete);
                assert_eq!(summary.group_count, 1);
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        scans.review_duplicate_group(job, 0, Some(0), true).unwrap();
        // Pre-effect rejection must preserve the existing observations.
        let pending = scans.begin_selection().unwrap();
        assert!(scans
            .with_fileforge_edit(
                || panic!("busy must refuse before revalidation"),
                || panic!("busy must refuse before effect")
            )
            .is_err());
        drop(pending);
        assert!(scans
            .with_fileforge_edit(
                || Err("prepared identity changed".into()),
                || panic!("invalid identity must not effect")
            )
            .is_err());
        assert!(scans.snapshot(old).unwrap().complete);
        assert!(scans.duplicate_groups(job, 0).unwrap().groups[0]
            .decision
            .is_some());
        // Synthetic kernel-uncertain result: no actual mutation on Linux.
        let (confirmed, invalidated) = scans
            .with_fileforge_edit(
                || Ok(()),
                || {
                    assert!(scans.0.try_lock().is_err(), "effect holds scan exclusion");
                    false
                },
            )
            .unwrap();
        assert!(!confirmed);
        assert_eq!(invalidated.scan_id, Some(old));
        assert_eq!(invalidated.duplicate_job_id, Some(job));
        assert!(scans.snapshot(old).is_err());
        assert!(scans
            .files(old, "path-asc", 0, false, &FileFilters::default())
            .is_err());
        assert!(scans.start_duplicates(old).is_err());
        assert!(scans.duplicate_summary(job).is_err());
        assert!(scans.duplicate_paths(job, 0, 0).is_err());
        assert!(scans.review_duplicate_group(job, 0, None, true).is_err());
        assert!(search.query(query(), 2, &ff, &scans).is_err());
        assert!(search.enable(root, old, &ff, &scans).is_err());
        assert!(ff
            .begin_selection()
            .unwrap()
            .finish(
                &fixture.0,
                Some(AnalysisOrigin::FileResult {
                    scan_id: old,
                    sort: "path-asc".into(),
                    page: 0,
                    large_only: false,
                    filters: FileFilters::default(),
                    row_index: 0,
                }),
                &scans
            )
            .is_err());
        {
            let inner = scans.lock().unwrap();
            assert_eq!(inner.last_id, old);
            assert_eq!(inner.last_duplicate_id, job);
            assert!(inner.latest.is_none() && inner.active.is_none());
            assert!(inner.index.files.is_empty() && inner.index.directories().is_empty());
            assert!(inner.duplicate_result.is_none() && inner.duplicate_decisions.is_empty());
        }
        assert!(scans.snapshot(old + 1).is_err(), "no hidden scan");
        assert_eq!(fs::read(&db).unwrap(), saved, "historical cache unchanged");
        let cached = scans.load_cache(&db).unwrap().unwrap();
        assert!(cached.cached);
        assert_eq!(cached.scan_id, old + 1);
        assert!(scans.start_duplicates(cached.scan_id).is_err());
        let selected = ff
            .begin_selection()
            .unwrap()
            .finish(&fixture.0, None, &scans)
            .unwrap();
        assert!(search
            .enable(selected.root_id, cached.scan_id, &ff, &scans)
            .is_err());
        let explicit = scans
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        assert_eq!(explicit.scan_id, cached.scan_id + 1);
        assert!(wait_finished(&scans, explicit.scan_id).complete);
    }

    #[test]
    fn fileforge_edit_refuses_active_workers_without_cancelling_them() {
        use std::{sync::mpsc, thread};
        let scans = NativeScanState::default();
        let (release, wait) = mpsc::channel();
        let cancel = CancellationToken::default();
        let worker = thread::spawn(move || {
            wait.recv().unwrap();
            ScanReport {
                root: PathBuf::from("fixture"),
                status: ScanStatus::Completed,
                complete: true,
                entries: vec![],
                issues: vec![],
                allocations: vec![],
            }
        });
        {
            let mut inner = scans.lock().unwrap();
            inner.last_id = 1;
            inner.active = Some(ActiveScan {
                id: 1,
                root: "fixture".into(),
                cancel: cancel.clone(),
                worker,
            });
        }
        assert!(scans
            .with_fileforge_edit(|| panic!("active scan"), || panic!("effect"))
            .is_err());
        assert!(!cancel.is_cancelled());
        assert_eq!(scans.snapshot(1).unwrap().status, "running");
        release.send(()).unwrap();
        assert!(wait_finished(&scans, 1).complete);
        let (release, wait) = mpsc::channel();
        let cancel = CancellationToken::default();
        let worker = thread::spawn(move || {
            wait.recv().unwrap();
            diskforge_scanner::DuplicateReport {
                complete: true,
                candidate_count: 0,
                hashed_count: 0,
                groups: vec![],
                issues: vec![],
            }
        });
        {
            let mut inner = scans.lock().unwrap();
            inner.last_duplicate_id = 1;
            inner.duplicate_active = Some(duplicates::ActiveDuplicates {
                id: 1,
                scan_id: 1,
                cancel: cancel.clone(),
                worker,
            });
        }
        assert!(scans
            .with_fileforge_edit(|| panic!("active duplicate"), || panic!("effect"))
            .is_err());
        assert!(!cancel.is_cancelled());
        assert_eq!(scans.duplicate_summary(1).unwrap().status, "running");
        assert!(scans.snapshot(1).unwrap().complete);
        release.send(()).unwrap();
        let start = Instant::now();
        loop {
            if scans.duplicate_summary(1).unwrap().status != "running" {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn exclusive_selection_releases_on_cancel_and_refuses_unknown_ids() {
        let state = NativeScanState::default();
        let permit = state.begin_selection().unwrap();
        assert!(state.begin_selection().is_err());
        assert!(state.snapshot(999).is_err());
        assert!(state.cancel(999).is_err());
        drop(permit); // Picker cancellation
        assert!(state.begin_selection().is_ok());
    }

    #[test]
    fn rejected_selection_releases_slot() {
        let state = NativeScanState::default();
        assert!(state
            .begin_selection()
            .unwrap()
            .start(PathBuf::from("relative"))
            .is_err());
        assert!(state.begin_selection().is_ok());
        #[cfg(windows)]
        {
            assert!(validate_selection(Path::new(r"C:\")).is_err());
            assert!(validate_selection(Path::new(r"\\server\share\folder")).is_err());
        }
        #[cfg(not(windows))]
        {
            assert!(validate_selection(Path::new("/")).is_err());
            assert!(validate_selection(Path::new("/etc")).is_err());
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn synthetic_scan_uses_real_engine_and_discards_old_result() {
        let fixture = Fixture::new();
        let state = NativeScanState::default();
        let first = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        let result = wait_finished(&state, first.scan_id);
        assert_eq!(result.status, "completed");
        assert!(result.complete);
        assert_eq!(result.logical_bytes, Some(3));
        assert_eq!(result.entry_count, 1);
        assert_eq!(result.file_count, 1);
        assert_eq!(result.entries[0].kind, "file");
        let chart = result.visualization.as_ref().unwrap();
        assert_eq!(chart.folders.len(), 1);
        assert_eq!(chart.folders[0].logical_bytes, Some(3));
        assert_eq!(chart.types[0].label, ".txt");
        let files = state
            .files(
                first.scan_id,
                "size-desc",
                0,
                false,
                &FileFilters::default(),
            )
            .unwrap();
        assert_eq!(files.total, 1);
        assert_eq!(files.files[0].size, Some(3));
        assert_eq!(fs::read(fixture.0.join("a.txt")).unwrap(), b"abc");
        state.cancel(first.scan_id).unwrap(); // idempotent on completed scan
        let next = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        assert_ne!(first.scan_id, next.scan_id);
        assert!(state.snapshot(first.scan_id).is_err());
        assert!(state
            .files(
                first.scan_id,
                "size-desc",
                0,
                false,
                &FileFilters::default()
            )
            .is_err());
        let _ = wait_finished(&state, next.scan_id);
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn cache_restore_has_original_age_and_never_rescans_until_new_selection() {
        let fixture = Fixture::new();
        let db_fixture = Fixture::new();
        let db = db_fixture.0.join("scan.sqlite3");
        let state = NativeScanState::default();
        let scan = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        let original = wait_finished(&state, scan.scan_id);
        assert!(original.complete);
        assert!(state.save_cache(999, &db).is_err());
        state.save_cache(scan.scan_id, &db).unwrap();
        fs::write(fixture.0.join("a.txt"), b"larger").unwrap();
        let restored = state.load_cache(&db).unwrap().unwrap();
        assert_ne!(restored.scan_id, scan.scan_id);
        assert!(restored.cached);
        assert!(state.start_duplicates(restored.scan_id).is_err());
        assert_eq!(restored.scanned_at, original.scanned_at);
        assert_eq!(restored.logical_bytes, Some(3));
        assert_eq!(restored.allocated_bytes, None);
        assert_eq!(
            state
                .files(
                    restored.scan_id,
                    "size-desc",
                    0,
                    false,
                    &FileFilters::default()
                )
                .unwrap()
                .total,
            1
        );
        assert!(state.snapshot(scan.scan_id).is_err());
        let next = state
            .begin_selection()
            .unwrap()
            .start(fixture.0.clone())
            .unwrap();
        let fresh = wait_finished(&state, next.scan_id);
        assert_eq!(fresh.logical_bytes, Some(6));
        assert!(!fresh.cached);
        state.clear_cache(&db).unwrap();
        assert!(state.load_cache(&db).unwrap().is_none());
        assert_eq!(fs::read(fixture.0.join("a.txt")).unwrap(), b"larger");
    }

    #[test]
    fn pending_empty_and_snapshot_samples_bounded_and_safe() {
        let running = ScanSnapshot::running(1, "demo".into());
        assert_eq!(running.logical_bytes, None);
        assert_eq!(running.entry_count, 0);
        let entries = (0..110)
            .map(|i| Entry {
                path: format!("demo/{i}"),
                kind: EntryKind::File,
                mtime: None,
                size: Some(if i == 0 { JS_MAX + 1 } else { 1 }),
            })
            .collect();
        let issues = (0..115)
            .map(|i| ScanIssue {
                path: format!("demo/denied-{i}").into(),
                kind: ScanIssueKind::PermissionDenied,
            })
            .collect();
        let report = ScanReport {
            root: "demo".into(),
            status: ScanStatus::Completed,
            complete: false,
            entries,
            issues,
            allocations: Vec::new(),
        };
        let snapshot = ScanSnapshot::from_report(1, "demo".into(), report);
        assert_eq!(snapshot.entry_count, 110);
        assert_eq!(snapshot.file_count, 110);
        assert_eq!(snapshot.entries.len(), 100);
        assert_eq!(snapshot.issues.len(), 100);
        assert_eq!(snapshot.issue_count, 117);
        assert!(!snapshot.complete);
        assert_eq!(snapshot.logical_bytes, None);
        assert_eq!(snapshot.entries[0].size, None);
        assert_eq!(js_number(JS_MAX), Some(JS_MAX));
    }

    #[test]
    fn poisoned_mutex_fails_closed() {
        let state = NativeScanState::default();
        let other = state.clone();
        let _ = std::thread::spawn(move || {
            let _guard = other.0.lock().unwrap();
            panic!("intentional test poison");
        })
        .join();
        assert!(state.begin_selection().is_err());
        assert!(state.snapshot(1).is_err());
        assert!(state.cancel(1).is_err());
    }
}

pub mod fileforge;
pub mod fileforge_edits;
pub mod fileforge_live;
pub mod fileforge_search;
pub mod fileforge_session;
pub mod fileforge_session_fixture;
