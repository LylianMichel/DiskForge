//! S11 operation preview only. No path, token, permission, executor, or effect.
use super::{EntryRef, FileCatalog, FileError, OperationIntent, OperationKind};
use crate::EntryKind;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildName(String);
impl ChildName {
    pub fn new(name: &str) -> Result<Self, DraftError> {
        // Conservative portable component, not a path and not a proof of
        // uniqueness or availability on a filesystem.
        if name.trim().is_empty()
            || matches!(name, "." | "..")
            || name.starts_with(' ')
            || name.ends_with([' ', '.'])
            || name.encode_utf16().count() > 255
            || name.to_ascii_lowercase().starts_with(".diskforge-")
            || name.chars().any(|c| {
                c.is_control()
                    || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                    || "<>:\"/\\|?*~".contains(c)
            })
        {
            return Err(DraftError::InvalidName);
        }
        let stem = name
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        let device = matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
        ) || stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                suffix.chars().count() == 1
                    && suffix
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
            });
        if device {
            return Err(DraftError::InvalidName);
        }
        Ok(Self(name.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProposedName {
    RetainOriginal,
    Explicit(ChildName),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftError {
    UnsupportedOperation,
    InvalidName,
    InvalidNameForOperation,
    Catalog(FileError),
    ReferenceMismatch,
    SourceNotOrdinaryFile,
    DestinationNotDirectory,
}
impl From<FileError> for DraftError {
    fn from(value: FileError) -> Self {
        Self::Catalog(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftRestriction {
    NativeCopyWorkflowRequired,
    CreateDirectoryUnavailable,
    RenameUnavailable,
    MoveUnavailable,
}

/// Exact shape-only proposal. Even a successful preview doesn't approve,
/// confirm, reserve, identify on disk, check collisions, or execute anything.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationDraft {
    intent: OperationIntent,
    name: ProposedName,
}
impl OperationDraft {
    pub fn new(intent: OperationIntent, name: ProposedName) -> Result<Self, DraftError> {
        match (intent.kind(), &name) {
            (OperationKind::Trash | OperationKind::Delete, _) => {
                return Err(DraftError::UnsupportedOperation)
            }
            (OperationKind::Copy | OperationKind::Move, ProposedName::RetainOriginal)
            | (OperationKind::CreateDirectory | OperationKind::Rename, ProposedName::Explicit(_)) =>
                {}
            _ => return Err(DraftError::InvalidNameForOperation),
        }
        Ok(Self { intent, name })
    }
    pub fn intent(&self) -> &OperationIntent {
        &self.intent
    }
    pub fn name(&self) -> &ProposedName {
        &self.name
    }

    /// Validate metadata observations only. The caller provides the
    /// already-selected source/destination catalogs. No parent resolution,
    /// volume identity, link-count, race, collision or authorization proved.
    /// Directory copy/move and rename are deliberately out of this increment.
    pub fn preview(
        &self,
        source_catalog: &impl FileCatalog,
        destination_catalog: &impl FileCatalog,
    ) -> Result<DraftRestriction, DraftError> {
        if let Some(source) = self.intent.source() {
            if observed_kind(source_catalog, source)? != EntryKind::File {
                return Err(DraftError::SourceNotOrdinaryFile);
            }
        }
        if let Some(destination) = self.intent.destination() {
            if observed_kind(destination_catalog, destination)? != EntryKind::Directory {
                return Err(DraftError::DestinationNotDirectory);
            }
        }
        Ok(match self.intent.kind() {
            OperationKind::Copy => DraftRestriction::NativeCopyWorkflowRequired,
            OperationKind::CreateDirectory => DraftRestriction::CreateDirectoryUnavailable,
            OperationKind::Rename => DraftRestriction::RenameUnavailable,
            OperationKind::Move => DraftRestriction::MoveUnavailable,
            OperationKind::Trash | OperationKind::Delete => {
                return Err(DraftError::UnsupportedOperation)
            }
        })
    }

    /// No state transition, permission, or effect can be triggered from draft.
    pub fn status(&self) -> Result<(), FileError> {
        Err(FileError::Unavailable)
    }
}

fn observed_kind(catalog: &impl FileCatalog, entry: &EntryRef) -> Result<EntryKind, DraftError> {
    let item = catalog.metadata(entry)?;
    if item.entry_ref() != entry {
        return Err(DraftError::ReferenceMismatch);
    }
    Ok(item.kind())
}
