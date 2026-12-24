//! Deterministic fictional adapter. Never converts any string into a Path.
use super::{EntryRef, FileCatalog, FileError, FileItem, Identifier, ListPage, ListRequest};
use crate::EntryKind;

pub struct FixtureCatalog {
    root_id: Identifier,
    entries: Vec<(Option<EntryRef>, FileItem)>,
}
impl FixtureCatalog {
    pub fn new() -> Self {
        let root_id = Identifier::new("fixture-files").expect("constant");
        let entry = |id, path, kind, size, date| {
            FileItem::new(
                EntryRef::new(root_id.as_str(), id).expect("constant"),
                path,
                kind,
                size,
                date,
            )
            .expect("constant")
        };
        let folder = entry(
            "folder",
            r"X:\FileForgeFixture\Dossiers",
            EntryKind::Directory,
            None,
            None,
        );
        let folder_ref = folder.entry_ref().clone();
        let entries = vec![
            (None, folder),
            (
                None,
                entry(
                    "empty",
                    r"X:\FileForgeFixture\vide.txt",
                    EntryKind::File,
                    Some(0),
                    Some(1_700_000_000),
                ),
            ),
            (
                None,
                entry(
                    "unknown",
                    r"X:\FileForgeFixture\mesure-inconnue.bin",
                    EntryKind::File,
                    None,
                    None,
                ),
            ),
            (
                None,
                entry(
                    "link",
                    r"X:\FileForgeFixture\lien-fictif",
                    EntryKind::Symlink,
                    None,
                    None,
                ),
            ),
            (
                Some(folder_ref),
                entry(
                    "unicode",
                    r"X:\FileForgeFixture\Dossiers\épreuve.txt",
                    EntryKind::File,
                    Some(42),
                    Some(1_700_000_001),
                ),
            ),
        ];
        Self { root_id, entries }
    }
    pub fn root_id(&self) -> &Identifier {
        &self.root_id
    }
}
impl Default for FixtureCatalog {
    fn default() -> Self {
        Self::new()
    }
}
impl FileCatalog for FixtureCatalog {
    fn list(&self, request: &ListRequest) -> Result<ListPage, FileError> {
        if request.root_id() != &self.root_id {
            return Err(FileError::OutsideRoot);
        }
        if let Some(parent) = request.parent() {
            if self.metadata(parent)?.kind() != EntryKind::Directory {
                return Err(FileError::NotDirectory);
            }
        }
        let matches: Vec<_> = self
            .entries
            .iter()
            .filter(|(parent, _)| parent.as_ref() == request.parent())
            .map(|(_, item)| item)
            .collect();
        let total = matches.len();
        let items = matches
            .into_iter()
            .skip(request.offset())
            .take(request.limit())
            .cloned()
            .collect();
        Ok(ListPage {
            items,
            offset: request.offset(),
            total,
        })
    }
    fn metadata(&self, entry: &EntryRef) -> Result<FileItem, FileError> {
        if entry.root_id != self.root_id {
            return Err(FileError::OutsideRoot);
        }
        self.entries
            .iter()
            .find(|(_, item)| item.entry_ref() == entry)
            .map(|(_, item)| item.clone())
            .ok_or(FileError::NotFound)
    }
}
