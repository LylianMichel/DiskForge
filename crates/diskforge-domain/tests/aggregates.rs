use diskforge_domain::{aggregate_entries, DomainError, Entry, EntryKind};
use std::path::Path;

fn entry(path: &str, kind: EntryKind, size: Option<u64>) -> Entry {
    Entry {
        path: path.into(),
        kind,
        size,
        mtime: None,
    }
}
fn file(path: &str, size: Option<u64>) -> Entry {
    entry(path, EntryKind::File, size)
}

#[test]
fn nested_directories_and_case_insensitive_types() {
    let entries = [
        file("demo/a.TXT", Some(3)),
        file("demo/docs/b.txt", Some(5)),
        file("demo/docs/deep/c.png", Some(7)),
        file("demo/docs/deep/.hidden", Some(2)),
        entry("demo/empty", EntryKind::Directory, None),
        entry("demo/junction", EntryKind::Symlink, Some(99)),
    ];
    let result = aggregate_entries(Path::new("demo"), &entries).unwrap();
    let folder = |path: &str| {
        result
            .folders
            .iter()
            .find(|f| f.path == Path::new(path))
            .unwrap()
    };
    assert_eq!(folder("demo").totals.logical_bytes(), Some(17));
    assert_eq!(folder("demo").totals.file_count, 4);
    assert_eq!(folder("demo/docs").totals.logical_bytes(), Some(14));
    assert_eq!(folder("demo/docs/deep").totals.logical_bytes(), Some(9));
    assert_eq!(folder("demo/empty").totals.logical_bytes(), Some(0));
    let txt = result
        .types
        .iter()
        .find(|t| t.extension.as_deref() == Some("txt"))
        .unwrap();
    assert_eq!(txt.totals.logical_bytes(), Some(8));
    assert_eq!(txt.totals.file_count, 2);
    assert_eq!(
        result
            .types
            .iter()
            .find(|t| t.extension.is_none())
            .unwrap()
            .totals
            .logical_bytes(),
        Some(2)
    );
    assert_eq!(result.types.len(), 3);
}

#[test]
fn unknown_and_overflow_never_become_zero() {
    let result = aggregate_entries(
        Path::new("demo"),
        &[
            file("demo/a.txt", Some(3)),
            file("demo/sub/b.txt", None),
            file("demo/sub/max.bin", Some(u64::MAX)),
            file("demo/sub/one.bin", Some(1)),
        ],
    )
    .unwrap();
    let txt = result
        .types
        .iter()
        .find(|t| t.extension.as_deref() == Some("txt"))
        .unwrap();
    assert_eq!(txt.totals.known_bytes, Some(3));
    assert_eq!(txt.totals.unknown_size_count, 1);
    assert_eq!(txt.totals.logical_bytes(), None);
    let bin = result
        .types
        .iter()
        .find(|t| t.extension.as_deref() == Some("bin"))
        .unwrap();
    assert_eq!(bin.totals.known_bytes, None);
    assert_eq!(
        result
            .folders
            .iter()
            .find(|f| f.path == Path::new("demo"))
            .unwrap()
            .totals
            .logical_bytes(),
        None
    );
}

#[test]
fn rejects_outside_paths_duplicates_and_parent_traversal() {
    for entries in [
        vec![file("other/a.txt", Some(1))],
        vec![file("demo/../outside.txt", Some(1))],
        vec![file("demo/a.txt", Some(1)), file("demo/a.txt", Some(1))],
        vec![file("demo", Some(1))],
        vec![file("demo/a", Some(1)), file("demo/a/b", Some(1))],
    ] {
        assert_eq!(
            aggregate_entries(Path::new("demo"), &entries),
            Err(DomainError::InvalidPath)
        );
    }
}

#[test]
fn empty_inventory_has_a_measured_zero_root() {
    let result = aggregate_entries(Path::new("demo"), &[]).unwrap();
    assert_eq!(result.folders.len(), 1);
    assert_eq!(result.folders[0].totals.logical_bytes(), Some(0));
    assert!(result.types.is_empty());
}
