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

/// Seconde étape : liaison attestée au volume sur une seule session.
/// Le token ne contient pas la lettre du lecteur et n'autorise aucun accès.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeRef {
    pub session: u64,
    pub token: u64,
}

impl VolumeRef {
    fn valid(self) -> bool {
        self.session != 0 && self.token != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeAssociation {
    pub volume: VolumeRef,
    pub disk: DiskRef,
}

/// Durée maximale d'affichage d'une observation comme courante (secondes UTC).
pub const MAX_READING_AGE: i64 = 15 * 60;
pub const MAX_HISTORY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeHealthError {
    MissingOrAmbiguousAssociation,
    MissingOrAmbiguousReading,
    ChangedIdentity,
    InvalidTime,
    OutOfOrder,
}

/// Associe seulement sur une relation fournie par le futur adaptateur local.
/// Aucun rapprochement sur une lettre, une taille, un nom ou un numéro physique.
pub fn link_volume(
    volume: VolumeRef,
    associations: &[VolumeAssociation],
    readings: &[HealthReading],
) -> Result<HealthReading, VolumeHealthError> {
    let mut matches = associations.iter().filter(|link| link.volume == volume);
    let Some(link) = matches.next() else {
        return Err(VolumeHealthError::MissingOrAmbiguousAssociation);
    };
    if matches.next().is_some()
        || !volume.valid()
        || !link.disk.valid()
        || link.disk.session != volume.session
    {
        return Err(VolumeHealthError::MissingOrAmbiguousAssociation);
    }
    let mut matches = readings.iter().filter(|r| r.disk == link.disk);
    let Some(reading) = matches.next() else {
        return Err(VolumeHealthError::MissingOrAmbiguousReading);
    };
    if matches.next().is_some() {
        return Err(VolumeHealthError::MissingOrAmbiguousReading);
    }
    Ok(*reading)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InformationalAlert {
    WarningReported,
    UnhealthyReported,
    MaxOperatingTemperatureReached,
    EstimatedWearLimitReached,
}

pub fn reading_is_current(reading: &HealthReading, now: i64) -> bool {
    reading
        .observed_at
        .filter(|at| *at > 0)
        .and_then(|at| now.checked_sub(at))
        .is_some_and(|age| (0..=MAX_READING_AGE).contains(&age))
}

/// Information uniquement : aucune action, notification externe ou réparation.
pub fn informational_alerts(reading: &HealthReading, now: i64) -> Vec<InformationalAlert> {
    if !reading_is_current(reading, now) {
        return vec![];
    }
    let mut alerts = Vec::new();
    match reading.state {
        HealthState::Warning => alerts.push(InformationalAlert::WarningReported),
        HealthState::Unhealthy => alerts.push(InformationalAlert::UnhealthyReported),
        _ => {}
    }
    if reading
        .counters
        .temperature_celsius
        .zip(reading.counters.max_operating_temperature_celsius)
        .is_some_and(|(temp, max)| temp >= max)
    {
        alerts.push(InformationalAlert::MaxOperatingTemperatureReached);
    }
    if reading.counters.wear_percent == Some(100) {
        alerts.push(InformationalAlert::EstimatedWearLimitReached);
    }
    alerts
}

/// Historique borné en mémoire d'un seul volume et du disque associé.
/// Une disparition ou un changement d'identité impose l'abandon de l'historique.
#[derive(Debug)]
pub struct VolumeHistory {
    volume: VolumeRef,
    disk: DiskRef,
    source: ReadingSource,
    invalidated: bool,
    samples: std::collections::VecDeque<HealthReading>,
}

impl VolumeHistory {
    pub fn from_observation(
        volume: VolumeRef,
        associations: &[VolumeAssociation],
        readings: &[HealthReading],
        now: i64,
    ) -> Result<Self, VolumeHealthError> {
        let reading = link_volume(volume, associations, readings)?;
        if !reading_is_current(&reading, now) {
            return Err(VolumeHealthError::InvalidTime);
        }
        Ok(Self {
            volume,
            disk: reading.disk,
            source: reading.source,
            invalidated: false,
            samples: std::collections::VecDeque::from([reading]),
        })
    }

    /// En cas de perte d'association/identité, invalider aussi les anciennes
    /// observations ; ne jamais laisser une carte saine ancienne rester active.
    pub fn observe(
        &mut self,
        volume: VolumeRef,
        associations: &[VolumeAssociation],
        readings: &[HealthReading],
        now: i64,
    ) -> Result<(), VolumeHealthError> {
        if self.invalidated {
            return Err(VolumeHealthError::ChangedIdentity);
        }
        let result = link_volume(volume, associations, readings);
        let reading = match result {
            Ok(reading)
                if volume == self.volume
                    && reading.disk == self.disk
                    && reading.source == self.source =>
            {
                reading
            }
            Ok(_) => {
                self.samples.clear();
                self.invalidated = true;
                return Err(VolumeHealthError::ChangedIdentity);
            }
            Err(error) => {
                self.samples.clear();
                self.invalidated = true;
                return Err(error);
            }
        };
        if !reading_is_current(&reading, now) {
            self.samples.clear();
            self.invalidated = true;
            return Err(VolumeHealthError::InvalidTime);
        }
        if self
            .samples
            .back()
            .is_some_and(|previous| reading.observed_at <= previous.observed_at)
        {
            // Les retours tardifs ne peuvent pas rendre le dernier état plus ancien.
            return Err(VolumeHealthError::OutOfOrder);
        }
        if self.samples.len() == MAX_HISTORY {
            self.samples.pop_front();
        }
        self.samples.push_back(reading);
        Ok(())
    }

    pub fn samples(&self) -> impl Iterator<Item = &HealthReading> {
        self.samples.iter()
    }

    pub fn current(&self, now: i64) -> Option<&HealthReading> {
        self.samples
            .back()
            .filter(|reading| reading_is_current(reading, now))
    }
}
