use diskforge_domain::{group_duplicate_candidates, DomainError, Entry, EntryKind};
use std::path::Path;

fn entry(path: &str, size: Option<u64>, kind: EntryKind) -> Entry {
    Entry {
        path: path.into(),
        size,
        kind,
        mtime: Some(42),
    }
}
fn file(path: &str, size: u64) -> Entry {
    entry(path, Some(size), EntryKind::File)
}

#[test]
fn groups_only_matching_known_file_sizes_in_stable_order() {
    let input = [
        file("demo/z.bin", 4),
        file("demo/a.txt", 4),
        file("demo/b/c.txt", 4),
        file("demo/single", 9),
        entry("demo/link", Some(4), EntryKind::Symlink),
        entry("demo/folder", Some(4), EntryKind::Directory),
        entry("demo/unknown", None, EntryKind::File),
        entry("demo/unknown-kind", Some(4), EntryKind::Unknown),
        file("demo/y", 100),
        file("demo/x", 100),
    ];
    let groups = group_duplicate_candidates(Path::new("demo"), &input).unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].size, 100);
    assert_eq!(groups[1].size, 4);
    assert_eq!(
        groups[1]
            .files
            .iter()
            .map(|e| e.path.as_str())
            .collect::<Vec<_>>(),
        vec!["demo/a.txt", "demo/b/c.txt", "demo/z.bin"]
    );
    assert_eq!(groups[1].files[0].mtime, Some(42));
    let mut reversed = input;
    reversed.reverse();
    assert_eq!(
        groups,
        group_duplicate_candidates(Path::new("demo"), &reversed).unwrap()
    );
}

#[test]
fn empty_and_extreme_sizes_do_not_overflow() {
    let groups = group_duplicate_candidates(
        Path::new("demo"),
        &[
            file("demo/a", 0),
            file("demo/b", 0),
            file("demo/c", u64::MAX),
            file("demo/d", u64::MAX),
        ],
    )
    .unwrap();
    assert_eq!(
        groups.iter().map(|g| g.size).collect::<Vec<_>>(),
        vec![u64::MAX, 0]
    );
    assert!(group_duplicate_candidates(Path::new("demo"), &[])
        .unwrap()
        .is_empty());
    assert!(
        group_duplicate_candidates(Path::new("demo"), &[file("demo/a", 1), file("demo/b", 2)])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn rejects_duplicate_or_escaping_paths() {
    for input in [
        vec![file("demo/a", 1), file("demo/a", 1)],
        vec![file("demo/../outside", 1)],
        vec![file("other/a", 1)],
        vec![file("demo", 1)],
        vec![file("", 1)],
    ] {
        assert_eq!(
            group_duplicate_candidates(Path::new("demo"), &input),
            Err(DomainError::InvalidPath)
        );
    }
}
