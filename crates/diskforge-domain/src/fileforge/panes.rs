//! Two independent navigation states; no transfer/open/mutation actions.
use super::{FileCatalog, Identifier, ListRequest, Location, NavigationError, Navigator};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PaneId {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaneError {
    RightNotInitialized,
    RightAlreadyInitialized,
    RightHidden,
    Navigation(NavigationError),
}
impl From<NavigationError> for PaneError {
    fn from(error: NavigationError) -> Self {
        Self::Navigation(error)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DualPane {
    left: Navigator,
    right: Option<Navigator>,
    right_visible: bool,
    active: PaneId,
}
impl DualPane {
    pub fn from_left(left: Navigator) -> Self {
        Self {
            left,
            ..Self::default()
        }
    }
    pub fn active_pane(&self) -> PaneId {
        self.active
    }
    pub fn is_dual(&self) -> bool {
        self.right_visible
    }
    pub fn panel(&self, id: PaneId) -> Option<&Navigator> {
        match id {
            PaneId::Left => Some(&self.left),
            PaneId::Right if self.right_visible => self.right.as_ref(),
            PaneId::Right => None,
        }
    }
    pub fn panel_mut(&mut self, id: PaneId) -> Option<&mut Navigator> {
        match id {
            PaneId::Left => Some(&mut self.left),
            PaneId::Right if self.right_visible => self.right.as_mut(),
            PaneId::Right => None,
        }
    }
    pub fn initialize_right(
        &mut self,
        catalog: &impl FileCatalog,
        id: Identifier,
        location: Location,
    ) -> Result<(), PaneError> {
        if self.right.is_some() {
            return Err(PaneError::RightAlreadyInitialized);
        }
        let mut right = Navigator::default();
        right.open_tab(catalog, id, location)?;
        self.right = Some(right);
        self.right_visible = true;
        self.active = PaneId::Right;
        Ok(())
    }
    pub fn hide_right(&mut self) {
        // Keep navigation and selection state. This is a presentation action,
        // not cancellation/closing a job or deletion of persisted data.
        self.right_visible = false;
        self.active = PaneId::Left;
    }
    pub fn show_right(&mut self, catalog: &impl FileCatalog) -> Result<(), PaneError> {
        let right = self.right.as_ref().ok_or(PaneError::RightNotInitialized)?;
        // Revalidate active observation before presenting it; no path lookup
        // or permission restoration directly from the saved reference.
        if let Some(tab) = right.active_tab() {
            let location = tab.current();
            let parent = match location {
                Location::Root(_) => None,
                Location::Directory(entry) => Some(entry.clone()),
            };
            let request = ListRequest::new(location.root_id().clone(), parent, 0, 1)
                .map_err(NavigationError::from)?;
            catalog.list(&request).map_err(NavigationError::from)?;
        }
        self.right_visible = true;
        Ok(())
    }
    pub fn focus(&mut self, id: PaneId) -> Result<(), PaneError> {
        if self.panel(id).is_none() {
            return Err(PaneError::RightHidden);
        }
        self.active = id;
        Ok(())
    }
    pub fn navigate_active(
        &mut self,
        catalog: &impl FileCatalog,
        location: Location,
    ) -> Result<(), PaneError> {
        let pane = self.active;
        self.panel_mut(pane)
            .ok_or(PaneError::RightHidden)?
            .navigate(catalog, location)?;
        Ok(())
    }
    pub fn back_active(&mut self, catalog: &impl FileCatalog) -> Result<(), PaneError> {
        let pane = self.active;
        self.panel_mut(pane)
            .ok_or(PaneError::RightHidden)?
            .back(catalog)?;
        Ok(())
    }
    pub fn forward_active(&mut self, catalog: &impl FileCatalog) -> Result<(), PaneError> {
        let pane = self.active;
        self.panel_mut(pane)
            .ok_or(PaneError::RightHidden)?
            .forward(catalog)?;
        Ok(())
    }
}
