use diskforge_domain::fileforge::*;
fn id(v: &str) -> Identifier {
    Identifier::new(v).unwrap()
}
fn root() -> Location {
    Location::Root(id("fixture-files"))
}
fn folder() -> Location {
    Location::Directory(EntryRef::new("fixture-files", "folder").unwrap())
}
struct Offline;
impl FileCatalog for Offline {
    fn list(&self, _: &ListRequest) -> Result<ListPage, FileError> {
        Err(FileError::Unavailable)
    }
    fn metadata(&self, _: &EntryRef) -> Result<FileItem, FileError> {
        Err(FileError::Unavailable)
    }
}
#[test]
fn panes_have_independent_navigation_history_and_focus() {
    let c = FixtureCatalog::new();
    let mut left = Navigator::default();
    left.open_tab(&c, id("left"), root()).unwrap();
    let mut panes = DualPane::from_left(left);
    panes.initialize_right(&c, id("right"), root()).unwrap();
    assert!(panes.is_dual());
    assert_eq!(panes.active_pane(), PaneId::Right);
    panes.navigate_active(&c, folder()).unwrap();
    assert_eq!(
        panes
            .panel(PaneId::Left)
            .unwrap()
            .active_tab()
            .unwrap()
            .current(),
        &root()
    );
    assert_eq!(
        panes
            .panel(PaneId::Right)
            .unwrap()
            .active_tab()
            .unwrap()
            .current(),
        &folder()
    );
    panes.focus(PaneId::Left).unwrap();
    panes.navigate_active(&c, folder()).unwrap();
    panes.back_active(&c).unwrap();
    assert_eq!(
        panes
            .panel(PaneId::Right)
            .unwrap()
            .active_tab()
            .unwrap()
            .current(),
        &folder()
    );
    panes.focus(PaneId::Right).unwrap();
    panes.back_active(&c).unwrap();
    panes.forward_active(&c).unwrap();
    assert_eq!(
        panes
            .panel(PaneId::Left)
            .unwrap()
            .active_tab()
            .unwrap()
            .current(),
        &root()
    );
}
#[test]
fn hiding_retains_history_and_offline_reopen_is_explicit() {
    let c = FixtureCatalog::new();
    let mut panes = DualPane::default();
    assert_eq!(panes.show_right(&c), Err(PaneError::RightNotInitialized));
    panes.initialize_right(&c, id("right"), folder()).unwrap();
    let expected = panes.panel(PaneId::Right).unwrap().clone();
    assert_eq!(
        panes.initialize_right(&c, id("other"), root()),
        Err(PaneError::RightAlreadyInitialized)
    );
    panes.hide_right();
    assert_eq!(panes.active_pane(), PaneId::Left);
    assert_eq!(panes.focus(PaneId::Right), Err(PaneError::RightHidden));
    assert!(panes.panel_mut(PaneId::Right).is_none());
    assert_eq!(
        panes.show_right(&Offline),
        Err(PaneError::Navigation(NavigationError::Catalog(
            FileError::Unavailable
        )))
    );
    assert!(!panes.is_dual());
    panes.show_right(&c).unwrap();
    assert_eq!(panes.panel(PaneId::Right).unwrap(), &expected);
}
#[test]
fn refused_initialization_and_cross_root_navigation_do_not_change_either_pane() {
    let c = FixtureCatalog::new();
    let mut panes = DualPane::default();
    assert!(panes
        .initialize_right(&Offline, id("right"), folder())
        .is_err());
    assert!(!panes.is_dual());
    panes.initialize_right(&c, id("right"), folder()).unwrap();
    let before = panes.clone();
    assert_eq!(
        panes.navigate_active(&c, Location::Root(id("other"))),
        Err(PaneError::Navigation(NavigationError::WrongRoot))
    );
    assert_eq!(panes, before);
}
