use diskforge_domain::fileforge::*;

fn id(s: &str) -> Identifier {
    Identifier::new(s).unwrap()
}
fn r(item: &str) -> EntryRef {
    EntryRef::new("fixture-files", item).unwrap()
}
fn intent(
    kind: OperationKind,
    source: Option<EntryRef>,
    destination: Option<EntryRef>,
) -> OperationIntent {
    OperationIntent::new(id("draft-1"), source, destination, kind).unwrap()
}
fn name(value: &str) -> ProposedName {
    ProposedName::Explicit(ChildName::new(value).unwrap())
}

#[test]
fn proposed_names_refuse_alias_devices_traversal_and_spoofing() {
    for s in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "C:",
        "x:stream",
        "CON",
        "com0.foo",
        "COM¹.txt",
        "LPT9",
        "CLOCK$",
        "CON .txt",
        "NUL",
        "abc.",
        "abc ",
        " abc",
        ".diskforge-part",
        "a~1",
        "x\u{202e}txt",
        "x\u{2028}txt",
        "x\0",
        "bad?",
    ] {
        assert_eq!(ChildName::new(s), Err(DraftError::InvalidName), "{s:?}");
    }
    assert!(ChildName::new(&"a".repeat(256)).is_err());
    assert!(ChildName::new(&"😀".repeat(128)).is_err());
    for s in ["Été_日本_😀", "note-é.txt", "Game Data (1)", "a_b-c"] {
        assert_eq!(ChildName::new(s).unwrap().as_str(), s);
    }
}
#[test]
fn all_four_intents_can_be_previewed_but_never_confirmed_or_executed() {
    let c = FixtureCatalog::new();
    for (intent, name, expected) in [
        (
            intent(OperationKind::CreateDirectory, None, Some(r("folder"))),
            name("nouveau"),
            DraftRestriction::CreateDirectoryUnavailable,
        ),
        (
            intent(OperationKind::Rename, Some(r("empty")), None),
            name("renommé.txt"),
            DraftRestriction::RenameUnavailable,
        ),
        (
            intent(OperationKind::Copy, Some(r("empty")), Some(r("folder"))),
            ProposedName::RetainOriginal,
            DraftRestriction::NativeCopyWorkflowRequired,
        ),
        (
            intent(OperationKind::Move, Some(r("empty")), Some(r("folder"))),
            ProposedName::RetainOriginal,
            DraftRestriction::MoveUnavailable,
        ),
    ] {
        let d = OperationDraft::new(intent, name).unwrap();
        assert_eq!(d.preview(&c, &c), Ok(expected));
        assert_eq!(d.status(), Err(FileError::Unavailable));
    }
}
#[test]
fn no_delete_trash_or_copy_rename_substitution() {
    for kind in [OperationKind::Delete, OperationKind::Trash] {
        assert_eq!(
            OperationDraft::new(
                intent(kind, Some(r("empty")), None),
                ProposedName::RetainOriginal
            ),
            Err(DraftError::UnsupportedOperation)
        );
    }
    for kind in [OperationKind::Copy, OperationKind::Move] {
        assert_eq!(
            OperationDraft::new(
                intent(kind, Some(r("empty")), Some(r("folder"))),
                name("different.txt")
            ),
            Err(DraftError::InvalidNameForOperation)
        );
    }
    assert_eq!(
        OperationDraft::new(
            intent(OperationKind::Rename, Some(r("empty")), None),
            ProposedName::RetainOriginal
        ),
        Err(DraftError::InvalidNameForOperation)
    );
}
#[test]
fn missing_wrong_root_links_and_non_directory_refused() {
    let c = FixtureCatalog::new();
    for (source, target, expected) in [
        (r("link"), r("folder"), DraftError::SourceNotOrdinaryFile),
        (r("folder"), r("unknown"), DraftError::SourceNotOrdinaryFile),
        (r("empty"), r("link"), DraftError::DestinationNotDirectory),
        (
            r("empty"),
            r("unknown"),
            DraftError::DestinationNotDirectory,
        ),
        (
            r("absent"),
            r("folder"),
            DraftError::Catalog(FileError::NotFound),
        ),
        (
            r("empty"),
            EntryRef::new("other", "folder").unwrap(),
            DraftError::Catalog(FileError::OutsideRoot),
        ),
    ] {
        let d = OperationDraft::new(
            intent(OperationKind::Copy, Some(source), Some(target)),
            ProposedName::RetainOriginal,
        )
        .unwrap();
        assert_eq!(d.preview(&c, &c), Err(expected));
        assert!(d.status().is_err());
    }
}
struct ChangedCatalog(FixtureCatalog);
impl FileCatalog for ChangedCatalog {
    fn metadata(&self, _entry: &EntryRef) -> Result<FileItem, FileError> {
        self.0.metadata(&r("unknown"))
    }
    fn list(&self, request: &ListRequest) -> Result<ListPage, FileError> {
        self.0.list(request)
    }
}
#[test]
fn inconsistent_reference_and_equal_source_destination_fail_closed() {
    let c = FixtureCatalog::new();
    let changed = ChangedCatalog(FixtureCatalog::new());
    let d = OperationDraft::new(
        intent(OperationKind::Copy, Some(r("empty")), Some(r("folder"))),
        ProposedName::RetainOriginal,
    )
    .unwrap();
    assert_eq!(d.preview(&changed, &c), Err(DraftError::ReferenceMismatch));
    assert!(OperationIntent::new(
        id("bad"),
        Some(r("folder")),
        Some(r("folder")),
        OperationKind::Copy
    )
    .is_err());
}
