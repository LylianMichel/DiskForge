//! Shared read-only scan/index projections. No filesystem discovery or IPC here.
use crate::{cache::CacheData, visualization, NativeScanState, ScanSnapshot};
use diskforge_domain::{EntryKind, ScanStatus};
use diskforge_scanner::ScanReport;
use visualization::{FileFilters, FilePage, IndexedFile};

/// One completed scan's metadata. The owning NativeScanState replaces this
/// atomically with the corresponding snapshot while holding its existing mutex.
#[derive(Default)]
pub(super) struct ScanIndexData {
    pub(super) files: Vec<IndexedFile>,
    directories: Vec<String>,
}

impl ScanIndexData {
    pub(super) fn directories(&self) -> &[String] {
        &self.directories
    }

    pub(super) fn from_report(report: &ScanReport) -> Self {
        if report.status == ScanStatus::Failed {
            return Self::default();
        }
        let mut data = Self::default();
        for entry in &report.entries {
            match entry.kind {
                EntryKind::File => data.files.push(IndexedFile::from(entry)),
                EntryKind::Directory => data.directories.push(entry.path.clone()),
                _ => {}
            }
        }
        data
    }

    pub(super) fn to_cache_data(&self, snapshot: &ScanSnapshot) -> Result<CacheData, String> {
        if snapshot.entry_count != self.files.len() + self.directories.len() {
            return Err("Certaines entrées ne peuvent pas être enregistrées.".into());
        }
        Ok(CacheData {
            root: snapshot.root.clone(),
            scanned_at: snapshot.scanned_at.ok_or("Date du scan indisponible.")?,
            files: self.files.clone(),
            directories: self.directories.clone(),
        })
    }

    pub(super) fn from_cache(data: CacheData) -> Self {
        Self {
            files: data.files,
            directories: data.directories,
        }
    }
}

/// A metadata-only reader backed by the existing native scanner state. It
/// cannot start a scan, open a path, load a cache or authorize a file operation.
/// It only accepts the current scan identifier; no last-root discovery API.
pub struct ScanIndexReader<'a> {
    state: &'a NativeScanState,
}

impl<'a> ScanIndexReader<'a> {
    pub(super) fn new(state: &'a NativeScanState) -> Self {
        Self { state }
    }

    pub fn snapshot(&self, id: u64) -> Result<ScanSnapshot, String> {
        let mut inner = self.state.lock()?;
        inner.refresh();
        if let Some(active) = &inner.active {
            if active.id == id {
                return Ok(ScanSnapshot::running(id, active.root.clone()));
            }
        }
        inner
            .latest
            .as_ref()
            .filter(|snapshot| snapshot.scan_id == id)
            .cloned()
            .ok_or_else(|| "Identifiant de scan inconnu.".into())
    }

    /// Same bounded pages, sort and filters as the original DiskForge projection.
    /// Partial/cached results remain metadata only; inspect snapshot.complete and
    /// snapshot.cached for provenance. A read does not grant filesystem access.
    pub fn files(
        &self,
        id: u64,
        sort: &str,
        page: usize,
        large_only: bool,
        filters: &FileFilters,
    ) -> Result<FilePage, String> {
        let mut inner = self.state.lock()?;
        inner.refresh();
        if !inner
            .latest
            .as_ref()
            .is_some_and(|s| s.scan_id == id && s.status != "failed")
        {
            return Err("Résultat de scan indisponible.".into());
        }
        visualization::page_files(id, &inner.index.files, sort, page, large_only, filters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ActiveScan;
    use diskforge_scanner::CancellationToken;
    use std::{
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn cancellation_keeps_reader_partial_without_starting_another_scan() {
        let state = NativeScanState::default();
        let token = CancellationToken::default();
        let worker_token = token.clone();
        let worker = thread::spawn(move || {
            // Deterministic worker stand-in; no I/O and no scheduler race against a tiny scan.
            let now = Instant::now();
            while !worker_token.is_cancelled() {
                assert!(now.elapsed() < Duration::from_secs(10));
                thread::sleep(Duration::from_millis(1));
            }
            ScanReport {
                root: PathBuf::from("synthetic"),
                status: ScanStatus::Cancelled,
                complete: false,
                entries: Vec::new(),
                allocations: Vec::new(),
                issues: Vec::new(),
            }
        });
        {
            let mut inner = state.lock().unwrap();
            inner.last_id = 1;
            inner.active = Some(ActiveScan {
                id: 1,
                root: "synthetic".into(),
                cancel: token,
                worker,
            });
        }
        let reader = state.index_reader();
        assert_eq!(reader.snapshot(1).unwrap().status, "running");
        assert!(reader
            .files(1, "size-desc", 0, false, &FileFilters::default())
            .is_err());
        assert!(reader.snapshot(2).is_err());
        assert!(state.begin_selection().is_err());
        state.cancel(1).unwrap();
        let now = Instant::now();
        loop {
            let snapshot = reader.snapshot(1).unwrap();
            if snapshot.status != "running" {
                assert_eq!(snapshot.status, "cancelled");
                assert!(!snapshot.complete);
                break;
            }
            assert!(now.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            reader
                .files(1, "size-desc", 0, false, &FileFilters::default())
                .unwrap()
                .total,
            0
        );
        assert!(state.start_duplicates(1).is_err());
        drop(state.begin_selection().unwrap()); // slot reusable, no native scan started
        assert!(reader.snapshot(2).is_err());
    }
}
