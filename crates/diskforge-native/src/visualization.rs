use crate::js_number;
use diskforge_domain::{Entry, EntryKind, SizeTotals};
use diskforge_scanner::ScanReport;
use serde::Serialize;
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

pub(super) fn page_files(
    id: u64,
    files: &[IndexedFile],
    sort: &str,
    page: usize,
    large_only: bool,
) -> Result<FilePage, String> {
    if !matches!(sort, "size-desc" | "size-asc" | "path-asc" | "path-desc") {
        return Err("Tri non pris en charge.".into());
    }
    let start = page.checked_mul(PAGE_SIZE).ok_or("Page invalide.")?;
    let mut matches: Vec<_> = files
        .iter()
        .filter(|f| !large_only || f.size.is_some_and(|s| s > LARGE_BYTES))
        .collect();
    matches.sort_unstable_by(|a, b| {
        let primary = match sort {
            "size-desc" => b.size.cmp(&a.size),
            "size-asc" => match (a.size, b.size) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            },
            "path-desc" => b.path.cmp(&a.path),
            _ => a.path.cmp(&b.path),
        };
        primary.then_with(|| a.path.cmp(&b.path))
    });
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn size_order_and_pagination_use_all_rows() {
        let rows: Vec<_> = (0..150)
            .map(|i| IndexedFile {
                path: format!("root/{i}.bin"),
                size: Some(i),
                mtime: None,
            })
            .collect();
        let first = page_files(1, &rows, "size-desc", 0, false).unwrap();
        assert_eq!(first.total, 150);
        assert_eq!(first.files.len(), 100);
        assert_eq!(first.files[0].size, Some(149));
        let next = page_files(1, &rows, "size-desc", 1, false).unwrap();
        assert_eq!(next.files[0].size, Some(49));
        assert_eq!(next.files.len(), 50);
        assert!(page_files(1, &rows, "wrong", 0, false).is_err());
        assert_eq!(page_files(1, &rows, "size-desc", 0, true).unwrap().total, 0);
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
        let large = page_files(1, &rows, "size-desc", 0, true).unwrap();
        assert_eq!(large.total, 1);
        assert_eq!(large.files[0].path, "c");
        let all = page_files(1, &rows, "size-asc", 0, false).unwrap();
        assert_eq!(all.files[2].size, None);
    }
}
