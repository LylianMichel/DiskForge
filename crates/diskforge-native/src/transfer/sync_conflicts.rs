//! P14-025. Read-only conflict observations over actual complete manifests and
//! previously recorded equal states. No file or index writes, no apply plan.
use super::{
    directory_verify::{DirectoryManifest, ManifestEntry},
    sync_preview::manifest_pairs,
    sync_versions::HistoryReader,
};
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::{
    path::Path,
    time::{Duration, Instant},
};
const MAX_PREVIEW: usize = 100;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    SourceChanged,
    DestinationChanged,
    ConcurrentChange,
    SourceAbsent,
    DestinationAbsent,
    StructuralConflict,
    Indeterminate,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConflictObservation {
    pub kind: ConflictKind,
    pub source: Option<String>,
    pub destination: Option<String>,
    pub base_revision: Option<u64>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ConflictReport {
    pub source_entries: usize,
    pub destination_entries: usize,
    pub equal: usize,
    pub source_changed: usize,
    pub destination_changed: usize,
    pub concurrent_change: usize,
    pub source_absent: usize,
    pub destination_absent: usize,
    pub structural_conflict: usize,
    pub indeterminate: usize,
    pub history_revision: Option<u64>,
    pub preview: Vec<ConflictObservation>,
    pub preview_truncated: bool,
}
impl ConflictReport {
    pub(super) fn analyze(
        db: &Path,
        pair: [u8; 32],
        source: &DirectoryManifest,
        dest: &DirectoryManifest,
        cancel: &CancellationToken,
    ) -> Result<Self, String> {
        if cancel.is_cancelled() {
            return Err("Analyse des conflits annulée.".into());
        }
        let started = Instant::now();
        let history = HistoryReader::read(db, pair)?;
        let mut result = Self {
            source_entries: source.entries().len(),
            destination_entries: dest.entries().len(),
            history_revision: history.as_ref().map(HistoryReader::revision),
            ..Default::default()
        };
        for (_, (a, b)) in manifest_pairs(source, dest) {
            if cancel.is_cancelled() {
                return Err("Analyse des conflits annulée.".into());
            }
            if started.elapsed() > Duration::from_secs(30) {
                return Err(
                    "Limite de lecture de l'historique atteinte ; aucun résultat complet.".into(),
                );
            }
            let (kind, base_revision) = match (a, b) {
                (Some((an, av)), Some((bn, bv)))
                    if an != bn
                        || matches!(
                            (av, bv),
                            (ManifestEntry::Directory, ManifestEntry::File { .. })
                                | (ManifestEntry::File { .. }, ManifestEntry::Directory)
                        ) =>
                {
                    (ConflictKind::StructuralConflict, None)
                }
                (Some((_, av)), Some((_, bv))) if av == bv => {
                    result.equal += 1;
                    continue;
                }
                _ => {
                    let name = a.or(b).ok_or("Union de manifestes incohérente.")?.0;
                    let evidence = if let Some(h) = &history {
                        h.changes(name, a.map(|x| x.1), b.map(|x| x.1), cancel)?
                    } else {
                        None
                    };
                    match evidence {
                        Some((rev, true, true)) => (ConflictKind::ConcurrentChange, Some(rev)),
                        Some((rev, true, false)) => (
                            if a.is_none() {
                                ConflictKind::SourceAbsent
                            } else {
                                ConflictKind::SourceChanged
                            },
                            Some(rev),
                        ),
                        Some((rev, false, true)) => (
                            if b.is_none() {
                                ConflictKind::DestinationAbsent
                            } else {
                                ConflictKind::DestinationChanged
                            },
                            Some(rev),
                        ),
                        _ => (ConflictKind::Indeterminate, None),
                    }
                }
            };
            match kind {
                ConflictKind::SourceChanged => result.source_changed += 1,
                ConflictKind::DestinationChanged => result.destination_changed += 1,
                ConflictKind::ConcurrentChange => result.concurrent_change += 1,
                ConflictKind::SourceAbsent => result.source_absent += 1,
                ConflictKind::DestinationAbsent => result.destination_absent += 1,
                ConflictKind::StructuralConflict => result.structural_conflict += 1,
                ConflictKind::Indeterminate => result.indeterminate += 1,
            }
            if result.preview.len() < MAX_PREVIEW {
                result.preview.push(ConflictObservation {
                    kind,
                    source: a.map(|x| x.0.to_owned()),
                    destination: b.map(|x| x.0.to_owned()),
                    base_revision,
                });
            } else {
                result.preview_truncated = true;
            }
        }
        if cancel.is_cancelled() {
            return Err("Analyse des conflits annulée.".into());
        }
        if started.elapsed() > Duration::from_secs(30) {
            return Err(
                "Limite de lecture de l’historique atteinte ; aucun résultat complet.".into(),
            );
        }
        Ok(result)
    }
}
