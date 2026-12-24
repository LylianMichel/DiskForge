use diskforge_domain::fileforge::*;
use std::cell::Cell;

fn id(s: &str) -> Identifier {
    Identifier::new(s).unwrap()
}
fn reference(row: &str) -> AnalysisRef {
    AnalysisRef {
        generation: id("fixture-generation"),
        source: AnalysisSource::TreemapDirectory {
            scan: id("scan-1"),
            bucket: id(row),
        },
    }
}
struct Registry {
    calls: Cell<usize>,
    expected: AnalysisRef,
    result: Result<ResolvedDirectory, UnavailableReason>,
}
impl AnalysisDirectoryRegistry for Registry {
    fn resolve_current_directory(
        &self,
        source: &AnalysisRef,
    ) -> Result<ResolvedDirectory, UnavailableReason> {
        self.calls.set(self.calls.get() + 1);
        if source != &self.expected {
            return Err(UnavailableReason::StaleGeneration);
        }
        self.result.clone()
    }
}
fn registry(source: AnalysisRef, location: Location) -> Registry {
    Registry {
        calls: Cell::new(0),
        expected: source.clone(),
        result: Ok(ResolvedDirectory { source, location }),
    }
}
fn catalog_ref(catalog: &FixtureCatalog, row: &str) -> EntryRef {
    EntryRef::new(catalog.root_id().as_str(), row).unwrap()
}
#[test]
fn observed_directory_opens_new_tab_in_target_navigator_only() {
    let catalog = FixtureCatalog::new();
    let source = reference("folder-observation");
    let location = Location::Directory(catalog_ref(&catalog, "folder"));
    let reg = registry(source.clone(), location.clone());
    let mut left = Navigator::default();
    let mut right = Navigator::default();
    left.open_tab(
        &catalog,
        id("left"),
        Location::Root(catalog.root_id().clone()),
    )
    .unwrap();
    let left_before = left.clone();
    open_analysis_tab(
        &mut right,
        &catalog,
        &reg,
        &AnalysisSelection::Candidate(source),
        id("right"),
    )
    .unwrap();
    assert_eq!(right.active_tab().unwrap().current(), &location);
    assert_eq!(right.tabs().len(), 1);
    assert_eq!(left, left_before);
    assert_eq!(reg.calls.get(), 1);
}
#[test]
fn non_live_selections_are_refused_before_registry_or_tab_mutation() {
    let catalog = FixtureCatalog::new();
    let source = reference("folder");
    let reg = registry(source, Location::Root(catalog.root_id().clone()));
    let mut nav = Navigator::default();
    for reason in [
        UnavailableReason::Cached,
        UnavailableReason::HistoricalReport,
        UnavailableReason::Demo,
        UnavailableReason::AggregateOnly,
        UnavailableReason::GroupOnly,
        UnavailableReason::PartialOrRunning,
        UnavailableReason::NoNativeBinding,
    ] {
        assert_eq!(
            open_analysis_tab(
                &mut nav,
                &catalog,
                &reg,
                &AnalysisSelection::Unavailable(reason),
                id("refused")
            ),
            Err(BridgeError::Unavailable(reason))
        );
    }
    assert_eq!(nav, Navigator::default());
    assert_eq!(reg.calls.get(), 0);
}
#[test]
fn stale_and_unresolved_source_does_not_change_existing_tab() {
    let catalog = FixtureCatalog::new();
    let expected = reference("old");
    let reg = registry(expected.clone(), Location::Root(catalog.root_id().clone()));
    let mut nav = Navigator::default();
    nav.open_tab(
        &catalog,
        id("prior"),
        Location::Root(catalog.root_id().clone()),
    )
    .unwrap();
    let before = nav.clone();
    assert_eq!(
        open_analysis_tab(
            &mut nav,
            &catalog,
            &reg,
            &AnalysisSelection::Candidate(reference("new")),
            id("new")
        ),
        Err(BridgeError::Unavailable(UnavailableReason::StaleGeneration))
    );
    let disconnected = Registry {
        calls: Cell::new(0),
        expected: expected.clone(),
        result: Err(UnavailableReason::MissingOrChanged),
    };
    assert_eq!(
        open_analysis_tab(
            &mut nav,
            &catalog,
            &disconnected,
            &AnalysisSelection::Candidate(expected),
            id("new")
        ),
        Err(BridgeError::Unavailable(
            UnavailableReason::MissingOrChanged
        ))
    );
    assert_eq!(nav, before);
}
#[test]
fn linked_file_or_wrong_root_never_becomes_a_directory_tab() {
    let catalog = FixtureCatalog::new();
    let source = reference("row");
    let mut nav = Navigator::default();
    for target in [
        catalog_ref(&catalog, "link"),
        catalog_ref(&catalog, "empty"),
        EntryRef::new("other-root", "folder").unwrap(),
        catalog_ref(&catalog, "missing"),
    ] {
        let reg = registry(source.clone(), Location::Directory(target));
        assert!(open_analysis_tab(
            &mut nav,
            &catalog,
            &reg,
            &AnalysisSelection::Candidate(source.clone()),
            id("bad")
        )
        .is_err());
    }
    assert!(nav.tabs().is_empty());
}
#[test]
fn duplicate_or_file_result_requires_registry_supplied_parent_not_path() {
    let catalog = FixtureCatalog::new();
    let parent = Location::Directory(catalog_ref(&catalog, "folder"));
    for (n, source) in [
        AnalysisSource::DuplicateMember {
            scan: id("scan-1"),
            job: id("dup-1"),
            member: id("member-1"),
        },
        AnalysisSource::FileResult {
            scan: id("scan-1"),
            row: id("row-1"),
        },
    ]
    .into_iter()
    .enumerate()
    {
        let reference = AnalysisRef {
            generation: id("fixture-generation"),
            source,
        };
        let reg = registry(reference.clone(), parent.clone());
        let mut nav = Navigator::default();
        open_analysis_tab(
            &mut nav,
            &catalog,
            &reg,
            &AnalysisSelection::Candidate(reference),
            id(&format!("tab-{n}")),
        )
        .unwrap();
        assert_eq!(nav.active_tab().unwrap().current(), &parent);
    }
}
#[test]
fn resolver_mismatched_response_refused() {
    let catalog = FixtureCatalog::new();
    let source = reference("chosen");
    let reg = Registry {
        calls: Cell::new(0),
        expected: source.clone(),
        result: Ok(ResolvedDirectory {
            source: reference("wrong"),
            location: Location::Root(catalog.root_id().clone()),
        }),
    };
    let mut nav = Navigator::default();
    assert_eq!(
        open_analysis_tab(
            &mut nav,
            &catalog,
            &reg,
            &AnalysisSelection::Candidate(source),
            id("no")
        ),
        Err(BridgeError::Unavailable(UnavailableReason::StaleGeneration))
    );
    assert!(nav.tabs().is_empty());
}

struct DisappearingCatalog(FixtureCatalog);
impl FileCatalog for DisappearingCatalog {
    fn metadata(&self, entry: &EntryRef) -> Result<FileItem, FileError> {
        self.0.metadata(entry)
    }
    fn list(&self, _request: &ListRequest) -> Result<ListPage, FileError> {
        Err(FileError::Unavailable)
    }
}
#[test]
fn metadata_success_does_not_override_listing_failure() {
    let catalog = DisappearingCatalog(FixtureCatalog::new());
    let source = reference("gone");
    let reg = registry(
        source.clone(),
        Location::Directory(catalog_ref(&catalog.0, "folder")),
    );
    let mut nav = Navigator::default();
    assert_eq!(
        open_analysis_tab(
            &mut nav,
            &catalog,
            &reg,
            &AnalysisSelection::Candidate(source),
            id("gone")
        ),
        Err(BridgeError::RefusedNavigation(NavigationError::Catalog(
            FileError::Unavailable
        )))
    );
    assert!(nav.tabs().is_empty());
}

#[test]
fn existing_dual_pane_bridge_opens_only_active_and_refuses_cross_root() {
    let catalog = FixtureCatalog::new();
    let mut left = Navigator::default();
    left.open_tab(
        &catalog,
        id("left"),
        Location::Root(catalog.root_id().clone()),
    )
    .unwrap();
    let mut panes = DualPane::from_left(left);
    panes
        .initialize_right(
            &catalog,
            id("right"),
            Location::Root(catalog.root_id().clone()),
        )
        .unwrap();
    let source = reference("folder-observation");
    let selection = AnalysisSelection::Candidate(source.clone());
    let location = Location::Directory(catalog_ref(&catalog, "folder"));
    let reg = registry(source.clone(), location.clone());
    let left_before = panes.panel(PaneId::Left).unwrap().clone();
    open_analysis_tab_active(&mut panes, &catalog, &reg, &selection, id("right-next")).unwrap();
    assert_eq!(
        panes
            .panel(PaneId::Right)
            .unwrap()
            .active_tab()
            .unwrap()
            .current(),
        &location
    );
    assert_eq!(panes.panel(PaneId::Left).unwrap(), &left_before);
    assert_eq!(panes.active_pane(), PaneId::Right);
    let before = panes.clone();
    let cross = registry(source, Location::Root(id("other-root")));
    assert_eq!(
        open_analysis_tab_active(&mut panes, &catalog, &cross, &selection, id("not-allowed")),
        Err(BridgeError::Unavailable(
            UnavailableReason::OutsideSelectedRoot
        ))
    );
    assert_eq!(panes, before);
}
