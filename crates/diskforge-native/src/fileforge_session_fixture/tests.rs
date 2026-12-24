use super::*;
use diskforge_domain::fileforge::{FileError, FileItem, FixtureCatalog, ListPage, ListRequest};
use std::path::PathBuf;

struct FixtureDb {
    dir: PathBuf,
}
impl FixtureDb {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "dfu-fixture-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        Self { dir }
    }
    fn open(&self) -> FixtureSessionStore {
        FixtureSessionStore::from_fixture_connection(
            Connection::open(self.dir.join("fixture.sqlite")).unwrap(),
        )
        .unwrap()
    }
}
impl Drop for FixtureDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
fn sample(catalog: &FixtureCatalog) -> Navigator {
    let mut nav = Navigator::default();
    nav.open_tab(
        catalog,
        Identifier::new("one").unwrap(),
        location(Landmark::Root),
    )
    .unwrap();
    nav.navigate(catalog, location(Landmark::Folder)).unwrap();
    nav.back(catalog).unwrap();
    nav.open_tab(
        catalog,
        Identifier::new("two").unwrap(),
        location(Landmark::Folder),
    )
    .unwrap();
    nav.add_bookmark(
        catalog,
        Bookmark::new(EntryRef::new(FIXTURE_ROOT, "folder").unwrap(), "Épreuve").unwrap(),
    )
    .unwrap();
    nav.activate(&Identifier::new("one").unwrap()).unwrap();
    nav
}
#[test]
fn roundtrip_in_synthetic_sqlite_reopen_preserves_history_preferences_and_unicode() {
    let db = FixtureDb::new();
    let catalog = FixtureCatalog::new();
    let nav = sample(&catalog);
    let store = db.open();
    assert!(store.load(&catalog).unwrap().is_none());
    store.save(&nav, FixtureViewMode::Grid).unwrap();
    let payload: String = store
        .connection
        .query_row("SELECT payload FROM fileforge_fixture_session", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(
        !payload.contains("root_id")
            && !payload.contains("display_path")
            && !payload.contains("token")
            && !payload.contains("X:")
    );
    drop(store);
    let reopened = db.open();
    let (mut restored, mode) = reopened.load(&catalog).unwrap().unwrap();
    assert_eq!(restored, nav);
    assert_eq!(mode, FixtureViewMode::Grid);
    restored.forward(&catalog).unwrap();
    assert_eq!(
        restored.active_tab().unwrap().current(),
        &location(Landmark::Folder)
    );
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
fn absent_volume_is_explicit_and_never_grants_new_access() {
    let c = FixtureCatalog::new();
    let store = FixtureSessionStore::in_memory().unwrap();
    store.save(&sample(&c), FixtureViewMode::List).unwrap();
    assert_eq!(
        store.load(&Offline),
        Err(FixtureSessionError::Navigation(NavigationError::Catalog(
            FileError::Unavailable
        )))
    );
    assert_eq!(store.load(&c).unwrap().unwrap().0, sample(&c));
}
#[test]
fn invalid_schema_unknown_fields_and_oversize_payload_fail_closed() {
    let c = FixtureCatalog::new();
    let store = FixtureSessionStore::in_memory().unwrap();
    for payload in [
        r#"{"version":2,"mode":"list","tabs":[],"active":null,"favorites":[]}"#,
        r#"{"version":1,"mode":"list","tabs":[],"active":null,"favorites":[],"permission":true}"#,
        r#"{"version":1,"mode":"list","tabs":[{"id":"a","history":["root"],"cursor":1}],"active":"a","favorites":[]}"#,
        r#"{"version":1,"mode":"list","tabs":[{"id":"a","history":["C:\\private"],"cursor":0}],"active":"a","favorites":[]}"#,
    ] {
        store
            .connection
            .execute(
                "INSERT OR REPLACE INTO fileforge_fixture_session VALUES(1,?1)",
                params![payload],
            )
            .unwrap();
        assert_eq!(store.load(&c), Err(FixtureSessionError::Invalid));
    }
    store
        .connection
        .execute(
            "UPDATE fileforge_fixture_session SET payload=?1",
            params!["x".repeat(MAX_PAYLOAD_BYTES + 1)],
        )
        .unwrap();
    assert_eq!(store.load(&c), Err(FixtureSessionError::Invalid));
}
struct OtherCatalog;
impl FileCatalog for OtherCatalog {
    fn list(&self, request: &ListRequest) -> Result<ListPage, FileError> {
        Ok(ListPage {
            items: vec![],
            offset: request.offset(),
            total: 0,
        })
    }
    fn metadata(&self, _: &EntryRef) -> Result<FileItem, FileError> {
        Err(FileError::NotFound)
    }
}
#[test]
fn rejected_foreign_session_cannot_replace_existing_fixture() {
    let c = FixtureCatalog::new();
    let store = FixtureSessionStore::in_memory().unwrap();
    let valid = sample(&c);
    store.save(&valid, FixtureViewMode::Grid).unwrap();
    let mut foreign = Navigator::default();
    foreign
        .open_tab(
            &OtherCatalog,
            Identifier::new("foreign").unwrap(),
            Location::Root(Identifier::new("another-volume").unwrap()),
        )
        .unwrap();
    assert_eq!(
        store.save(&foreign, FixtureViewMode::List),
        Err(FixtureSessionError::OutsideFixture)
    );
    assert_eq!(
        store.load(&c).unwrap(),
        Some((valid, FixtureViewMode::Grid))
    );
}
