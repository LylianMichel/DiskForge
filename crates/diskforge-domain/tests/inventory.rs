use diskforge_domain::*;

fn scan(path: &str) -> Scan {
    Scan {
        id: "test-scan".into(),
        path: path.into(),
        status: ScanStatus::Pending,
    }
}

fn file(path: &str, size: Option<u64>) -> Entry {
    Entry {
        path: path.into(),
        size,
        mtime: None,
        kind: EntryKind::File,
    }
}

#[test]
fn fixture_inventories_equal_15_bytes() {
    let source = FixtureInventory;
    assert_eq!(source.volumes().unwrap().len(), 2);
    let entries = source.entries(&scan("DEMO/A")).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(total_file_size(&entries), Ok(15));
}

#[test]
fn unknown_root_is_refused() {
    assert_eq!(
        FixtureInventory.entries(&scan("C:/")),
        Err(DomainError::InvalidPath)
    );
}

#[test]
fn directories_and_links_are_not_counted() {
    let mut entries = vec![
        file("demo.txt", Some(3)),
        file("link", Some(20)),
        file("dir", None),
    ];
    entries[1].kind = EntryKind::Symlink;
    entries[2].kind = EntryKind::Directory;
    assert_eq!(total_file_size(&entries), Ok(3));
}

#[test]
fn unknown_size_is_not_zero() {
    assert_eq!(
        total_file_size(&[file("inconnu", None)]),
        Err(DomainError::SizeUnknown)
    );
}

#[test]
fn overflow_is_reported() {
    assert_eq!(
        total_file_size(&[file("max", Some(u64::MAX)), file("one", Some(1))]),
        Err(DomainError::SizeOverflow)
    );
}

#[test]
fn blank_path_is_refused() {
    assert_eq!(
        total_file_size(&[file(" ", Some(0))]),
        Err(DomainError::InvalidPath)
    );
}
