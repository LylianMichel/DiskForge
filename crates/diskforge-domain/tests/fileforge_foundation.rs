use diskforge_domain::{fileforge::*, EntryKind};

fn request(root: &str, parent: Option<EntryRef>, offset: usize, limit: usize) -> ListRequest {
    ListRequest::new(Identifier::new(root).unwrap(), parent, offset, limit).unwrap()
}

#[test]
fn cli_banner_and_fixture_are_explicitly_fictional() {
    assert!(module_banner().contains("FileForge"));
    assert!(module_banner().contains("données fictives"));
    let fixture = FixtureCatalog::new();
    let first = fixture
        .list(&request(fixture.root_id().as_str(), None, 0, 2))
        .unwrap();
    let second = fixture
        .list(&request(fixture.root_id().as_str(), None, 2, 2))
        .unwrap();
    assert_eq!(first.total, 4);
    assert_eq!(first.items.len(), 2);
    assert_eq!(second.items.len(), 2);
    assert!(fixture
        .list(&request(fixture.root_id().as_str(), None, 4, 2))
        .unwrap()
        .items
        .is_empty());
    assert_eq!(first.items[1].size_bytes(), Some(0));
    assert_eq!(second.items[0].size_bytes(), None);
    assert_eq!(second.items[0].modified_unix_seconds(), None);
}

#[test]
fn unicode_metadata_is_preserved_and_no_symlink_traversal() {
    let fixture = FixtureCatalog::new();
    let root = fixture.root_id().as_str();
    let folder = EntryRef::new(root, "folder").unwrap();
    let page = fixture.list(&request(root, Some(folder), 0, 10)).unwrap();
    assert_eq!(page.total, 1);
    assert!(page.items[0].display_path().ends_with("épreuve.txt"));
    assert_eq!(page.items[0].size_bytes(), Some(42));
    assert_eq!(page.items[0].modified_unix_seconds(), Some(1_700_000_001));
    for id in ["empty", "link"] {
        assert_eq!(
            fixture.list(&request(
                root,
                Some(EntryRef::new(root, id).unwrap()),
                0,
                10
            )),
            Err(FileError::NotDirectory)
        );
    }
}

#[test]
fn invalid_ids_and_boundary_references_are_rejected() {
    for invalid in ["", "../x", "X:\\file", "a b", "a/b", "a%2fb", "é"] {
        assert_eq!(Identifier::new(invalid), Err(FileError::InvalidId));
    }
    assert_eq!(Identifier::new(&"a".repeat(65)), Err(FileError::InvalidId));
    assert!(Identifier::new("root_1-2").is_ok());
    let fixture = FixtureCatalog::new();
    let root = fixture.root_id().clone();
    let foreign = EntryRef::new("other", "empty").unwrap();
    assert_eq!(
        ListRequest::new(root.clone(), Some(foreign.clone()), 0, 10),
        Err(FileError::OutsideRoot)
    );
    assert_eq!(fixture.metadata(&foreign), Err(FileError::OutsideRoot));
    assert_eq!(
        fixture.metadata(&EntryRef::new(root.as_str(), "missing").unwrap()),
        Err(FileError::NotFound)
    );
    assert_eq!(
        fixture.list(&request("other", None, 0, 10)),
        Err(FileError::OutsideRoot)
    );
}

#[test]
fn pagination_limits_and_unknown_measure_boundaries() {
    let root = Identifier::new("fixture-files").unwrap();
    assert_eq!(
        ListRequest::new(root.clone(), None, 0, 0),
        Err(FileError::InvalidPage)
    );
    assert_eq!(
        ListRequest::new(root.clone(), None, 0, MAX_PAGE_ITEMS + 1),
        Err(FileError::InvalidPage)
    );
    assert_eq!(
        ListRequest::new(root, None, usize::MAX, 1),
        Err(FileError::InvalidPage)
    );
    let entry = EntryRef::new("root", "file").unwrap();
    for size in [MAX_SAFE_INTEGER + 1, u64::MAX] {
        assert_eq!(
            FileItem::new(entry.clone(), "fictif", EntryKind::File, Some(size), None),
            Err(FileError::InvalidMeasure)
        );
    }
    assert_eq!(
        FileItem::new(
            entry.clone(),
            "fictif",
            EntryKind::File,
            None,
            Some(i64::MIN)
        ),
        Err(FileError::InvalidMeasure)
    );
    assert_eq!(
        FileItem::new(entry.clone(), "fictif", EntryKind::Directory, Some(1), None),
        Err(FileError::InvalidMeasure)
    );
    assert!(FileItem::new(entry.clone(), "fictif", EntryKind::File, None, Some(-1)).is_ok());
    for label in ["", "abc\u{202e}txt", "abc\nxyz"] {
        assert_eq!(
            FileItem::new(entry.clone(), label, EntryKind::File, None, None),
            Err(FileError::InvalidDisplay)
        );
    }
}

#[test]
fn tabs_bookmarks_and_index_are_bounded_pure_models() {
    let root = EntryRef::new("root", "directory").unwrap();
    let foreign = EntryRef::new("other", "directory").unwrap();
    let tab_id = Identifier::new("tab1").unwrap();
    assert_eq!(
        Tab::new(tab_id.clone(), root.clone(), vec![foreign]),
        Err(FileError::InvalidHistory)
    );
    assert_eq!(
        Tab::new(tab_id.clone(), root.clone(), vec![root.clone(); 65]),
        Err(FileError::InvalidHistory)
    );
    let tab = Tab::new(tab_id, root.clone(), vec![]).unwrap();
    assert_eq!(tab.current(), &root);
    assert_eq!(
        Bookmark::new(root.clone(), "\u{2067}"),
        Err(FileError::InvalidDisplay)
    );
    assert_eq!(
        Bookmark::new(root.clone(), "Épreuve").unwrap().label(),
        "Épreuve"
    );
    assert_eq!(
        SearchIndexRecord::new(root.clone(), vec!["x".into(); 65]),
        Err(FileError::InvalidIndex)
    );
    assert_eq!(
        SearchIndexRecord::new(root.clone(), vec!["".into()]),
        Err(FileError::InvalidIndex)
    );
    assert_eq!(
        SearchIndexRecord::new(root, vec!["épreuve".into()])
            .unwrap()
            .terms(),
        &["épreuve".to_owned()]
    );
}

#[test]
fn operation_intents_are_never_executed() {
    let id = Identifier::new("op1").unwrap();
    let src = EntryRef::new("fixture-files", "empty").unwrap();
    let dst = EntryRef::new("fixture-files", "folder").unwrap();
    assert_eq!(
        OperationIntent::new(
            id.clone(),
            Some(src.clone()),
            Some(src.clone()),
            OperationKind::Copy
        ),
        Err(FileError::InvalidIntent)
    );
    assert_eq!(
        OperationIntent::new(id.clone(), None, Some(dst.clone()), OperationKind::Move),
        Err(FileError::InvalidIntent)
    );
    for kind in [
        OperationKind::Copy,
        OperationKind::Move,
        OperationKind::Rename,
        OperationKind::CreateDirectory,
        OperationKind::Trash,
        OperationKind::Delete,
    ] {
        let (source, destination) = match kind {
            OperationKind::Copy | OperationKind::Move => (Some(src.clone()), Some(dst.clone())),
            OperationKind::CreateDirectory => (None, Some(dst.clone())),
            _ => (Some(src.clone()), None),
        };
        let intent = OperationIntent::new(id.clone(), source, destination, kind).unwrap();
        assert_eq!(intent.kind(), kind);
        assert_eq!(intent.status(), Err(FileError::Unavailable));
    }
    assert_eq!(
        FixtureCatalog::new().metadata(&src).unwrap().size_bytes(),
        Some(0)
    );
}
