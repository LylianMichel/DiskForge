//! Navigation state only: validates observations through a read-only catalog.
//! No path construction, IPC, mutation, permissions or persistence.
use super::{Bookmark, EntryRef, FileCatalog, FileError, Identifier, ListRequest};

pub const MAX_TABS: usize = 16;
pub const MAX_NAV_HISTORY: usize = 64;
pub const MAX_BOOKMARKS: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Location {
    Root(Identifier),
    Directory(EntryRef),
}
impl Location {
    pub fn root_id(&self) -> &Identifier {
        match self {
            Self::Root(id) => id,
            Self::Directory(entry) => &entry.root_id,
        }
    }
    fn validate(&self, catalog: &impl FileCatalog) -> Result<(), FileError> {
        let parent = match self {
            Self::Root(_) => None,
            Self::Directory(entry) => Some(entry.clone()),
        };
        let request = ListRequest::new(self.root_id().clone(), parent, 0, 1)?;
        catalog.list(&request).map(|_| ())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavigationError {
    Catalog(FileError),
    TooManyTabs,
    DuplicateTab,
    NoTab,
    WrongRoot,
    NoHistory,
    TooManyBookmarks,
    DuplicateBookmark,
    BookmarkMissing,
}
impl From<FileError> for NavigationError {
    fn from(value: FileError) -> Self {
        Self::Catalog(value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavigationTab {
    id: Identifier,
    history: Vec<Location>,
    cursor: usize,
}
impl NavigationTab {
    pub fn id(&self) -> &Identifier {
        &self.id
    }
    pub fn current(&self) -> &Location {
        &self.history[self.cursor]
    }
    pub fn history(&self) -> &[Location] {
        &self.history
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn can_back(&self) -> bool {
        self.cursor > 0
    }
    pub fn can_forward(&self) -> bool {
        self.cursor + 1 < self.history.len()
    }
    fn navigate(
        &mut self,
        catalog: &impl FileCatalog,
        location: Location,
    ) -> Result<(), NavigationError> {
        if location.root_id() != self.current().root_id() {
            return Err(NavigationError::WrongRoot);
        }
        location.validate(catalog)?;
        if self.current() == &location {
            return Ok(());
        }
        self.history.truncate(self.cursor + 1);
        self.history.push(location);
        if self.history.len() > MAX_NAV_HISTORY {
            self.history.remove(0);
        }
        self.cursor = self.history.len() - 1;
        Ok(())
    }
    fn step(&mut self, catalog: &impl FileCatalog, back: bool) -> Result<(), NavigationError> {
        let target = if back {
            self.cursor.checked_sub(1)
        } else {
            self.cursor
                .checked_add(1)
                .filter(|i| *i < self.history.len())
        }
        .ok_or(NavigationError::NoHistory)?;
        // Revalidate an observation before moving the cursor. An unavailable
        // volume or stale reference never changes the existing tab silently.
        self.history[target].validate(catalog)?;
        self.cursor = target;
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Navigator {
    tabs: Vec<NavigationTab>,
    active: Option<usize>,
    bookmarks: Vec<Bookmark>,
}
impl Navigator {
    pub fn tabs(&self) -> &[NavigationTab] {
        &self.tabs
    }
    pub fn active_tab(&self) -> Option<&NavigationTab> {
        self.active.and_then(|i| self.tabs.get(i))
    }
    pub fn bookmarks(&self) -> &[Bookmark] {
        &self.bookmarks
    }
    fn active_mut(&mut self) -> Result<&mut NavigationTab, NavigationError> {
        self.active
            .and_then(|i| self.tabs.get_mut(i))
            .ok_or(NavigationError::NoTab)
    }
    pub fn open_tab(
        &mut self,
        catalog: &impl FileCatalog,
        id: Identifier,
        location: Location,
    ) -> Result<(), NavigationError> {
        if self.tabs.len() >= MAX_TABS {
            return Err(NavigationError::TooManyTabs);
        }
        if self.tabs.iter().any(|tab| tab.id() == &id) {
            return Err(NavigationError::DuplicateTab);
        }
        location.validate(catalog)?;
        self.tabs.push(NavigationTab {
            id,
            history: vec![location],
            cursor: 0,
        });
        self.active = Some(self.tabs.len() - 1);
        Ok(())
    }
    pub fn activate(&mut self, id: &Identifier) -> Result<(), NavigationError> {
        self.active = Some(
            self.tabs
                .iter()
                .position(|tab| tab.id() == id)
                .ok_or(NavigationError::NoTab)?,
        );
        Ok(())
    }
    pub fn close_tab(&mut self, id: &Identifier) -> Result<(), NavigationError> {
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id() == id)
            .ok_or(NavigationError::NoTab)?;
        self.tabs.remove(index);
        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(active) if active == index => Some(index.min(self.tabs.len() - 1)),
            Some(active) if active > index => Some(active - 1),
            previous => previous,
        };
        Ok(())
    }
    pub fn navigate(
        &mut self,
        catalog: &impl FileCatalog,
        location: Location,
    ) -> Result<(), NavigationError> {
        self.active_mut()?.navigate(catalog, location)
    }
    pub fn back(&mut self, catalog: &impl FileCatalog) -> Result<(), NavigationError> {
        self.active_mut()?.step(catalog, true)
    }
    pub fn forward(&mut self, catalog: &impl FileCatalog) -> Result<(), NavigationError> {
        self.active_mut()?.step(catalog, false)
    }
    pub fn add_bookmark(
        &mut self,
        catalog: &impl FileCatalog,
        bookmark: Bookmark,
    ) -> Result<(), NavigationError> {
        if self.bookmarks.len() >= MAX_BOOKMARKS {
            return Err(NavigationError::TooManyBookmarks);
        }
        if self
            .bookmarks
            .iter()
            .any(|item| item.target() == bookmark.target())
        {
            return Err(NavigationError::DuplicateBookmark);
        }
        Location::Directory(bookmark.target().clone()).validate(catalog)?;
        self.bookmarks.push(bookmark);
        Ok(())
    }
    pub fn remove_bookmark(&mut self, target: &EntryRef) -> Result<(), NavigationError> {
        let index = self
            .bookmarks
            .iter()
            .position(|item| item.target() == target)
            .ok_or(NavigationError::BookmarkMissing)?;
        self.bookmarks.remove(index);
        Ok(())
    }
    pub fn visit_bookmark(
        &mut self,
        catalog: &impl FileCatalog,
        target: &EntryRef,
    ) -> Result<(), NavigationError> {
        if !self
            .bookmarks
            .iter()
            .any(|bookmark| bookmark.target() == target)
        {
            return Err(NavigationError::BookmarkMissing);
        }
        self.navigate(catalog, Location::Directory(target.clone()))
    }
}
