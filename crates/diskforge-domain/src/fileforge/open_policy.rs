//! P11-013: preparatory, offline association policy, not an opening service.
//! These are internal observations for future native adaptation; none confer
//! authority and none are serialized or accepted from a renderer. Even a
//! coherent observation returns a blocked state. The OS association cannot
//! yet be proven safe against a handler change or a path race.
use super::EntryRef;
use crate::EntryKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedIdentity {
    pub volume: u64,
    pub object: u128,
}
impl ObservedIdentity {
    fn valid(self) -> bool {
        self.volume != 0 && self.object != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedFormat {
    Utf8Text,
    Png,
    Jpeg,
    Unknown,
}

/// Not a root grant. The eventual native adapter must derive these facts
/// from the already-authorized root/session (#81/#98), read-only handles,
/// and verified metadata, not client declarations or cached scan rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenObservation {
    pub entry: EntryRef,
    pub selection_epoch: u64,
    pub root_identity: ObservedIdentity,
    pub file_identity: ObservedIdentity,
    pub basename: String,
    pub kind: EntryKind,
    pub local_ntfs: bool,
    pub containment_verified: bool,
    pub ordinary_attributes: bool,
    pub reparse: bool,
    pub links: u32,
    pub length: u64,
    pub modification_marker: u64,
    pub format: ObservedFormat,
}

/// The selection/session and root identity must be independently acquired
/// internally; no serialization, IPC or executable command exists here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenSelectionEvidence {
    pub entry: EntryRef,
    pub selection_epoch: u64,
    pub root_identity: ObservedIdentity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenRefusal {
    InvalidSelection,
    OutsideAuthorizedRoot,
    NonOrdinaryFile,
    UnsafeNameOrFormat,
    ChangedSinceSelection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenPreflight {
    /// Pure metadata checks agree. OS launch remains disabled until a native
    /// association and stable target proof are available and reviewed.
    BlockedUntilNativeAssociationProof,
}

fn expected_format(name: &str) -> Option<ObservedFormat> {
    // One ordinary basename only. No path, URL, ADS, DOS device, control,
    // bidi spoofing, ambiguous trailing separator or double-extension file.
    if name.is_empty()
        || name.len() > 255
        || name.trim() != name
        || name.ends_with('.')
        || name.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}' |
                    '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
                )
                || "<>:\"/\\|?*~".contains(c)
        })
    {
        return None;
    }
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || stem.contains('.') || stem.trim() != stem {
        return None;
    }
    let base = stem.to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || base.strip_prefix("COM").is_some_and(|n| {
        matches!(
            n,
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    }) || base.strip_prefix("LPT").is_some_and(|n| {
        matches!(
            n,
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    }) {
        return None;
    }
    match ext.to_ascii_lowercase().as_str() {
        "txt" => Some(ObservedFormat::Utf8Text),
        "png" => Some(ObservedFormat::Png),
        "jpeg" | "jpg" => Some(ObservedFormat::Jpeg),
        // Deliberately narrow candidate set. Executables, script formats,
        // shortcuts, .url, .html, active documents, archives, etc. rejected.
        _ => None,
    }
}

fn validate_observation(
    selection: &OpenSelectionEvidence,
    observed: &OpenObservation,
) -> Result<(), OpenRefusal> {
    if observed.entry != selection.entry
        || observed.selection_epoch != selection.selection_epoch
        || observed.root_identity != selection.root_identity
        || !observed.local_ntfs
        || !observed.containment_verified
        || observed.root_identity.volume != observed.file_identity.volume
    {
        return Err(OpenRefusal::OutsideAuthorizedRoot);
    }
    if !observed.file_identity.valid()
        || observed.kind != EntryKind::File
        || !observed.ordinary_attributes
        || observed.reparse
        || observed.links != 1
        || observed.file_identity == observed.root_identity
    {
        return Err(OpenRefusal::NonOrdinaryFile);
    }
    if expected_format(&observed.basename) != Some(observed.format) {
        return Err(OpenRefusal::UnsafeNameOrFormat);
    }
    Ok(())
}

/// Reject unsafe or changed observations. Success is **not permission** to
/// launch. A future adapter must bind the native dialog, stable handles,
/// authoritative metadata/content, and current association to the selected
/// identity without path/association races; otherwise refuse. Do not execute
/// command templates, shell strings or arbitrary registered viewers.
pub fn review_open_preflight(
    selection: &OpenSelectionEvidence,
    initial: &OpenObservation,
    fresh: &OpenObservation,
) -> Result<OpenPreflight, OpenRefusal> {
    if selection.selection_epoch == 0 || !selection.root_identity.valid() {
        return Err(OpenRefusal::InvalidSelection);
    }
    validate_observation(selection, initial)?;
    validate_observation(selection, fresh)?;
    if initial != fresh {
        return Err(OpenRefusal::ChangedSinceSelection);
    }
    Ok(OpenPreflight::BlockedUntilNativeAssociationProof)
}
