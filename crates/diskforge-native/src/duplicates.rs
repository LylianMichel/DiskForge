//! Bounded IPC views over the read-only hash worker.
use crate::{js_number, NativeScanState};
use diskforge_domain::{Entry, EntryKind, ScanStatus};
use diskforge_scanner::{
    verify_duplicates, CancellationToken, DuplicateReport, HashLimits, ScanReport,
};
use serde::Serialize;
use std::{path::PathBuf, thread::JoinHandle};

const GROUPS_PER_PAGE: usize = 20;
const PATHS_PER_PAGE: usize = 50;

pub(crate) struct ActiveDuplicates {
    pub id: u64,
    pub scan_id: u64,
    pub cancel: CancellationToken,
    pub worker: JoinHandle<DuplicateReport>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateSummary {
    pub job_id: u64,
    pub scan_id: u64,
    pub status: &'static str,
    pub complete: bool,
    pub candidate_count: usize,
    pub hashed_count: usize,
    pub group_count: usize,
    pub issue_count: usize,
    pub issues: Vec<String>,
}
/// In-memory review only; never authorizes or schedules filesystem operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupDecision {
    pub group_index: usize,
    /// None means explicitly retain all paths; Some selects a preferred copy.
    pub keep_index: Option<usize>,
}
#[derive(Clone, Debug, Serialize)]
pub struct GroupItem {
    pub group_index: usize,
    pub size: Option<u64>,
    pub sha256: String,
    pub path_count: usize,
    pub decision: Option<GroupDecision>,
}
#[derive(Clone, Debug, Serialize)]
pub struct DuplicatePage {
    pub job_id: u64,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
    pub groups: Vec<GroupItem>,
}
#[derive(Clone, Debug, Serialize)]
pub struct DuplicatePaths {
    pub job_id: u64,
    pub group_index: usize,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
    pub paths: Vec<String>,
}

fn summary(
    job_id: u64,
    scan_id: u64,
    result: Option<&Result<DuplicateReport, ()>>,
) -> DuplicateSummary {
    let mut s = DuplicateSummary {
        job_id,
        scan_id,
        status: "running",
        complete: false,
        candidate_count: 0,
        hashed_count: 0,
        group_count: 0,
        issue_count: 0,
        issues: vec![],
    };
    if let Some(result) = result {
        match result {
            Ok(report) => {
                s.status = "completed";
                s.complete = report.complete;
                s.candidate_count = report.candidate_count;
                s.hashed_count = report.hashed_count;
                s.group_count = report.groups.len();
                s.issue_count = report.issues.len();
                s.issues = report
                    .issues
                    .iter()
                    .take(20)
                    .map(|issue| format!("{:?} : {}", issue.kind, issue.path))
                    .collect();
            }
            Err(_) => {
                s.status = "failed";
                s.issue_count = 1;
                s.issues.push("Vérification interrompue.".into());
            }
        }
    }
    s
}

impl NativeScanState {
    /// A renderer only supplies the ID of an explicitly selected, fresh native scan.
    pub fn start_duplicates(&self, scan_id: u64) -> Result<DuplicateSummary, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if inner.active.is_some() || inner.selecting || inner.duplicate_active.is_some() {
            return Err("Une opération est déjà en cours.".into());
        }
        let snapshot = inner
            .latest
            .as_ref()
            .filter(|s| s.scan_id == scan_id && s.status == "completed" && !s.cached)
            .ok_or("Effectuez d'abord un nouveau scan natif du dossier.")?;
        if !PathBuf::from(&snapshot.root)
            .components()
            .any(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err("Choisissez explicitement un sous-dossier à vérifier ; le volume ne permet pas de lire les contenus.".into());
        }
        let report = ScanReport {
            root: PathBuf::from(&snapshot.root),
            status: ScanStatus::Completed,
            complete: snapshot.complete,
            entries: inner
                .index
                .files
                .iter()
                .map(|file| Entry {
                    path: file.path.clone(),
                    size: file.size,
                    mtime: file.mtime,
                    kind: EntryKind::File,
                })
                .collect(),
            issues: vec![],
            allocations: vec![],
        };
        // Cached roots are never accepted; re-open and validate the user's native selection in the worker.
        let job_id = inner
            .last_duplicate_id
            .checked_add(1)
            .and_then(js_number)
            .ok_or("Nombre maximal de vérifications atteint.")?;
        let cancel = CancellationToken::default();
        let worker_cancel = cancel.clone();
        let worker = std::thread::Builder::new()
            .name("diskforge-hash".into())
            .spawn(move || verify_duplicates(&report, HashLimits::default(), &worker_cancel))
            .map_err(|_| "Impossible de démarrer la vérification.")?;
        inner.last_duplicate_id = job_id;
        inner.duplicate_result = None;
        inner.duplicate_decisions.clear();
        inner.duplicate_active = Some(ActiveDuplicates {
            id: job_id,
            scan_id,
            cancel,
            worker,
        });
        Ok(summary(job_id, scan_id, None))
    }

    pub fn duplicate_summary(&self, job_id: u64) -> Result<DuplicateSummary, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if let Some(job) = inner.duplicate_active.as_ref().filter(|j| j.id == job_id) {
            return Ok(summary(job.id, job.scan_id, None));
        }
        let (id, scan_id, result) = inner
            .duplicate_result
            .as_ref()
            .filter(|(id, _, _)| *id == job_id)
            .ok_or("Vérification inconnue ou obsolète.")?;
        Ok(summary(*id, *scan_id, Some(result)))
    }

    pub fn cancel_duplicates(&self, job_id: u64) -> Result<(), String> {
        let mut inner = self.lock()?;
        inner.refresh();
        if let Some(job) = inner.duplicate_active.as_ref().filter(|j| j.id == job_id) {
            job.cancel.cancel();
            return Ok(());
        }
        if inner
            .duplicate_result
            .as_ref()
            .is_some_and(|(id, _, _)| *id == job_id)
        {
            return Ok(());
        }
        Err("Vérification inconnue ou obsolète.".into())
    }

    pub fn duplicate_groups(&self, job_id: u64, page: usize) -> Result<DuplicatePage, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        let (_, _, result) = inner
            .duplicate_result
            .as_ref()
            .filter(|(id, _, _)| *id == job_id)
            .ok_or("Vérification indisponible.")?;
        let report = result.as_ref().map_err(|_| "Vérification interrompue.")?;
        let start = page.checked_mul(GROUPS_PER_PAGE).ok_or("Page invalide.")?;
        if start > report.groups.len() {
            return Err("Page invalide.".into());
        }
        Ok(DuplicatePage {
            job_id,
            total: report.groups.len(),
            page,
            page_size: GROUPS_PER_PAGE,
            groups: report
                .groups
                .iter()
                .enumerate()
                .skip(start)
                .take(GROUPS_PER_PAGE)
                .map(|(index, group)| GroupItem {
                    group_index: index,
                    size: js_number(group.size),
                    sha256: group.sha256.clone(),
                    path_count: group.paths.len(),
                    decision: inner.duplicate_decisions.get(&index).cloned(),
                })
                .collect(),
        })
    }

    /// Confirm only a decision in the current complete report. No path supplied
    /// by the renderer and no modification of the filesystem, now or later.
    pub fn review_duplicate_group(
        &self,
        job_id: u64,
        group_index: usize,
        keep_index: Option<usize>,
        confirmed: bool,
    ) -> Result<GroupDecision, String> {
        if !confirmed {
            return Err("Confirmez explicitement la décision de ce groupe.".into());
        }
        let mut inner = self.lock()?;
        inner.refresh();
        let (_, _, report) = inner
            .duplicate_result
            .as_ref()
            .filter(|(id, _, _)| *id == job_id)
            .ok_or("Vérification obsolète.")?;
        let report = report.as_ref().map_err(|_| "Vérification interrompue.")?;
        if !report.complete {
            return Err("Une vérification complète est requise pour valider un groupe.".into());
        }
        let group = report.groups.get(group_index).ok_or("Groupe inconnu.")?;
        if group.paths.len() < 2 || keep_index.is_some_and(|index| index >= group.paths.len()) {
            return Err("Copie à conserver invalide.".into());
        }
        let decision = GroupDecision {
            group_index,
            keep_index,
        };
        inner
            .duplicate_decisions
            .insert(group_index, decision.clone());
        Ok(decision)
    }

    pub fn duplicate_paths(
        &self,
        job_id: u64,
        group_index: usize,
        page: usize,
    ) -> Result<DuplicatePaths, String> {
        let mut inner = self.lock()?;
        inner.refresh();
        let (_, _, result) = inner
            .duplicate_result
            .as_ref()
            .filter(|(id, _, _)| *id == job_id)
            .ok_or("Vérification indisponible.")?;
        let group = result
            .as_ref()
            .ok()
            .and_then(|report| report.groups.get(group_index))
            .ok_or("Groupe inconnu.")?;
        let start = page.checked_mul(PATHS_PER_PAGE).ok_or("Page invalide.")?;
        if start > group.paths.len() {
            return Err("Page invalide.".into());
        }
        Ok(DuplicatePaths {
            job_id,
            group_index,
            total: group.paths.len(),
            page,
            page_size: PATHS_PER_PAGE,
            paths: group
                .paths
                .iter()
                .skip(start)
                .take(PATHS_PER_PAGE)
                .cloned()
                .collect(),
        })
    }
}
