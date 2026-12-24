//! Préparation DFU-026. Les adaptateurs normalisent des observations en mémoire.
//! Ils ne lisent ni le registre ni le système de fichiers et n'exécutent rien.
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OBSERVATIONS: usize = 10_000;
pub const MAX_TEXT_BYTES: usize = 1024;
const MAX_JS_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegistryScope {
    Machine,
    CurrentUser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegistryView {
    Native64,
    X86,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InventorySource {
    UninstallRegistry(RegistryScope, RegistryView),
    PackagesCurrentUser,
}

pub const SOURCES: [InventorySource; 5] = [
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::Native64),
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::X86),
    InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::Native64),
    InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::X86),
    InventorySource::PackagesCurrentUser,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Observed,
    Partial,
    AccessDenied,
    Unsupported,
    NotRequested,
    /// Fixed source key absent, not a failed enumeration.
    NotPresent,
    /// Known shared HKCU view, represented once by the native view.
    SharedWithNative,
}

/// Pas d'URL, chemin d'installation, SID ou chaîne de désinstallation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppObservation {
    Registry {
        subkey: String,
        windows_installer: bool,
        display_name: String,
        publisher: Option<String>,
        version: Option<String>,
        /// Valeur DWORD EstimatedSize normalisée par l'adaptateur (Kio).
        estimated_kib: Option<u32>,
    },
    Package {
        full_name: String,
        display_name: String,
        publisher: Option<String>,
        version: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceBatch {
    pub source: InventorySource,
    pub status: SourceStatus,
    pub observations: Vec<AppObservation>,
}

/// Clé interne et non une autorisation d'ouverture/désinstallation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppIdentity {
    Msi(RegistryScope, String),
    Registry(RegistryScope, RegistryView, String),
    PackageCurrentUser(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppSize {
    /// Catégorie réservée à une future source de mesure vérifiée; aucune des
    /// observations du registre ou de packages ne peut créer cette variante.
    MeasuredLogicalBytes(u64),
    EstimatedBytes(u64),
    Unknown,
}

impl AppSize {
    pub fn display_bytes(self) -> Option<u64> {
        match self {
            Self::MeasuredLogicalBytes(bytes) | Self::EstimatedBytes(bytes)
                if bytes <= MAX_JS_INTEGER =>
            {
                Some(bytes)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryApp {
    pub identity: AppIdentity,
    pub display_name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub size: AppSize,
    pub sources: BTreeSet<InventorySource>,
    /// Marque même les doublons regroupés pour rendre la déduplication visible.
    pub observation_count: usize,
    /// Des métadonnées incompatibles pour la même identité ne prouvent pas
    /// l'existence de deux applications ni une taille connue.
    pub conflicting_metadata: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationInventory {
    pub apps: Vec<InventoryApp>,
    pub sources: BTreeMap<InventorySource, SourceStatus>,
    pub rejected_observations: usize,
    pub grouped_duplicates: usize,
    pub conflicting_identities: usize,
}

impl ApplicationInventory {
    /// Les applications peuvent partager des fichiers ou apparaître dans deux
    /// sources différentes. Même un inventaire exhaustif n'autorise aucun total.
    pub fn total_bytes(&self) -> Option<u64> {
        None
    }

    pub fn partial(&self) -> bool {
        self.rejected_observations != 0
            || self.conflicting_identities != 0
            || self.sources.values().any(|status| {
                !matches!(
                    status,
                    SourceStatus::Observed
                        | SourceStatus::NotPresent
                        | SourceStatus::SharedWithNative
                )
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryError {
    DuplicateSource,
    UnexpectedRecords,
    ObservationLimit,
}

fn safe_text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_TEXT_BYTES
        && !value.chars().any(|c| {
            c.is_control()
                || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

fn optional_text(value: &Option<String>) -> bool {
    value.as_ref().is_none_or(|value| safe_text(value))
}

fn safe_key(value: &str) -> bool {
    safe_text(value) && !value.contains(['\\', '/']) && value != "." && value != ".."
}

fn msi_guid(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 38
        && b[0] == b'{'
        && b[37] == b'}'
        && b[1..37].iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

fn safe_package_identity(value: &str) -> bool {
    if !safe_key(value)
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return false;
    }
    let parts: Vec<_> = value.split('_').collect();
    // Name_version_architecture_resourceId_publisherId (resourceId peut être vide).
    parts.len() == 5 && [0, 1, 2, 4].iter().all(|&index| !parts[index].is_empty())
}

fn adapt(source: InventorySource, observation: AppObservation) -> Option<InventoryApp> {
    let (identity, display_name, publisher, version, size) = match (source, observation) {
        (
            InventorySource::UninstallRegistry(scope, view),
            AppObservation::Registry {
                subkey,
                windows_installer,
                display_name,
                publisher,
                version,
                estimated_kib,
            },
        ) if safe_key(&subkey) => {
            let identity = if windows_installer && msi_guid(&subkey) {
                AppIdentity::Msi(scope, subkey.to_ascii_lowercase())
            } else {
                // Sans preuve MSI, une clé de deux vues différentes ne suffit
                // pas; ne pas fusionner à partir du nom commercial.
                AppIdentity::Registry(scope, view, subkey.to_ascii_lowercase())
            };
            let size = estimated_kib
                .filter(|value| *value != 0)
                .map(|value| AppSize::EstimatedBytes(u64::from(value) * 1024))
                .unwrap_or(AppSize::Unknown);
            (identity, display_name, publisher, version, size)
        }
        (
            InventorySource::PackagesCurrentUser,
            AppObservation::Package {
                full_name,
                display_name,
                publisher,
                version,
            },
        ) if safe_package_identity(&full_name) => (
            AppIdentity::PackageCurrentUser(full_name.to_ascii_lowercase()),
            display_name,
            publisher,
            version,
            AppSize::Unknown,
        ),
        _ => return None,
    };
    if !safe_text(&display_name) || !optional_text(&publisher) || !optional_text(&version) {
        return None;
    }
    Some(InventoryApp {
        identity,
        display_name,
        publisher,
        version,
        size,
        sources: BTreeSet::from([source]),
        observation_count: 1,
        conflicting_metadata: false,
    })
}

pub fn normalize_inventory(
    batches: Vec<SourceBatch>,
) -> Result<ApplicationInventory, InventoryError> {
    let mut sources = BTreeMap::from(SOURCES.map(|source| (source, SourceStatus::NotRequested)));
    let mut explicit = BTreeSet::new();
    let mut apps = BTreeMap::<AppIdentity, InventoryApp>::new();
    let mut rejected_observations = 0;
    let mut grouped_duplicates = 0;
    let mut observed = 0usize;

    for batch in batches {
        if !explicit.insert(batch.source) {
            return Err(InventoryError::DuplicateSource);
        }
        observed = observed
            .checked_add(batch.observations.len())
            .filter(|&count| count <= MAX_OBSERVATIONS)
            .ok_or(InventoryError::ObservationLimit)?;
        if !matches!(batch.status, SourceStatus::Observed | SourceStatus::Partial)
            && !batch.observations.is_empty()
        {
            return Err(InventoryError::UnexpectedRecords);
        }
        if batch.status == SourceStatus::SharedWithNative
            && batch.source
                != InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::X86)
        {
            return Err(InventoryError::UnexpectedRecords);
        }
        sources.insert(batch.source, batch.status);
        for observation in batch.observations {
            let Some(app) = adapt(batch.source, observation) else {
                rejected_observations += 1;
                continue;
            };
            if let Some(first) = apps.get_mut(&app.identity) {
                grouped_duplicates += 1;
                first.observation_count += 1;
                first.sources.extend(app.sources);
                if first.display_name != app.display_name
                    || first.publisher != app.publisher
                    || first.version != app.version
                    || first.size != app.size
                {
                    first.conflicting_metadata = true;
                    // Ne pas choisir arbitrairement une taille ni un nom
                    // présenté comme certain. Le conflit reste sticky.
                    first.display_name = "Métadonnées en conflit".into();
                    first.publisher = None;
                    first.version = None;
                    first.size = AppSize::Unknown;
                }
            } else {
                apps.insert(app.identity.clone(), app);
            }
        }
    }
    let apps: Vec<_> = apps.into_values().collect();
    let conflicting_identities = apps.iter().filter(|app| app.conflicting_metadata).count();
    Ok(ApplicationInventory {
        apps,
        sources,
        rejected_observations,
        grouped_duplicates,
        conflicting_identities,
    })
}
