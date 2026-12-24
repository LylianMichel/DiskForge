//! Préparation S22 : normalisation pure des compteurs de fiabilité Windows.
//! Pas de requête système, de persistance, d'IPC ni de commande de maintenance.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthState {
    ReportedHealthy,
    Warning,
    Unhealthy,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownReason {
    Unsupported,
    AccessDenied,
    DeviceAbsent,
    ProviderFailure,
    AssociationUnverified,
    InvalidTimestamp,
    NoUsableCounter,
    UnknownHealthStatus,
}

/// La provenance d'une mesure n'est pas celle du scan de fichiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingSource {
    WindowsStorageProvider,
    WindowsStorageIoctl,
    Fixture,
}

/// Identifiant opaque d'une observation locale, jamais un numéro de série.
/// Un numéro de disque Windows seul ne suffit pas pour l'identité.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiskRef {
    pub session: u64,
    pub token: u64,
}

impl DiskRef {
    pub fn valid(self) -> bool {
        self.session != 0 && self.token != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReliabilityCounters {
    pub temperature_celsius: Option<u8>,
    pub max_operating_temperature_celsius: Option<u8>,
    /// Pourcentage d'usure consommée, pas de vie restante.
    pub wear_percent: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageRead {
    Counters {
        /// Preuve établie par le futur adaptateur local : objet MSFT_Disk
        /// physique et association fiable au compteur dans la même lecture.
        association_verified: bool,
        health_status: Option<u16>,
        counters: ReliabilityCounters,
    },
    Unavailable(UnknownReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthReading {
    pub disk: DiskRef,
    pub source: ReadingSource,
    pub observed_at: Option<i64>,
    pub state: HealthState,
    pub unknown_reason: Option<UnknownReason>,
    pub counters: ReliabilityCounters,
}

impl HealthReading {
    fn unknown(
        disk: DiskRef,
        source: ReadingSource,
        observed_at: Option<i64>,
        reason: UnknownReason,
    ) -> Self {
        Self {
            disk,
            source,
            observed_at,
            state: HealthState::Unknown,
            unknown_reason: Some(reason),
            counters: ReliabilityCounters::default(),
        }
    }
}

/// Point d'entrée pur du futur adaptateur. Aucune valeur par défaut numérique.
/// Zéro température et valeurs extrêmes sont écartés prudemment comme ambigus.
/// 0 % d'usure est valide mais insuffisant seul pour conclure « sain ».
pub fn normalize_read(
    disk: DiskRef,
    source: ReadingSource,
    observed_at: Option<i64>,
    read: StorageRead,
) -> HealthReading {
    // IOCTL evidence is a different contract and must use normalize_driver_read.
    if source == ReadingSource::WindowsStorageIoctl {
        return HealthReading::unknown(disk, source, None, UnknownReason::UnknownHealthStatus);
    }
    if !disk.valid() {
        return HealthReading::unknown(disk, source, None, UnknownReason::AssociationUnverified);
    }
    let Some(timestamp) = observed_at.filter(|at| *at > 0) else {
        return HealthReading::unknown(disk, source, None, UnknownReason::InvalidTimestamp);
    };
    let (health_status, raw) = match read {
        StorageRead::Unavailable(reason) => {
            return HealthReading::unknown(disk, source, Some(timestamp), reason)
        }
        StorageRead::Counters {
            association_verified: false,
            ..
        } => {
            return HealthReading::unknown(
                disk,
                source,
                Some(timestamp),
                UnknownReason::AssociationUnverified,
            )
        }
        StorageRead::Counters {
            health_status,
            counters,
            ..
        } => (health_status, counters),
    };

    let plausible_temperature = |v: u8| (1..=125).contains(&v);
    let counters = ReliabilityCounters {
        temperature_celsius: raw
            .temperature_celsius
            .filter(|v| plausible_temperature(*v)),
        max_operating_temperature_celsius: raw
            .max_operating_temperature_celsius
            .filter(|v| plausible_temperature(*v)),
        wear_percent: raw.wear_percent.filter(|v| *v <= 100),
    };
    // Éviter un faux état sain lorsque le pilote fournit uniquement des zéros.
    let usable = counters.temperature_celsius.is_some()
        || counters.wear_percent.is_some_and(|wear| wear > 0);
    if !usable {
        return HealthReading::unknown(
            disk,
            source,
            Some(timestamp),
            UnknownReason::NoUsableCounter,
        );
    }

    let (state, unknown_reason) = match health_status {
        Some(0) => (HealthState::ReportedHealthy, None),
        Some(1) => (HealthState::Warning, None),
        Some(2) => (HealthState::Unhealthy, None),
        _ => (
            HealthState::Unknown,
            Some(UnknownReason::UnknownHealthStatus),
        ),
    };
    HealthReading {
        disk,
        source,
        observed_at: Some(timestamp),
        state,
        unknown_reason,
        counters,
    }
}

/// Driver evidence is NOT the CIM HealthStatus contract. A successful zero
/// prediction says only “no predicted fault now”, never a health certificate.
/// Cumulative state remains unknown without positive prediction evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverEvidence {
    pub failure_prediction: Result<bool, UnknownReason>,
    pub temperature: Result<ReliabilityCounters, UnknownReason>,
}

/// Intended for an explicitly authorized, revalidated physical-device handle.
/// The association proof is mandatory and must be independent of these counters.
pub fn normalize_driver_read(
    disk: DiskRef,
    association_verified: bool,
    observed_at: Option<i64>,
    evidence: DriverEvidence,
) -> HealthReading {
    let source = ReadingSource::WindowsStorageIoctl;
    if !disk.valid() || !association_verified {
        return HealthReading::unknown(disk, source, None, UnknownReason::AssociationUnverified);
    }
    let Some(timestamp) = observed_at.filter(|at| *at > 0) else {
        return HealthReading::unknown(disk, source, None, UnknownReason::InvalidTimestamp);
    };
    // Permission loss or disappearance invalidates the association and every
    // counter from this attempt; never preserve an earlier reading as current.
    for reason in [
        evidence.failure_prediction.err(),
        evidence.temperature.err(),
    ]
    .into_iter()
    .flatten()
    {
        if matches!(
            reason,
            UnknownReason::AccessDenied | UnknownReason::DeviceAbsent
        ) {
            return HealthReading::unknown(disk, source, Some(timestamp), reason);
        }
    }
    let plausible = |v: u8| (1..=125).contains(&v);
    let counters = evidence
        .temperature
        .map_or(ReliabilityCounters::default(), |raw| {
            let current = raw.temperature_celsius.filter(|v| plausible(*v));
            ReliabilityCounters {
                temperature_celsius: current,
                max_operating_temperature_celsius: current.and(
                    raw.max_operating_temperature_celsius
                        .filter(|v| plausible(*v)),
                ),
                // These IOCTLs do not supply a portable wear counter.
                wear_percent: None,
            }
        });
    let (state, reason) = match evidence.failure_prediction {
        Ok(true) => (HealthState::Warning, None),
        // A temperature alone is descriptive, not a global health assertion.
        Ok(false) => (
            HealthState::Unknown,
            Some(UnknownReason::UnknownHealthStatus),
        ),
        Err(reason) => (HealthState::Unknown, Some(reason)),
    };
    HealthReading {
        disk,
        source,
        observed_at: Some(timestamp),
        state,
        unknown_reason: reason,
        counters,
    }
}
