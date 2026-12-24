use diskforge_domain::fileforge::*;

fn id(value: &str) -> Identifier {
    Identifier::new(value).unwrap()
}
fn root() -> Location {
    Location::Root(id("fixture-files"))
}
fn folder() -> Location {
    Location::Directory(EntryRef::new("fixture-files", "folder").unwrap())
}

#[test]
fn tabs_and_navigation_history_are_independent() {
    let c = FixtureCatalog::new();
    let mut nav = Navigator::default();
    nav.open_tab(&c, id("one"), root()).unwrap();
    nav.navigate(&c, folder()).unwrap();
    nav.open_tab(&c, id("two"), root()).unwrap();
    assert!(!nav.active_tab().unwrap().can_back());
    nav.activate(&id("one")).unwrap();
    assert_eq!(nav.active_tab().unwrap().current(), &folder());
    nav.back(&c).unwrap();
    assert_eq!(nav.active_tab().unwrap().current(), &root());
    assert!(nav.active_tab().unwrap().can_forward());
    nav.forward(&c).unwrap();
    assert_eq!(nav.active_tab().unwrap().current(), &folder());
    nav.close_tab(&id("one")).unwrap();
    assert_eq!(nav.active_tab().unwrap().id(), &id("two"));
    nav.close_tab(&id("two")).unwrap();
    assert!(nav.active_tab().is_none());
    assert_eq!(nav.back(&c), Err(NavigationError::NoTab));
}
#[test]
fn history_branch_and_limits_preserve_a_valid_cursor() {
    let c = FixtureCatalog::new();
    let mut nav = Navigator::default();
    nav.open_tab(&c, id("one"), root()).unwrap();
    for _ in 0..MAX_NAV_HISTORY {
        nav.navigate(&c, folder()).unwrap();
        nav.navigate(&c, root()).unwrap();
    }
    assert_eq!(nav.active_tab().unwrap().history().len(), MAX_NAV_HISTORY);
    assert_eq!(nav.active_tab().unwrap().cursor(), MAX_NAV_HISTORY - 1);
    nav.back(&c).unwrap();
    nav.back(&c).unwrap();
    assert!(nav.active_tab().unwrap().can_forward());
    nav.navigate(&c, folder()).unwrap();
    assert!(!nav.active_tab().unwrap().can_forward());
    let length = nav.active_tab().unwrap().history().len();
    nav.navigate(&c, folder()).unwrap();
    assert_eq!(nav.active_tab().unwrap().history().len(), length);
    assert_eq!(
        nav.open_tab(&c, id("one"), root()),
        Err(NavigationError::DuplicateTab)
    );
    for n in 1..MAX_TABS {
        nav.open_tab(&c, id(&format!("t{n}")), root()).unwrap();
    }
    assert_eq!(
        nav.open_tab(&c, id("overflow"), root()),
        Err(NavigationError::TooManyTabs)
    );
}
struct OfflineCatalog;
impl FileCatalog for OfflineCatalog {
    fn list(&self, _: &ListRequest) -> Result<ListPage, FileError> {
        Err(FileError::Unavailable)
    }
    fn metadata(&self, _: &EntryRef) -> Result<FileItem, FileError> {
        Err(FileError::Unavailable)
    }
}
#[test]
fn unavailable_or_cross_root_history_does_not_change_state() {
    let c = FixtureCatalog::new();
    let mut nav = Navigator::default();
    nav.open_tab(&c, id("one"), root()).unwrap();
    nav.navigate(&c, folder()).unwrap();
    let original = nav.clone();
    assert_eq!(
        nav.back(&OfflineCatalog),
        Err(NavigationError::Catalog(FileError::Unavailable))
    );
    assert_eq!(nav, original);
    assert_eq!(
        nav.navigate(&c, Location::Root(id("foreign"))),
        Err(NavigationError::WrongRoot)
    );
    assert_eq!(
        nav.navigate(
            &c,
            Location::Directory(EntryRef::new("fixture-files", "link").unwrap())
        ),
        Err(NavigationError::Catalog(FileError::NotDirectory))
    );
    assert_eq!(nav, original);
}
#[test]
fn bookmarks_are_explicit_unicode_labels_and_revalidated_on_visit() {
    let c = FixtureCatalog::new();
    let mut nav = Navigator::default();
    let target = EntryRef::new("fixture-files", "folder").unwrap();
    let favorite = Bookmark::new(target.clone(), "Épreuve").unwrap();
    assert!(nav.add_bookmark(&OfflineCatalog, favorite.clone()).is_err());
    nav.add_bookmark(&c, favorite.clone()).unwrap();
    assert_eq!(
        nav.add_bookmark(&c, favorite),
        Err(NavigationError::DuplicateBookmark)
    );
    nav.open_tab(&c, id("one"), root()).unwrap();
    assert!(nav.visit_bookmark(&OfflineCatalog, &target).is_err());
    assert_eq!(nav.active_tab().unwrap().current(), &root());
    nav.visit_bookmark(&c, &target).unwrap();
    assert_eq!(nav.active_tab().unwrap().current(), &folder());
    assert_eq!(nav.bookmarks()[0].label(), "Épreuve");
    nav.remove_bookmark(&target).unwrap();
    assert_eq!(
        nav.visit_bookmark(&c, &target),
        Err(NavigationError::BookmarkMissing)
    );
}
