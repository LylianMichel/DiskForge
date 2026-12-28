//! Native-only root-level choices from existing observations; no scan,
//! content read, handler lookup, or authority granted by a displayed label.
use super::*;

pub(crate) const MAX_TXT_BYTES: u64 = 256 * 1024;
const MAX_TXT_CHOICES: usize = 64;

pub(crate) struct TxtCandidate {
    pub(crate) entry: EntryRef,
    pub(crate) label: String,
    pub(crate) size: u64,
    identity: Identity,
}

// Initial native selector is deliberately restricted to unambiguous ASCII
// basenames in the selected folder itself. Nested entries are not supported.
fn candidate(catalog: &NativeCatalog, item: &Observed) -> Option<TxtCandidate> {
    let name = checked_name(OsStr::new(&item.name)).ok()?;
    let (stem, ext) = name.rsplit_once('.')?;
    if item.parent.is_some()
        || item.item.kind() != EntryKind::File
        || !ext.eq_ignore_ascii_case("txt")
        || stem.is_empty()
        || stem.trim() != stem
        || !stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_'))
        || name.len() > 255
    {
        return None;
    }
    let size = item.item.size_bytes()?;
    let identity = item.file_identity?;
    if size > MAX_TXT_BYTES
        || identity.0 == 0
        || identity.1 == 0
        || identity.0 != catalog.root_identity.0
        || identity == catalog.root_identity
    {
        return None;
    }
    Some(TxtCandidate {
        entry: item.item.entry_ref().clone(),
        label: name.to_owned(),
        size,
        identity,
    })
}

impl NativeCatalog {
    pub(crate) fn observed_txt_choices(&self) -> Result<Vec<TxtCandidate>, FileError> {
        if self.volume_scope.is_some() || self.volume_binding.is_some() {
            return Err(FileError::AccessDenied);
        }
        self.validate_root_binding()?;
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        // A missing root page is not permission to enumerate it now.
        let Some(ids) = data.pages.get(&None) else {
            return Ok(Vec::new());
        };
        let mut choices = Vec::new();
        for id in ids {
            let item = data.entries.get(id).ok_or(FileError::Unavailable)?;
            if let Some(choice) = candidate(self, item) {
                if choices.len() == MAX_TXT_CHOICES {
                    return Err(FileError::Unavailable);
                }
                choices.push(choice);
            }
        }
        // Reject ambiguous case-only choices instead of guessing at a label.
        choices.sort_by_key(|item| item.label.to_ascii_lowercase());
        if choices
            .windows(2)
            .any(|w| w[0].label.eq_ignore_ascii_case(&w[1].label))
        {
            return Err(FileError::Unavailable);
        }
        Ok(choices)
    }

    pub(crate) fn validate_txt_candidate(&self, choice: &TxtCandidate) -> Result<(), FileError> {
        if self.volume_scope.is_some() || self.volume_binding.is_some() {
            return Err(FileError::AccessDenied);
        }
        self.checked_ref(&choice.entry)?;
        self.validate_root_binding()?;
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        let item = data
            .entries
            .get(choice.entry.id.as_str())
            .ok_or(FileError::NotFound)?;
        let current = candidate(self, item).ok_or(FileError::Unavailable)?;
        if current.entry != choice.entry
            || current.label != choice.label
            || current.size != choice.size
            || current.identity != choice.identity
            || !data
                .pages
                .get(&None)
                .is_some_and(|ids| ids.iter().any(|id| id == choice.entry.id.as_str()))
            // Existing metadata-only no-follow open checks ordinary attributes,
            // single link, size, and identity. No FILE_READ_DATA or content.
            || edits::observe_file(&self.root, &item.name, choice.size) != Some(choice.identity)
        {
            return Err(FileError::Unavailable);
        }
        self.validate_root_binding()?;
        Ok(())
    }
}
