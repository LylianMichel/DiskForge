//! Optional explicit read-only application inventory. No renderer IPC,
//! launcher, cache, path argument, filesystem scan or OS mutation.
use diskforge_domain::application_inventory::{
    normalize_inventory, AppObservation, AppSize, ApplicationInventory, InventorySource,
    RegistryScope, RegistryView, SourceBatch, SourceStatus, MAX_OBSERVATIONS, MAX_TEXT_BYTES,
};
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::time::{Duration, Instant};

pub mod settings_handoff;
#[cfg(all(windows, target_pointer_width = "64"))]
mod windows;

const MAX_DURATION: Duration = Duration::from_secs(10);
const MACHINE64: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::Native64);
const MACHINE32: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::X86);
const USER64: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::Native64);
const USER32: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::X86);

/// Trusted Rust only. Not a permission provider or deserializable IPC grant;
/// the future native host must obtain explicit consent before constructing it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InventoryIntent {
    Disabled,
    ExplicitReadOnly,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryFailure {
    Disabled,
    Cancelled,
    Unsupported,
    Contract,
}

/// Only display metadata; raw registry identifiers remain internal and are
/// never returned to a renderer, journal or export.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRow {
    pub display_name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub estimated_bytes: Option<u64>,
    pub size_kind: &'static str,
    pub provenance: Vec<&'static str>,
    pub observation_count: usize,
    pub conflicting_metadata: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCoverage {
    pub source: &'static str,
    pub status: &'static str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeApplicationInventory {
    pub apps: Vec<ApplicationRow>,
    pub sources: Vec<SourceCoverage>,
    pub partial: bool,
    pub grouped_duplicates: usize,
    pub conflicting_identities: usize,
    pub rejected_observations: usize,
    pub omitted_or_invalid_entries: usize,
    /// Always absent; overlapping registrations/shared bytes not summed.
    pub total_bytes: Option<u64>,
}

fn source_label(source: InventorySource) -> &'static str {
    match source {
        MACHINE64 => "machine64",
        MACHINE32 => "machineX86",
        USER64 => "currentUserShared",
        USER32 => "currentUserX86Alias",
        InventorySource::PackagesCurrentUser => "packagesCurrentUser",
    }
}
fn status_label(status: SourceStatus) -> &'static str {
    match status {
        SourceStatus::Observed => "observed",
        SourceStatus::Partial => "partial",
        SourceStatus::AccessDenied => "accessDenied",
        SourceStatus::Unsupported => "unsupported",
        SourceStatus::NotRequested => "notRequested",
        SourceStatus::NotPresent => "notPresent",
        SourceStatus::SharedWithNative => "sharedWithNative",
    }
}

fn project(
    report: ApplicationInventory,
    omitted_or_invalid_entries: usize,
) -> NativeApplicationInventory {
    let partial = report.partial() || omitted_or_invalid_entries != 0;
    NativeApplicationInventory {
        apps: report
            .apps
            .into_iter()
            .map(|app| {
                let estimated_bytes = match app.size {
                    AppSize::EstimatedBytes(_) => app.size.display_bytes(),
                    // This collector cannot establish measured/exclusive bytes.
                    _ => None,
                };
                ApplicationRow {
                    display_name: app.display_name,
                    publisher: app.publisher,
                    version: app.version,
                    estimated_bytes,
                    size_kind: if estimated_bytes.is_some() {
                        "estimated"
                    } else {
                        "unknown"
                    },
                    provenance: app.sources.into_iter().map(source_label).collect(),
                    observation_count: app.observation_count,
                    conflicting_metadata: app.conflicting_metadata,
                }
            })
            .collect(),
        sources: report
            .sources
            .into_iter()
            .map(|(source, status)| SourceCoverage {
                source: source_label(source),
                status: status_label(status),
            })
            .collect(),
        partial,
        grouped_duplicates: report.grouped_duplicates,
        conflicting_identities: report.conflicting_identities,
        rejected_observations: report.rejected_observations,
        omitted_or_invalid_entries,
        total_bytes: None,
    }
}

pub fn collect_native_inventory(
    intent: InventoryIntent,
    cancel: &CancellationToken,
) -> Result<NativeApplicationInventory, InventoryFailure> {
    if intent != InventoryIntent::ExplicitReadOnly {
        return Err(InventoryFailure::Disabled);
    }
    if cancel.is_cancelled() {
        return Err(InventoryFailure::Cancelled);
    }
    #[cfg(all(windows, target_pointer_width = "64"))]
    {
        let mut budget = Budget::new(cancel);
        let mut batches = Vec::new();
        let mut omitted = 0;
        for source in [MACHINE64, MACHINE32, USER64] {
            let (batch, rejected) = windows::observe_source(source, &mut budget);
            batches.push(batch);
            omitted += rejected;
        }
        // HKCU\Software is documented shared. Do not query it twice.
        batches.push(SourceBatch {
            source: USER32,
            status: SourceStatus::SharedWithNative,
            observations: Vec::new(),
        });
        if cancel.is_cancelled() {
            return Err(InventoryFailure::Cancelled);
        }
        let report = normalize_inventory(batches).map_err(|_| InventoryFailure::Contract)?;
        Ok(project(report, omitted))
    }
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    {
        Err(InventoryFailure::Unsupported)
    }
}

#[derive(Clone, Copy)]
enum Field {
    DisplayName,
    Publisher,
    Version,
    WindowsInstaller,
    EstimatedSize,
}
#[cfg(all(windows, target_pointer_width = "64"))]
impl Field {
    fn name(self) -> &'static str {
        match self {
            Self::DisplayName => "DisplayName",
            Self::Publisher => "Publisher",
            Self::Version => "DisplayVersion",
            Self::WindowsInstaller => "WindowsInstaller",
            Self::EstimatedSize => "EstimatedSize",
        }
    }
}

enum RawValue {
    Text(Vec<u8>),
    Dword(Vec<u8>),
    Other,
}

/// Strict registry UTF-16 REG_SZ. No expansion, indirect resource lookup,
/// truncation, invalid Unicode or embedded NUL. Metadata is never a path.
fn decode_text(raw: RawValue) -> Result<String, ()> {
    let RawValue::Text(bytes) = raw else {
        return Err(());
    };
    if bytes.len() < 2 || bytes.len() > MAX_TEXT_BYTES * 2 + 2 || bytes.len() % 2 != 0 {
        return Err(());
    }
    let units: Vec<_> = bytes
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    if units.last() != Some(&0) || units[..units.len() - 1].contains(&0) {
        return Err(());
    }
    let text = String::from_utf16(&units[..units.len() - 1]).map_err(|_| ())?;
    if text.trim().is_empty()
        || text.len() > MAX_TEXT_BYTES
        || text.contains(['\\'])
        || text.contains("://")
        || text.starts_with('/')
        || (text.as_bytes().get(1) == Some(&b':') && text.as_bytes().get(2) == Some(&b'/'))
    {
        return Err(());
    }
    Ok(text)
}

fn decode_dword(raw: RawValue) -> Result<u32, ()> {
    let RawValue::Dword(bytes) = raw else {
        return Err(());
    };
    let bytes: [u8; 4] = bytes.try_into().map_err(|_| ())?;
    Ok(u32::from_le_bytes(bytes))
}

fn safe_subkey(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TEXT_BYTES
        && !name.contains(['\\', '/', '\0'])
        && name != "."
        && name != ".."
        && !name.chars().any(|c| c.is_control())
}

fn row_from_values(
    subkey: String,
    mut get: impl FnMut(Field) -> Result<Option<RawValue>, ()>,
) -> (Option<AppObservation>, bool) {
    if !safe_subkey(&subkey) {
        return (None, false);
    }
    let display_name = match get(Field::DisplayName).and_then(|v| v.map(decode_text).transpose()) {
        Ok(Some(name)) => name,
        _ => return (None, false),
    };
    let mut valid = true;
    let mut opt_text = |field| match get(field).and_then(|v| v.map(decode_text).transpose()) {
        Ok(value) => value,
        Err(()) => {
            valid = false;
            None
        }
    };
    let publisher = opt_text(Field::Publisher);
    let version = opt_text(Field::Version);
    let mut opt_dword = |field| match get(field).and_then(|v| v.map(decode_dword).transpose()) {
        Ok(value) => value,
        Err(()) => {
            valid = false;
            None
        }
    };
    let installer = opt_dword(Field::WindowsInstaller);
    let estimated_kib = opt_dword(Field::EstimatedSize);
    if installer.is_some_and(|v| !matches!(v, 0 | 1)) {
        valid = false;
    }
    (
        Some(AppObservation::Registry {
            subkey,
            windows_installer: installer == Some(1),
            display_name,
            publisher,
            version,
            estimated_kib,
        }),
        valid,
    )
}

struct Budget<'a> {
    cancel: &'a CancellationToken,
    visited: usize,
    start: Instant,
}
impl<'a> Budget<'a> {
    fn new(cancel: &'a CancellationToken) -> Self {
        Self {
            cancel,
            visited: 0,
            start: Instant::now(),
        }
    }
    fn available(&self) -> bool {
        !self.cancel.is_cancelled()
            && self.visited < MAX_OBSERVATIONS
            && self.start.elapsed() < MAX_DURATION
    }
    fn count(&mut self) -> bool {
        if !self.available() {
            return false;
        }
        self.visited += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(s: &str) -> RawValue {
        RawValue::Text(
            s.encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect(),
        )
    }
    fn dword(n: u32) -> RawValue {
        RawValue::Dword(n.to_le_bytes().to_vec())
    }
    #[test]
    fn actual_decoder_preserves_declared_estimate_and_rejects_malformed_values() {
        let (row, valid) = row_from_values("fixture-app".into(), |field| {
            Ok(match field {
                Field::DisplayName => Some(text("Application fictive")),
                Field::EstimatedSize => Some(dword(3)),
                _ => None,
            })
        });
        assert!(valid);
        let report = normalize_inventory(vec![SourceBatch {
            source: MACHINE64,
            status: SourceStatus::Observed,
            observations: vec![row.unwrap()],
        }])
        .unwrap();
        let view = project(report, 0);
        assert_eq!(view.apps[0].estimated_bytes, Some(3072));
        assert_eq!(view.apps[0].size_kind, "estimated");
        assert!(view.total_bytes.is_none());
        let serialized = serde_json::to_string(&view).unwrap();
        assert!(!serialized.contains("fixture-app"));
        assert!(!serialized.contains("UninstallString"));
        assert!(decode_text(RawValue::Text(vec![65, 0])).is_err());
        assert!(decode_text(RawValue::Text(vec![65, 0, 0, 0, 66, 0, 0, 0])).is_err());
        assert!(decode_text(RawValue::Text(vec![0, 216, 0, 0])).is_err());
        assert!(decode_text(text("C:\\private\\file")).is_err());
        assert!(decode_dword(RawValue::Other).is_err());
        assert!(decode_dword(RawValue::Dword(vec![1, 0])).is_err());
        let (row, valid) = row_from_values("fixture-bad".into(), |field| {
            Ok(match field {
                Field::DisplayName => Some(text("Test")),
                Field::EstimatedSize => Some(RawValue::Other),
                _ => None,
            })
        });
        assert!(!valid);
        assert!(matches!(
            row,
            Some(AppObservation::Registry {
                estimated_kib: None,
                ..
            })
        ));
        let (row, valid) = row_from_values("other\\key".into(), |_| {
            panic!("invalid key must not query")
        });
        assert!(row.is_none() && !valid);
    }
    #[test]
    fn disabled_cancelled_never_read_and_budget_counts_even_rejected_entries() {
        #[cfg(not(all(windows, target_pointer_width = "64")))]
        assert!(matches!(
            collect_native_inventory(
                InventoryIntent::ExplicitReadOnly,
                &CancellationToken::default()
            ),
            Err(InventoryFailure::Unsupported)
        ));
        let token = CancellationToken::default();
        assert!(matches!(
            collect_native_inventory(InventoryIntent::Disabled, &token),
            Err(InventoryFailure::Disabled)
        ));
        let mut budget = Budget::new(&token);
        for _ in 0..MAX_OBSERVATIONS {
            assert!(budget.count());
        }
        assert!(!budget.count());
        token.cancel();
        assert!(matches!(
            collect_native_inventory(InventoryIntent::ExplicitReadOnly, &token),
            Err(InventoryFailure::Cancelled)
        ));
        assert!(!Budget::new(&token).available());
    }
    #[test]
    fn shared_view_alias_no_duplicate_and_no_total() {
        let report = normalize_inventory(vec![
            SourceBatch {
                source: USER64,
                status: SourceStatus::Observed,
                observations: vec![],
            },
            SourceBatch {
                source: USER32,
                status: SourceStatus::SharedWithNative,
                observations: vec![],
            },
        ])
        .unwrap();
        let view = project(report, 0);
        assert!(view.apps.is_empty() && view.total_bytes.is_none());
        assert!(view.partial); // packages not queried
        assert!(view
            .sources
            .iter()
            .any(|s| s.source == "currentUserX86Alias" && s.status == "sharedWithNative"));
    }
    #[test]
    fn disabled_cancel_confirm_never_produce_a_launcher() {
        use settings_handoff::{HandoffOutcome, NativeDecision, ReviewMode, SettingsReview};
        assert!(matches!(
            SettingsReview::prepare(ReviewMode::Disabled),
            Err(HandoffOutcome::Disabled)
        ));
        assert_eq!(
            SettingsReview::prepare(ReviewMode::ContractOnly)
                .unwrap()
                .complete(NativeDecision::Cancel),
            HandoffOutcome::Cancelled
        );
        let done = SettingsReview::prepare(ReviewMode::ContractOnly)
            .unwrap()
            .complete(NativeDecision::Confirm);
        assert_eq!(done, HandoffOutcome::ConfirmedNotExecuted);
        assert_eq!(
            serde_json::to_string(&done).unwrap(),
            "\"confirmedNotExecuted\""
        );
    }
}
