//! Pure model aligned with the proposed DFU-005 reference semantics.
//! IDs correlate observations; they are never filesystem authority.
use crate::EntryKind;

pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub const MAX_PAGE_ITEMS: usize = 200;
const MAX_HISTORY: usize = 64;
const MAX_TERMS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileError {
    InvalidId,
    InvalidDisplay,
    InvalidMeasure,
    InvalidPage,
    OutsideRoot,
    NotFound,
    NotDirectory,
    InvalidHistory,
    InvalidIntent,
    InvalidIndex,
    Unavailable,
    AccessDenied,
    Cancelled,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Identifier(String);
impl Identifier {
    pub fn new(value: &str) -> Result<Self, FileError> {
        if !(1..=64).contains(&value.len())
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(FileError::InvalidId);
        }
        Ok(Self(value.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct EntryRef {
    pub root_id: Identifier,
    pub id: Identifier,
}
impl EntryRef {
    pub fn new(root: &str, item: &str) -> Result<Self, FileError> {
        Ok(Self {
            root_id: Identifier::new(root)?,
            id: Identifier::new(item)?,
        })
    }
}

// Display text is not a path parser and cannot authorize an OS operation.
fn display_safe(value: &str, max_bytes: usize) -> bool {
    !value.trim().is_empty()
        && value.len() <= max_bytes
        && !value.chars().any(|c| {
            c.is_control()
                || matches!(c,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}' |
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileItem {
    entry_ref: EntryRef,
    display_path: String,
    kind: EntryKind,
    size_bytes: Option<u64>,
    modified_unix_seconds: Option<i64>,
}
impl FileItem {
    pub fn new(
        entry_ref: EntryRef,
        display_path: &str,
        kind: EntryKind,
        size_bytes: Option<u64>,
        modified_unix_seconds: Option<i64>,
    ) -> Result<Self, FileError> {
        if !display_safe(display_path, 32768) {
            return Err(FileError::InvalidDisplay);
        }
        if size_bytes.is_some_and(|n| n > MAX_SAFE_INTEGER || kind != EntryKind::File)
            || modified_unix_seconds.is_some_and(|n| n.unsigned_abs() > MAX_SAFE_INTEGER)
        {
            return Err(FileError::InvalidMeasure);
        }
        Ok(Self {
            entry_ref,
            display_path: display_path.to_owned(),
            kind,
            size_bytes,
            modified_unix_seconds,
        })
    }
    pub fn entry_ref(&self) -> &EntryRef {
        &self.entry_ref
    }
    pub fn display_path(&self) -> &str {
        &self.display_path
    }
    pub fn kind(&self) -> EntryKind {
        self.kind
    }
    pub fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }
    pub fn modified_unix_seconds(&self) -> Option<i64> {
        self.modified_unix_seconds
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListRequest {
    root_id: Identifier,
    parent: Option<EntryRef>,
    offset: usize,
    limit: usize,
}
impl ListRequest {
    pub fn new(
        root_id: Identifier,
        parent: Option<EntryRef>,
        offset: usize,
        limit: usize,
    ) -> Result<Self, FileError> {
        if limit == 0
            || limit > MAX_PAGE_ITEMS
            || (offset as u64) > MAX_SAFE_INTEGER
            || offset.checked_add(limit).is_none()
        {
            return Err(FileError::InvalidPage);
        }
        if parent.as_ref().is_some_and(|p| p.root_id != root_id) {
            return Err(FileError::OutsideRoot);
        }
        Ok(Self {
            root_id,
            parent,
            offset,
            limit,
        })
    }
    pub fn root_id(&self) -> &Identifier {
        &self.root_id
    }
    pub fn parent(&self) -> Option<&EntryRef> {
        self.parent.as_ref()
    }
    pub fn offset(&self) -> usize {
        self.offset
    }
    pub fn limit(&self) -> usize {
        self.limit
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListPage {
    pub items: Vec<FileItem>,
    pub offset: usize,
    pub total: usize,
}

/// Read-only catalog contract. Its sole concrete adapter is a fixture.
/// A future native service must validate reference ownership and capabilities.
pub trait FileCatalog {
    fn list(&self, request: &ListRequest) -> Result<ListPage, FileError>;
    fn metadata(&self, entry: &EntryRef) -> Result<FileItem, FileError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tab {
    id: Identifier,
    current: EntryRef,
    history: Vec<EntryRef>,
}
impl Tab {
    pub fn new(
        id: Identifier,
        current: EntryRef,
        history: Vec<EntryRef>,
    ) -> Result<Self, FileError> {
        if history.len() > MAX_HISTORY || history.iter().any(|item| item.root_id != current.root_id)
        {
            return Err(FileError::InvalidHistory);
        }
        Ok(Self {
            id,
            current,
            history,
        })
    }
    pub fn id(&self) -> &Identifier {
        &self.id
    }
    pub fn current(&self) -> &EntryRef {
        &self.current
    }
    pub fn history(&self) -> &[EntryRef] {
        &self.history
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bookmark {
    target: EntryRef,
    label: String,
}
impl Bookmark {
    pub fn new(target: EntryRef, label: &str) -> Result<Self, FileError> {
        if !display_safe(label, 256) {
            return Err(FileError::InvalidDisplay);
        }
        Ok(Self {
            target,
            label: label.to_owned(),
        })
    }
    pub fn target(&self) -> &EntryRef {
        &self.target
    }
    pub fn label(&self) -> &str {
        &self.label
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationKind {
    Copy,
    Move,
    Rename,
    CreateDirectory,
    Trash,
    Delete,
}

/// Intent only: no execution interface, no permission, no result.
/// Destination is a directory reference when the operation needs one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationIntent {
    id: Identifier,
    source: Option<EntryRef>,
    destination: Option<EntryRef>,
    kind: OperationKind,
}
impl OperationIntent {
    pub fn new(
        id: Identifier,
        source: Option<EntryRef>,
        destination: Option<EntryRef>,
        kind: OperationKind,
    ) -> Result<Self, FileError> {
        let valid = match kind {
            OperationKind::Copy | OperationKind::Move => {
                source.is_some() && destination.is_some() && source != destination
            }
            OperationKind::CreateDirectory => source.is_none() && destination.is_some(),
            OperationKind::Rename | OperationKind::Trash | OperationKind::Delete => {
                source.is_some() && destination.is_none()
            }
        };
        if !valid {
            return Err(FileError::InvalidIntent);
        }
        Ok(Self {
            id,
            source,
            destination,
            kind,
        })
    }
    pub fn id(&self) -> &Identifier {
        &self.id
    }
    pub fn source(&self) -> Option<&EntryRef> {
        self.source.as_ref()
    }
    pub fn destination(&self) -> Option<&EntryRef> {
        self.destination.as_ref()
    }
    pub fn kind(&self) -> OperationKind {
        self.kind
    }
    /// Always unavailable in this preparatory module.
    pub fn status(&self) -> Result<(), FileError> {
        Err(FileError::Unavailable)
    }
}

/// Shape for an optional future index. No content scanning or persistence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchIndexRecord {
    entry: EntryRef,
    terms: Vec<String>,
}
impl SearchIndexRecord {
    pub fn new(entry: EntryRef, terms: Vec<String>) -> Result<Self, FileError> {
        if terms.len() > MAX_TERMS || terms.iter().any(|term| !display_safe(term, 128)) {
            return Err(FileError::InvalidIndex);
        }
        Ok(Self { entry, terms })
    }
    pub fn entry(&self) -> &EntryRef {
        &self.entry
    }
    pub fn terms(&self) -> &[String] {
        &self.terms
    }
}
