use crate::js_number;
use diskforge_domain::{Entry, EntryKind, SizeTotals};
use diskforge_scanner::ScanReport;
use serde::{Deserialize, Serialize};
use std::path::Path;

const BLOCK_LIMIT: usize = 30;
const PAGE_SIZE: usize = 100;
const LARGE_BYTES: u64 = 1_000_000_000;

#[derive(Clone, Debug, Serialize)]
pub struct VisualBlock {
    pub label: String,
    pub path: Option<String>,
    pub file_count: usize,
    pub logical_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Visualization {
    pub folders: Vec<VisualBlock>,
    pub types: Vec<VisualBlock>,
}

fn block(label: String, path: Option<String>, totals: SizeTotals) -> VisualBlock {
    VisualBlock {
        label,
        path,
        file_count: totals.file_count,
        logical_bytes: totals.logical_bytes().and_then(js_number),
    }
}

fn bounded_blocks(mut blocks: Vec<VisualBlock>) -> Vec<VisualBlock> {
    blocks.sort_by(|a, b| {
        b.logical_bytes
            .cmp(&a.logical_bytes)
            .then_with(|| a.label.cmp(&b.label))
    });
    if blocks.len() > BLOCK_LIMIT {
        let others = blocks.split_off(BLOCK_LIMIT);
        let count = others.len();
        blocks.push(VisualBlock {
            label: format!("Autres ({count})"),
            path: None,
            file_count: others.iter().map(|b| b.file_count).sum(),
            logical_bytes: others
                .iter()
                .try_fold(0u64, |sum, b| sum.checked_add(b.logical_bytes?))
                .and_then(js_number),
        });
    }
    blocks
}

pub fn build(report: &ScanReport) -> Option<Visualization> {
    let groups = report.aggregates().ok()?;
    let root = &report.root;
    // A partition of the observed root: immediate directories and direct files,
    // never both a parent and one of its descendants.
    let mut folders: Vec<_> = groups
        .folders
        .into_iter()
        .filter(|f| f.path.parent() == Some(root.as_path()))
        .map(|f| {
            let name = f.path.file_name()?.to_str()?.to_owned();
            let path = f.path.to_str()?.to_owned();
            Some(block(name, Some(path), f.totals))
        })
        .collect::<Option<_>>()?;
    let direct_files: Vec<_> = report
        .entries
        .iter()
        .filter(|e| {
            e.kind == EntryKind::File && Path::new(&e.path).parent() == Some(root.as_path())
        })
        .collect();
    if !direct_files.is_empty() {
        folders.push(VisualBlock {
            label: "Fichiers à la racine".into(),
            path: root.to_str().map(str::to_owned),
            file_count: direct_files.len(),
            logical_bytes: direct_files
                .iter()
                .try_fold(0u64, |sum, e| sum.checked_add(e.size?))
                .and_then(js_number),
        });
    }
    let types = groups
        .types
        .into_iter()
        .map(|t| {
            block(
                t.extension
                    .map_or("Sans extension".into(), |ext| format!(".{ext}")),
                None,
                t.totals,
            )
        })
        .collect();
    Some(Visualization {
        folders: bounded_blocks(folders),
        types: bounded_blocks(types),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct IndexedFile {
    pub path: String,
    pub size: Option<u64>,
    pub mtime: Option<i64>,
}

impl From<&Entry> for IndexedFile {
    fn from(entry: &Entry) -> Self {
        Self {
            path: entry.path.clone(),
            size: entry.size.and_then(js_number),
            mtime: entry
                .mtime
                .filter(|seconds| seconds.unsigned_abs() <= 9_007_199_254_740_991),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct FilePage {
    pub scan_id: u64,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
    pub files: Vec<IndexedFile>,
}

/// Filters operate only on metadata already observed by the scanner.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FileFilters {
    pub extension: Option<String>,
    pub no_extension: bool,
    pub path_contains: Option<String>,
    pub modified_from: Option<i64>,
    pub modified_before: Option<i64>,
}

impl FileFilters {
    fn normalized(&self) -> Result<Self, String> {
        let extension = self
            .extension
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.strip_prefix('.').unwrap_or(s).to_lowercase());
        if extension.as_ref().is_some_and(|s| {
            s.is_empty()
                || s.chars().count() > 128
                || s.chars()
                    .any(|c| c.is_control() || matches!(c, '.' | '/' | '\\' | ':'))
        }) || (self.no_extension && extension.is_some())
        {
            return Err("Extension invalide.".into());
        }
        let path_contains = self
            .path_contains
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        if path_contains
            .as_ref()
            .is_some_and(|s| s.chars().count() > 256 || s.chars().any(char::is_control))
        {
            return Err("Recherche de chemin invalide.".into());
        }
        let from = self.modified_from;
        let before = self.modified_before;
        if [from, before]
            .into_iter()
            .flatten()
            .any(|s| !(0..=253_402_300_800).contains(&s))
            || from.zip(before).is_some_and(|(start, end)| start >= end)
        {
            return Err("Période de modification invalide.".into());
        }
        Ok(Self {
            extension,
            no_extension: self.no_extension,
            path_contains,
            modified_from: from,
            modified_before: before,
        })
    }

    fn matches(&self, file: &IndexedFile) -> bool {
        let extension = Path::new(&file.path)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|s| !s.is_empty());
        if self.no_extension && extension.is_some() {
            return false;
        }
        if self
            .extension
            .as_ref()
            .is_some_and(|wanted| !extension.is_some_and(|actual| actual.to_lowercase() == *wanted))
        {
            return false;
        }
        if self
            .path_contains
            .as_ref()
            .is_some_and(|query| !file.path.to_lowercase().contains(query))
        {
            return false;
        }
        if let Some(from) = self.modified_from {
            if !file.mtime.is_some_and(|time| time >= from) {
                return false;
            }
        }
        if let Some(before) = self.modified_before {
            if !file.mtime.is_some_and(|time| time < before) {
                return false;
            }
        }
        true
    }
}

fn ascending_unknown_last<T: Ord>(a: Option<T>, b: Option<T>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

pub(super) fn page_files(
    id: u64,
    files: &[IndexedFile],
    sort: &str,
    page: usize,
    large_only: bool,
    filters: &FileFilters,
) -> Result<FilePage, String> {
    page_files_scoped(id, files, sort, page, large_only, filters, |_| true)
}

/// Reuse exactly the same filter, sort and pagination engine for native
/// metadata scopes without building a second index.
pub(super) fn page_files_scoped(
    id: u64,
    files: &[IndexedFile],
    sort: &str,
    page: usize,
    large_only: bool,
    filters: &FileFilters,
    include: impl Fn(&IndexedFile) -> bool,
) -> Result<FilePage, String> {
    if !matches!(
        sort,
        "size-desc" | "size-asc" | "path-asc" | "path-desc" | "date-asc" | "date-desc"
    ) {
        return Err("Tri non pris en charge.".into());
    }
    let filters = filters.normalized()?;
    let start = page.checked_mul(PAGE_SIZE).ok_or("Page invalide.")?;
    let mut matches: Vec<_> = files
        .iter()
        .filter(|f| {
            include(f)
                && (!large_only || f.size.is_some_and(|s| s > LARGE_BYTES))
                && filters.matches(f)
        })
        .collect();
    matches.sort_unstable_by(|a, b| compare_files(sort, a, b));
    let total = matches.len();
    let files = matches
        .into_iter()
        .skip(start)
        .take(PAGE_SIZE)
        .cloned()
        .collect();
    Ok(FilePage {
        scan_id: id,
        total,
        page,
        page_size: PAGE_SIZE,
        files,
    })
}

fn compare_files(sort: &str, a: &IndexedFile, b: &IndexedFile) -> std::cmp::Ordering {
    let primary = match sort {
        "size-desc" => b.size.cmp(&a.size),
        "size-asc" => ascending_unknown_last(a.size, b.size),
        "date-asc" => ascending_unknown_last(a.mtime, b.mtime),
        "date-desc" => b.mtime.cmp(&a.mtime),
        "path-desc" => b.path.cmp(&a.path),
        _ => a.path.cmp(&b.path),
    };
    primary.then_with(|| a.path.cmp(&b.path))
}

/// Same filters and ordering as the ordinary scan projection. Checkpoints
/// during filtering, bounded sorts, merges and materialisation allow the
/// native job to stop and discard *all* partial results, not just hide them.
pub(super) fn page_files_scoped_cancellable(
    id: u64,
    files: &[IndexedFile],
    sort: &str,
    page: usize,
    filters: &FileFilters,
    include: impl Fn(&IndexedFile) -> bool,
    check: impl Fn() -> Result<(), String>,
) -> Result<FilePage, String> {
    const CHUNK: usize = 512;
    // The scanner's absolute entry limit is 1,000,000; do not allow
    // this projection to exceed it, even with an invalid internal index.
    const MAX_ROWS: usize = 1_000_000;
    check()?;
    if files.len() > MAX_ROWS {
        return Err("Index de recherche trop volumineux.".into());
    }
    if !matches!(
        sort,
        "size-desc" | "size-asc" | "path-asc" | "path-desc" | "date-asc" | "date-desc"
    ) {
        return Err("Tri non pris en charge.".into());
    }
    let filters = filters.normalized()?;
    let start = page.checked_mul(PAGE_SIZE).ok_or("Page invalide.")?;
    let mut matched = Vec::new();
    matched
        .try_reserve_exact(files.len())
        .map_err(|_| "Mémoire de recherche indisponible.")?;
    for file in files {
        check()?;
        if include(file) && filters.matches(file) {
            matched.push(file);
        }
    }
    // Never call a fallible comparator from std::sort: a cancellation would
    // violate ordering. Each short sort is bounded; merge runs incrementally.
    for run in matched.chunks_mut(CHUNK) {
        check()?;
        run.sort_unstable_by(|a, b| compare_files(sort, a, b));
        check()?;
    }
    if matched.len() > CHUNK {
        let mut scratch = Vec::new();
        scratch
            .try_reserve_exact(matched.len())
            .map_err(|_| "Mémoire de recherche indisponible.")?;
        let mut width = CHUNK;
        while width < matched.len() {
            check()?;
            scratch.clear();
            for run in matched.chunks(width.saturating_mul(2)) {
                let (low, high) = run.split_at(width.min(run.len()));
                let (mut l, mut h) = (0, 0);
                while l < low.len() || h < high.len() {
                    check()?;
                    if h == high.len()
                        || (l < low.len() && !compare_files(sort, low[l], high[h]).is_gt())
                    {
                        scratch.push(low[l]);
                        l += 1;
                    } else {
                        scratch.push(high[h]);
                        h += 1;
                    }
                }
            }
            std::mem::swap(&mut matched, &mut scratch);
            width = width.saturating_mul(2);
        }
    }
    let total = matched.len();
    let mut page_files = Vec::new();
    for file in matched.into_iter().skip(start).take(PAGE_SIZE) {
        check()?;
        page_files.push(file.clone());
    }
    check()?;
    Ok(FilePage {
        scan_id: id,
        total,
        page,
        page_size: PAGE_SIZE,
        files: page_files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellable_projection_matches_existing_order_for_multiple_runs() {
        let rows: Vec<_> = (0..1600)
            .rev()
            .map(|i| IndexedFile {
                path: format!("root/dir-{:02}/{i:04}.txt", i % 23),
                size: (i % 7 != 0).then_some((i % 39) as u64),
                mtime: (i % 3 != 0).then_some((i % 20) as i64),
            })
            .collect();
        let filters = FileFilters::default();
        for sort in [
            "size-desc",
            "size-asc",
            "path-asc",
            "path-desc",
            "date-asc",
            "date-desc",
        ] {
            for page in [0, 5, 15, 16] {
                let expected = page_files(1, &rows, sort, page, false, &filters).unwrap();
                let actual = page_files_scoped_cancellable(
                    1,
                    &rows,
                    sort,
                    page,
                    &filters,
                    |_| true,
                    || Ok(()),
                )
                .unwrap();
                assert_eq!(
                    serde_json::to_value(expected).unwrap(),
                    serde_json::to_value(actual).unwrap()
                );
            }
        }
        let calls = std::cell::Cell::new(0);
        // Initial guard + 1600 filtering checks + 8 chunk guards; issue
        // cancellation inside a merge, after all filtering and chunk sorting.
        let error = page_files_scoped_cancellable(
            1,
            &rows,
            "path-asc",
            0,
            &filters,
            |_| true,
            || {
                calls.set(calls.get() + 1);
                if calls.get() == 1650 {
                    Err("annulé".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(error, "annulé");
        assert_eq!(calls.get(), 1650);
        let calls = std::cell::Cell::new(0);
        assert!(page_files_scoped_cancellable(
            1,
            &rows,
            "path-asc",
            0,
            &filters,
            |_| true,
            || {
                calls.set(calls.get() + 1);
                if calls.get() == 5 {
                    Err("annulé".into())
                } else {
                    Ok(())
                }
            }
        )
        .is_err());
        assert_eq!(calls.get(), 5);
    }

    #[test]
    fn size_order_and_pagination_use_all_rows() {
        let rows: Vec<_> = (0..150)
            .map(|i| IndexedFile {
                path: format!("root/{i}.bin"),
                size: Some(i),
                mtime: None,
            })
            .collect();
        let first = page_files(1, &rows, "size-desc", 0, false, &FileFilters::default()).unwrap();
        assert_eq!(first.total, 150);
        assert_eq!(first.files.len(), 100);
        assert_eq!(first.files[0].size, Some(149));
        let next = page_files(1, &rows, "size-desc", 1, false, &FileFilters::default()).unwrap();
        assert_eq!(next.files[0].size, Some(49));
        assert_eq!(next.files.len(), 50);
        assert!(page_files(1, &rows, "wrong", 0, false, &FileFilters::default()).is_err());
        assert_eq!(
            page_files(1, &rows, "size-desc", 0, true, &FileFilters::default())
                .unwrap()
                .total,
            0
        );
    }

    #[test]
    fn threshold_is_strict_and_unknown_is_not_zero() {
        let rows = [
            IndexedFile {
                path: "a".into(),
                size: None,
                mtime: None,
            },
            IndexedFile {
                path: "b".into(),
                size: Some(LARGE_BYTES),
                mtime: None,
            },
            IndexedFile {
                path: "c".into(),
                size: Some(LARGE_BYTES + 1),
                mtime: None,
            },
        ];
        let large = page_files(1, &rows, "size-desc", 0, true, &FileFilters::default()).unwrap();
        assert_eq!(large.total, 1);
        assert_eq!(large.files[0].path, "c");
        let all = page_files(1, &rows, "size-asc", 0, false, &FileFilters::default()).unwrap();
        assert_eq!(all.files[2].size, None);
    }

    #[test]
    fn search_combines_extension_date_path_and_all_pages() {
        let mut rows: Vec<_> = (0..110)
            .map(|i| IndexedFile {
                path: format!("root/other/{i}.bin"),
                size: Some(1),
                mtime: Some(100),
            })
            .collect();
        rows.extend([
            IndexedFile {
                path: "root/Docs/alpha.TXT".into(),
                size: Some(9),
                mtime: Some(100),
            },
            IndexedFile {
                path: "root/Docs/beta.txt".into(),
                size: Some(8),
                mtime: Some(200),
            },
            IndexedFile {
                path: "root/Docs/old.txt".into(),
                size: Some(5),
                mtime: Some(99),
            },
            IndexedFile {
                path: "root/Docs/undated.txt".into(),
                size: Some(3),
                mtime: None,
            },
            IndexedFile {
                path: "root/Docs/.hidden".into(),
                size: Some(3),
                mtime: None,
            },
        ]);
        let filtered = FileFilters {
            extension: Some(".TxT".into()),
            path_contains: Some("DOCS".into()),
            modified_from: Some(100),
            modified_before: Some(200),
            ..FileFilters::default()
        };
        let page = page_files(1, &rows, "size-desc", 0, false, &filtered).unwrap();
        assert_eq!(page.total, 1);
        assert!(page.files[0].path.ends_with("alpha.TXT"));
        let without_dates = FileFilters {
            modified_from: None,
            modified_before: None,
            ..filtered
        };
        let page = page_files(1, &rows, "date-desc", 0, false, &without_dates).unwrap();
        assert_eq!(page.total, 4);
        assert!(page.files[0].path.ends_with("beta.txt"));
        assert_eq!(page.files.last().unwrap().mtime, None);
        let no_ext = FileFilters {
            no_extension: true,
            ..FileFilters::default()
        };
        assert_eq!(
            page_files(1, &rows, "path-asc", 0, false, &no_ext)
                .unwrap()
                .total,
            1
        );
    }

    #[test]
    fn invalid_filters_are_refused_instead_of_silently_ignored() {
        for filter in [
            FileFilters {
                extension: Some("../txt".into()),
                ..FileFilters::default()
            },
            FileFilters {
                extension: Some("txt".into()),
                no_extension: true,
                ..FileFilters::default()
            },
            FileFilters {
                modified_from: Some(200),
                modified_before: Some(100),
                ..FileFilters::default()
            },
            FileFilters {
                modified_from: Some(-1),
                ..FileFilters::default()
            },
            FileFilters {
                path_contains: Some("a".repeat(257)),
                ..FileFilters::default()
            },
        ] {
            assert!(page_files(1, &[], "size-desc", 0, false, &filter).is_err());
        }
    }
}
