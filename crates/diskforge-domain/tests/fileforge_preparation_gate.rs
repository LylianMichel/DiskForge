//! DFU-012: an end-to-end catalog contract entirely in memory.
//! This is not a native file explorer or a claim that transfer is enabled.
use diskforge_domain::{fileforge::*, EntryKind};
use std::collections::HashSet;

#[test]
fn single_domain_fixture_journey_preserves_refs_and_refuses_operations() {
    let fixture = FixtureCatalog::new();
    let service: &dyn FileCatalog = &fixture;
    let root = fixture.root_id().clone();

    let mut references = HashSet::new();
    let mut items = Vec::new();
    // Two pages of two items; stop after the declared total and verify emptiness.
    for offset in [0, 2, 4] {
        let request = ListRequest::new(root.clone(), None, offset, 2).unwrap();
        let page = service.list(&request).unwrap();
        assert_eq!(page.total, 4);
        assert_eq!(page.offset, offset);
        assert_eq!(page.items.len(), if offset == 4 { 0 } else { 2 });
        for item in page.items {
            assert_eq!(item.entry_ref().root_id, root);
            assert!(references.insert(item.entry_ref().clone()));
            assert_eq!(service.metadata(item.entry_ref()).unwrap(), item);
            items.push(item);
        }
    }
    assert_eq!(references.len(), 4);
    let known_empty = items.iter().find(|i| i.size_bytes() == Some(0)).unwrap();
    let unknown = items
        .iter()
        .find(|i| i.kind() == EntryKind::File && i.size_bytes().is_none())
        .unwrap();
    assert_ne!(known_empty.entry_ref(), unknown.entry_ref());
    let folder = items
        .iter()
        .find(|i| i.kind() == EntryKind::Directory)
        .unwrap();
    let link = items
        .iter()
        .find(|i| i.kind() == EntryKind::Symlink)
        .unwrap();
    let current = folder.entry_ref().clone();

    // Navigation, tab and bookmark refer to the same observation, not an OS path.
    let tab = Tab::new(
        Identifier::new("tab-fixture").unwrap(),
        current.clone(),
        vec![],
    )
    .unwrap();
    let bookmark = Bookmark::new(current.clone(), "Dossiers fictifs").unwrap();
    assert_eq!(tab.current(), bookmark.target());
    let child_request = ListRequest::new(root.clone(), Some(current.clone()), 0, 2).unwrap();
    let child_page = service.list(&child_request).unwrap();
    assert_eq!(child_page.total, 1);
    let child = &child_page.items[0];
    assert!(child.display_path().ends_with("épreuve.txt"));
    assert_eq!(child.size_bytes(), Some(42));
    assert!(references.insert(child.entry_ref().clone()));
    let terms = SearchIndexRecord::new(child.entry_ref().clone(), vec!["épreuve".into()]).unwrap();
    assert_eq!(terms.entry(), child.entry_ref());
    assert_eq!(service.metadata(child.entry_ref()).unwrap(), *child);

    let invalid_parent =
        ListRequest::new(root.clone(), Some(link.entry_ref().clone()), 0, 2).unwrap();
    assert_eq!(service.list(&invalid_parent), Err(FileError::NotDirectory));
    let foreign = EntryRef::new("unrelated-fixture", "folder").unwrap();
    assert_eq!(service.metadata(&foreign), Err(FileError::OutsideRoot));

    // References can describe a future intent but cannot grant authority.
    let copy = OperationIntent::new(
        Identifier::new("copy-fixture").unwrap(),
        Some(known_empty.entry_ref().clone()),
        Some(current),
        OperationKind::Copy,
    )
    .unwrap();
    let delete = OperationIntent::new(
        Identifier::new("delete-fixture").unwrap(),
        Some(known_empty.entry_ref().clone()),
        None,
        OperationKind::Delete,
    )
    .unwrap();
    assert_eq!(copy.status(), Err(FileError::Unavailable));
    assert_eq!(delete.status(), Err(FileError::Unavailable));
    // Both intents leave the observation unchanged.
    assert_eq!(
        service.metadata(known_empty.entry_ref()).unwrap(),
        *known_empty
    );
    assert_eq!(service.list(&child_request).unwrap(), child_page);
}
