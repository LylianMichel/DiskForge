//! SyncForge's manual local preview over the existing exhaustive manifests.
//! No independent scan authority, persisted paths, IPC effects, or task queue.
use super::directory_verify::{DirectoryManifest, ManifestEntry};
use serde::Serialize;
use std::collections::BTreeMap;

const MAX_PREVIEW: usize = 100;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DifferenceKind {
    SourceOnly,
    DestinationOnly,
    ContentDifferent,
    TypeConflict,
    CaseConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Difference {
    pub kind: DifferenceKind,
    pub source: Option<String>,
    pub destination: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalSyncPreview {
    pub source_entries: usize,
    pub destination_entries: usize,
    pub source_bytes: u64,
    pub destination_bytes: u64,
    pub equal: usize,
    pub source_only: usize,
    pub destination_only: usize,
    pub different: usize,
    pub conflicts: usize,
    pub preview: Vec<Difference>,
    pub preview_truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<super::sync_versions::VersionSummary>,
}

pub(super) fn manifest_pairs<'a>(
    source: &'a DirectoryManifest,
    destination: &'a DirectoryManifest,
) -> BTreeMap<
    String,
    (
        Option<(&'a str, &'a ManifestEntry)>,
        Option<(&'a str, &'a ManifestEntry)>,
    ),
> {
    // Manifests have already refused ambiguous names and case collisions
    // inside each directory. Compare case-folded ASCII paths for cross-tree
    // collisions without converting a name into a destination instruction.
    let mut pairs: BTreeMap<
        String,
        (
            Option<(&str, &ManifestEntry)>,
            Option<(&str, &ManifestEntry)>,
        ),
    > = BTreeMap::new();
    for (path, entry) in source.entries() {
        pairs.entry(path.to_ascii_lowercase()).or_default().0 = Some((path, entry));
    }
    for (path, entry) in destination.entries() {
        pairs.entry(path.to_ascii_lowercase()).or_default().1 = Some((path, entry));
    }
    pairs
}

impl LocalSyncPreview {
    pub(super) fn from_manifests(
        source: &DirectoryManifest,
        destination: &DirectoryManifest,
    ) -> Self {
        let pairs = manifest_pairs(source, destination);
        let mut report = Self {
            source_entries: source.entries().len(),
            destination_entries: destination.entries().len(),
            source_bytes: source.total_bytes(),
            destination_bytes: destination.total_bytes(),
            equal: 0,
            source_only: 0,
            destination_only: 0,
            different: 0,
            conflicts: 0,
            preview: Vec::new(),
            preview_truncated: false,
            history: None,
        };
        for (_, (left, right)) in pairs {
            let kind = match (left, right) {
                (Some((a, _)), Some((b, _))) if a != b => {
                    report.conflicts += 1;
                    DifferenceKind::CaseConflict
                }
                (Some((_, a)), Some((_, b))) if a == b => {
                    report.equal += 1;
                    continue;
                }
                (Some((_, ManifestEntry::Directory)), Some((_, ManifestEntry::File { .. })))
                | (Some((_, ManifestEntry::File { .. })), Some((_, ManifestEntry::Directory))) => {
                    report.conflicts += 1;
                    DifferenceKind::TypeConflict
                }
                (Some(_), Some(_)) => {
                    report.different += 1;
                    DifferenceKind::ContentDifferent
                }
                (Some(_), None) => {
                    report.source_only += 1;
                    DifferenceKind::SourceOnly
                }
                (None, Some(_)) => {
                    report.destination_only += 1;
                    DifferenceKind::DestinationOnly
                }
                (None, None) => unreachable!("nonempty manifest union"),
            };
            if report.preview.len() < MAX_PREVIEW {
                report.preview.push(Difference {
                    kind,
                    source: left.map(|(p, _)| p.to_owned()),
                    destination: right.map(|(p, _)| p.to_owned()),
                });
            } else {
                report.preview_truncated = true;
            }
        }
        report
    }
}
