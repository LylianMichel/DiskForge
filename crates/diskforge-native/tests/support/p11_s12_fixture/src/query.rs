//! #117: pure filter/sort/page preparation on synthetic metadata only.
//! Reconstructed after cloud rollback; not a production index, worker or IPC.
use crate::{
    index::{FixtureSnapshot, MetadataRow},
    request::{Provenance, ScopeStamp, FIXTURE_ROW_LIMIT},
};
use std::{cmp::Ordering, collections::BTreeSet};
const PAGE: usize = 100;
const SAFE: u64 = 9_007_199_254_740_991;
const MAX_DATE: i64 = 253_402_300_800;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub literal_name_contains: Option<String>,
    pub extension: Option<String>,
    pub no_extension: bool,
    pub modified_from: Option<i64>,
    pub modified_before: Option<i64>,
    pub min_bytes: Option<u64>,
    pub max_bytes: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    NameAsc,
    SizeAsc,
    SizeDesc,
    DateAsc,
    DateDesc,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    scope: ScopeStamp,
    filters: Filters,
    sort: Sort,
    offset: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub scope: ScopeStamp,
    pub provenance: Provenance,
    pub complete: bool, // completeness of supplied metadata, not disk authority
    pub total_observed: usize,
    pub rows: Vec<MetadataRow>,
    pub next: Option<Cursor>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryError {
    InvalidText,
    InvalidExtension,
    InvalidRange,
    UnsafeInteger,
    Stale,
    InvalidSnapshot,
}
fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
}
impl Filters {
    fn normalize(&self) -> Result<Self, QueryError> {
        let mut f = self.clone();
        let text = f
            .literal_name_contains
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if text.is_some_and(|s| s.chars().count() > 256 || s.chars().any(unsafe_char)) {
            return Err(QueryError::InvalidText);
        }
        f.literal_name_contains = text.map(str::to_lowercase);
        let extension = f
            .extension
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.strip_prefix('.').unwrap_or(s));
        if extension.is_some_and(|s| {
            s.is_empty()
                || s.chars().count() > 128
                || s.chars().any(unsafe_char)
                || s.contains(['.', '/', '\\', ':'])
        }) || (f.no_extension && extension.is_some())
        {
            return Err(QueryError::InvalidExtension);
        }
        f.extension = extension.map(str::to_lowercase);
        if [f.modified_from, f.modified_before]
            .into_iter()
            .flatten()
            .any(|d| !(0..=MAX_DATE).contains(&d))
            || f.modified_from
                .zip(f.modified_before)
                .is_some_and(|(a, b)| a >= b)
            || f.min_bytes.zip(f.max_bytes).is_some_and(|(a, b)| a > b)
        {
            return Err(QueryError::InvalidRange);
        }
        if [f.min_bytes, f.max_bytes]
            .into_iter()
            .flatten()
            .any(|v| v > SAFE)
        {
            return Err(QueryError::UnsafeInteger);
        }
        Ok(f)
    }
    fn matches(&self, row: &MetadataRow) -> bool {
        if self.no_extension && row.extension.is_some() {
            return false;
        }
        if self.extension.as_ref().is_some_and(|want| {
            !row.extension
                .as_ref()
                .is_some_and(|actual| actual.to_lowercase() == *want)
        }) {
            return false;
        }
        if self
            .literal_name_contains
            .as_ref()
            .is_some_and(|q| !row.display_name.to_lowercase().contains(q))
        {
            return false;
        }
        if self
            .modified_from
            .is_some_and(|n| !row.mtime.is_some_and(|t| t >= n))
        {
            return false;
        }
        if self
            .modified_before
            .is_some_and(|n| !row.mtime.is_some_and(|t| t < n))
        {
            return false;
        }
        if self
            .min_bytes
            .is_some_and(|n| !row.size.is_some_and(|v| v >= n))
        {
            return false;
        }
        if self
            .max_bytes
            .is_some_and(|n| !row.size.is_some_and(|v| v <= n))
        {
            return false;
        }
        true
    }
}
fn unknown_last<T: Ord>(a: Option<T>, b: Option<T>, descending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            if descending {
                b.cmp(&a)
            } else {
                a.cmp(&b)
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}
pub fn query_fixture(
    snapshot: &FixtureSnapshot,
    scope: &ScopeStamp,
    filters: &Filters,
    sort: Sort,
    cursor: Option<&Cursor>,
) -> Result<Page, QueryError> {
    if scope != &snapshot.scope || !scope.valid() {
        return Err(QueryError::Stale);
    }
    if snapshot.rows.len() as u64 > FIXTURE_ROW_LIMIT {
        return Err(QueryError::InvalidSnapshot);
    }
    let mut ids = BTreeSet::new();
    if snapshot
        .rows
        .iter()
        .any(|r| !r.valid(scope) || !ids.insert(&r.entry_id))
    {
        return Err(QueryError::InvalidSnapshot);
    }
    let f = filters.normalize()?;
    let offset = if let Some(c) = cursor {
        if &c.scope != scope || c.filters != f || c.sort != sort || c.offset % PAGE != 0 {
            return Err(QueryError::Stale);
        }
        c.offset
    } else {
        0
    };
    let mut matches: Vec<_> = snapshot.rows.iter().filter(|r| f.matches(r)).collect();
    matches.sort_by(|a, b| {
        let first = match sort {
            Sort::NameAsc => a
                .display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase()),
            Sort::SizeAsc => unknown_last(a.size, b.size, false),
            Sort::SizeDesc => unknown_last(a.size, b.size, true),
            Sort::DateAsc => unknown_last(a.mtime, b.mtime, false),
            Sort::DateDesc => unknown_last(a.mtime, b.mtime, true),
        };
        first.then_with(|| a.entry_id.cmp(&b.entry_id))
    });
    let total = matches.len();
    if offset > total {
        return Err(QueryError::Stale);
    }
    let end = offset.saturating_add(PAGE).min(total);
    let next = (end < total).then(|| Cursor {
        scope: scope.clone(),
        filters: f,
        sort,
        offset: end,
    });
    Ok(Page {
        scope: scope.clone(),
        provenance: snapshot.provenance,
        complete: snapshot.complete && snapshot.provenance != Provenance::Partial,
        total_observed: total,
        rows: matches[offset..end].iter().map(|r| (*r).clone()).collect(),
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        exclusions::{DirectoryRef, ExclusionPolicy, PolicyError, ScopedProjection},
        index::IndexError,
    };
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Fixture {
        roots: Vec<Root>,
        directories: Vec<Dir>,
        rows: Vec<Row>,
        queries: Vec<Q>,
        invalid_queries: Vec<Bad>,
    }
    #[derive(Deserialize)]
    struct Root {
        id: String,
        opt_in: bool,
        excluded_parent_ids: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Dir {
        id: String,
        root: String,
        parent: Option<String>,
    }
    #[derive(Deserialize)]
    struct Row {
        id: String,
        root: String,
        parent: Option<String>,
        name: String,
        extension: Option<String>,
        bytes: Option<u64>,
        mtime: Option<i64>,
    }
    #[derive(Deserialize)]
    struct Q {
        id: String,
        scope: String,
        filters: WireFilters,
        expected_ids_sorted_by_id: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Bad {
        id: String,
        scope: String,
        filters: WireFilters,
        expected: String,
    }
    #[derive(Deserialize, Clone, Default)]
    #[serde(default, deny_unknown_fields)]
    struct WireFilters {
        literal_name_contains: Option<String>,
        extension: Option<String>,
        no_extension: bool,
        modified_from: Option<i64>,
        modified_before: Option<i64>,
        min_bytes: Option<u64>,
        max_bytes: Option<u64>,
    }
    impl From<WireFilters> for Filters {
        fn from(x: WireFilters) -> Self {
            Self {
                literal_name_contains: x.literal_name_contains,
                extension: x.extension,
                no_extension: x.no_extension,
                modified_from: x.modified_from,
                modified_before: x.modified_before,
                min_bytes: x.min_bytes,
                max_bytes: x.max_bytes,
            }
        }
    }
    fn scope(root: &str, g: u64) -> ScopeStamp {
        ScopeStamp {
            root_id: root.into(),
            generation: g,
            exclusion_revision: 1,
        }
    }
    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("../fixtures/search-fixture.json")).unwrap()
    }
    fn projection(f: &Fixture, root: &str) -> Option<ScopedProjection> {
        let r = f.roots.iter().find(|r| r.id == root)?;
        let s = scope(root, 1);
        let p = ExclusionPolicy::new_fixture(
            s.clone(),
            f.directories
                .iter()
                .filter(|d| d.root == root)
                .map(|d| DirectoryRef {
                    id: d.id.clone(),
                    root_id: d.root.clone(),
                    parent: d.parent.clone(),
                })
                .collect(),
            r.excluded_parent_ids.clone(),
        )
        .unwrap();
        let mut m = ScopedProjection::new_fixture(p).unwrap();
        if r.opt_in {
            m.enable_fixture(&s).unwrap();
            m.install_fixture(FixtureSnapshot {
                scope: s,
                provenance: Provenance::Live,
                complete: true,
                rows: f
                    .rows
                    .iter()
                    .filter(|row| row.root == root)
                    .map(|row| MetadataRow {
                        root_id: row.root.clone(),
                        entry_id: row.id.clone(),
                        parent_id: row.parent.clone(),
                        display_name: row.name.clone(),
                        extension: row.extension.clone(),
                        size: row.bytes,
                        mtime: row.mtime,
                    })
                    .collect(),
            })
            .unwrap();
        }
        Some(m)
    }
    #[test]
    fn ten_fixture_queries_match_golden_ids() {
        let f = fixture();
        for q in &f.queries {
            let m = projection(&f, &q.scope).unwrap();
            let s = scope(&q.scope, 1);
            let page = query_fixture(
                m.read_fixture(&s).unwrap().unwrap(),
                &s,
                &q.filters.clone().into(),
                Sort::NameAsc,
                None,
            )
            .unwrap();
            let mut ids: Vec<_> = page.rows.iter().map(|r| r.entry_id.clone()).collect();
            ids.sort();
            assert_eq!(ids, q.expected_ids_sorted_by_id, "{}", q.id);
            assert_eq!(page.total_observed, ids.len());
        }
    }
    #[test]
    fn fixture_invalid_queries_and_opt_in_off_refused() {
        let f = fixture();
        for bad in &f.invalid_queries {
            let s = scope(&bad.scope, 1);
            if bad.expected == "reject_unknown_scope" {
                assert!(projection(&f, &bad.scope).is_none());
                continue;
            }
            let m = projection(&f, &bad.scope).unwrap();
            if bad.expected == "index_unavailable_opt_in_off" {
                assert_eq!(
                    m.read_fixture(&s),
                    Err(PolicyError::Index(IndexError::OptInOff))
                );
                continue;
            }
            let got = query_fixture(
                m.read_fixture(&s).unwrap().unwrap(),
                &s,
                &bad.filters.clone().into(),
                Sort::NameAsc,
                None,
            );
            let want = match bad.expected.as_str() {
                "reject_invalid_range" => QueryError::InvalidRange,
                "reject_invalid_filter" | "reject_invalid_extension" => {
                    QueryError::InvalidExtension
                }
                "reject_unsafe_integer" => QueryError::UnsafeInteger,
                _ => panic!("unknown fixture expectation {}", bad.id),
            };
            assert_eq!(got, Err(want), "{}", bad.id);
        }
    }
    fn row(id: &str, name: &str, size: Option<u64>) -> MetadataRow {
        MetadataRow {
            root_id: "R1".into(),
            entry_id: id.into(),
            parent_id: None,
            display_name: name.into(),
            extension: None,
            size,
            mtime: None,
        }
    }
    #[test]
    fn unicode_literal_deterministic_without_authority_normalization() {
        let s = scope("R1", 1);
        let snap = FixtureSnapshot {
            scope: s.clone(),
            provenance: Provenance::Live,
            complete: true,
            rows: vec![
                row("a", "CAFÉ", None),
                row("b", "Cafe\u{301}", None),
                row("c", "Straße", None),
                row("d", "100%_literal", None),
            ],
        };
        let q = |x: &str| {
            query_fixture(
                &snap,
                &s,
                &Filters {
                    literal_name_contains: Some(x.into()),
                    ..Default::default()
                },
                Sort::NameAsc,
                None,
            )
            .unwrap()
            .rows
            .into_iter()
            .map(|r| r.entry_id)
            .collect::<Vec<_>>()
        };
        assert_eq!(q("café"), vec!["a"]);
        assert_eq!(q("Cafe\u{301}"), vec!["b"]);
        assert!(q("STRASSE").is_empty());
        assert_eq!(q("%_"), vec!["d"]);
        assert_eq!(
            query_fixture(
                &snap,
                &s,
                &Filters {
                    literal_name_contains: Some("a\u{202e}".into()),
                    ..Default::default()
                },
                Sort::NameAsc,
                None
            ),
            Err(QueryError::InvalidText)
        );
    }
    #[test]
    fn stable_page_cursor_requires_same_scope_filter_sort_and_unknown_last() {
        let s = scope("R1", 1);
        let rows = (0..205)
            .map(|n| {
                row(
                    &format!("r{n:03}"),
                    "same",
                    if n == 204 { None } else { Some(1) },
                )
            })
            .collect();
        let snap = FixtureSnapshot {
            scope: s.clone(),
            provenance: Provenance::Cached,
            complete: true,
            rows,
        };
        let f = Filters::default();
        let p1 = query_fixture(&snap, &s, &f, Sort::SizeDesc, None).unwrap();
        assert_eq!(p1.rows.len(), 100);
        assert_eq!(p1.provenance, Provenance::Cached);
        assert_eq!(p1.rows.first().unwrap().entry_id, "r000");
        let p2 = query_fixture(&snap, &s, &f, Sort::SizeDesc, p1.next.as_ref()).unwrap();
        let p3 = query_fixture(&snap, &s, &f, Sort::SizeDesc, p2.next.as_ref()).unwrap();
        assert_eq!(p2.rows[0].entry_id, "r100");
        assert_eq!(p3.rows.last().unwrap().entry_id, "r204");
        assert_eq!(p3.rows.len(), 5);
        assert!(p3.next.is_none());
        assert_eq!(
            query_fixture(&snap, &s, &f, Sort::NameAsc, p1.next.as_ref()),
            Err(QueryError::Stale)
        );
        let changed = Filters {
            min_bytes: Some(1),
            ..Default::default()
        };
        assert_eq!(
            query_fixture(&snap, &s, &changed, Sort::SizeDesc, p1.next.as_ref()),
            Err(QueryError::Stale)
        );
        let s2 = scope("R1", 2);
        let snap2 = FixtureSnapshot {
            scope: s2.clone(),
            ..snap
        };
        assert_eq!(
            query_fixture(&snap2, &s2, &f, Sort::SizeDesc, p1.next.as_ref()),
            Err(QueryError::Stale)
        );
    }
    #[test]
    fn partial_not_complete_and_invalid_rows_rejected() {
        let s = scope("R1", 1);
        let mut snap = FixtureSnapshot {
            scope: s.clone(),
            provenance: Provenance::Partial,
            complete: false,
            rows: vec![row("a", "a", None)],
        };
        assert!(
            !query_fixture(&snap, &s, &Filters::default(), Sort::NameAsc, None)
                .unwrap()
                .complete
        );
        snap.rows.push(row("a", "duplicate", Some(1)));
        assert_eq!(
            query_fixture(&snap, &s, &Filters::default(), Sort::NameAsc, None),
            Err(QueryError::InvalidSnapshot)
        );
    }
}
