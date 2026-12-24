//! SQLite persistence prototype for FileForge *fictional* sessions only.
//! No production DB path, renderer command, capability or live token is stored.
use diskforge_domain::fileforge::{
    Bookmark, EntryRef, FileCatalog, Identifier, Location, NavigationError, Navigator,
    MAX_BOOKMARKS, MAX_NAV_HISTORY, MAX_TABS,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;
const FIXTURE_ROOT: &str = "fixture-files";
const MAX_PAYLOAD_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixtureViewMode {
    List,
    Grid,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Landmark {
    Root,
    Folder,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TabHint {
    id: String,
    history: Vec<Landmark>,
    cursor: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FavoriteHint {
    target: Landmark,
    label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    mode: FixtureViewMode,
    tabs: Vec<TabHint>,
    active: Option<String>,
    favorites: Vec<FavoriteHint>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FixtureSessionError {
    OutsideFixture,
    Invalid,
    Storage,
    Navigation(NavigationError),
}
impl From<NavigationError> for FixtureSessionError {
    fn from(error: NavigationError) -> Self {
        Self::Navigation(error)
    }
}
fn landmark(location: &Location) -> Result<Landmark, FixtureSessionError> {
    match location {
        Location::Root(id) if id.as_str() == FIXTURE_ROOT => Ok(Landmark::Root),
        Location::Directory(entry)
            if entry.root_id.as_str() == FIXTURE_ROOT && entry.id.as_str() == "folder" =>
        {
            Ok(Landmark::Folder)
        }
        _ => Err(FixtureSessionError::OutsideFixture),
    }
}
fn location(hint: Landmark) -> Location {
    match hint {
        Landmark::Root => Location::Root(Identifier::new(FIXTURE_ROOT).expect("constant")),
        Landmark::Folder => {
            Location::Directory(EntryRef::new(FIXTURE_ROOT, "folder").expect("constant"))
        }
    }
}
fn document(nav: &Navigator, mode: FixtureViewMode) -> Result<Document, FixtureSessionError> {
    let tabs = nav
        .tabs()
        .iter()
        .map(|tab| {
            Ok(TabHint {
                id: tab.id().as_str().to_owned(),
                history: tab
                    .history()
                    .iter()
                    .map(landmark)
                    .collect::<Result<_, _>>()?,
                cursor: tab.cursor(),
            })
        })
        .collect::<Result<Vec<_>, FixtureSessionError>>()?;
    let favorites = nav
        .bookmarks()
        .iter()
        .map(|favorite| {
            Ok(FavoriteHint {
                target: landmark(&Location::Directory(favorite.target().clone()))?,
                label: favorite.label().to_owned(),
            })
        })
        .collect::<Result<Vec<_>, FixtureSessionError>>()?;
    Ok(Document {
        version: VERSION,
        mode,
        tabs,
        active: nav.active_tab().map(|tab| tab.id().as_str().to_owned()),
        favorites,
    })
}
fn restore(
    doc: Document,
    catalog: &impl FileCatalog,
) -> Result<(Navigator, FixtureViewMode), FixtureSessionError> {
    if doc.version != VERSION
        || doc.tabs.len() > MAX_TABS
        || doc.favorites.len() > MAX_BOOKMARKS
        || doc.active.is_some() != !doc.tabs.is_empty()
    {
        return Err(FixtureSessionError::Invalid);
    }
    let mut nav = Navigator::default();
    for tab in doc.tabs {
        let id = Identifier::new(&tab.id).map_err(|_| FixtureSessionError::Invalid)?;
        if tab.history.is_empty()
            || tab.history.len() > MAX_NAV_HISTORY
            || tab.cursor >= tab.history.len()
            || tab.history.windows(2).any(|p| p[0] == p[1])
        {
            return Err(FixtureSessionError::Invalid);
        }
        nav.open_tab(catalog, id.clone(), location(tab.history[0]))?;
        for hint in tab.history.iter().skip(1) {
            nav.navigate(catalog, location(*hint))?;
        }
        for _ in tab.cursor + 1..tab.history.len() {
            nav.back(catalog)?;
        }
    }
    for favorite in doc.favorites {
        let Location::Directory(target) = location(favorite.target) else {
            return Err(FixtureSessionError::Invalid);
        };
        let bookmark =
            Bookmark::new(target, &favorite.label).map_err(|_| FixtureSessionError::Invalid)?;
        nav.add_bookmark(catalog, bookmark)?;
    }
    if let Some(active) = doc.active {
        nav.activate(&Identifier::new(&active).map_err(|_| FixtureSessionError::Invalid)?)?;
    }
    Ok((nav, doc.mode))
}

/// Only an isolated synthetic database is constructible through this facade.
/// Real persistence must be integrated with DFU-009 and a separate consented,
/// non-authorizing representation; no production DB path argument exists.
pub struct FixtureSessionStore {
    connection: Connection,
}
impl FixtureSessionStore {
    pub fn in_memory() -> Result<Self, FixtureSessionError> {
        Self::from_fixture_connection(
            Connection::open_in_memory().map_err(|_| FixtureSessionError::Storage)?,
        )
    }
    fn from_fixture_connection(connection: Connection) -> Result<Self, FixtureSessionError> {
        connection
            .execute_batch("PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;")
            .map_err(|_| FixtureSessionError::Storage)?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|_| FixtureSessionError::Storage)?;
        if version == 0 {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |row| row.get(0),
                )
                .map_err(|_| FixtureSessionError::Storage)?;
            if count != 0 {
                return Err(FixtureSessionError::Invalid);
            }
            connection.execute_batch("BEGIN IMMEDIATE;
             CREATE TABLE fileforge_fixture_session(id INTEGER PRIMARY KEY CHECK(id=1), payload TEXT NOT NULL);
             PRAGMA user_version=1; COMMIT;").map_err(|_|FixtureSessionError::Storage)?;
        } else if version != 1 {
            return Err(FixtureSessionError::Invalid);
        }
        Ok(Self { connection })
    }
    pub fn save(&self, nav: &Navigator, mode: FixtureViewMode) -> Result<(), FixtureSessionError> {
        let payload = serde_json::to_string(&document(nav, mode)?)
            .map_err(|_| FixtureSessionError::Invalid)?;
        if payload.len() > MAX_PAYLOAD_BYTES {
            return Err(FixtureSessionError::Invalid);
        }
        // Single atomic statement; a failed encode/validation never overwrites history.
        self.connection.execute("INSERT INTO fileforge_fixture_session(id,payload) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",params![payload]).map_err(|_|FixtureSessionError::Storage)?;
        Ok(())
    }
    pub fn load(
        &self,
        catalog: &impl FileCatalog,
    ) -> Result<Option<(Navigator, FixtureViewMode)>, FixtureSessionError> {
        // Bound by bytes before returning payload to the Rust JSON parser.
        let row:Option<(i64,Option<String>)>=self.connection.query_row(
            "SELECT length(CAST(payload AS BLOB)), CASE WHEN length(CAST(payload AS BLOB)) <= ?1 THEN payload ELSE NULL END FROM fileforge_fixture_session WHERE id=1",
            params![MAX_PAYLOAD_BYTES as i64],|row|Ok((row.get(0)?,row.get(1)?))
        ).optional().map_err(|_|FixtureSessionError::Storage)?;
        let Some((length, Some(payload))) = row else {
            return if row.is_some() {
                Err(FixtureSessionError::Invalid)
            } else {
                Ok(None)
            };
        };
        if length < 1 || length as usize != payload.len() {
            return Err(FixtureSessionError::Invalid);
        }
        let doc =
            serde_json::from_str::<Document>(&payload).map_err(|_| FixtureSessionError::Invalid)?;
        // Every landmark is mapped to a fresh synthetic reference and
        // revalidated by catalog. Never replay a persisted permission.
        restore(doc, catalog).map(Some)
    }
}

#[cfg(test)]
mod tests;
