use diskforge_domain::storage_health::*;

const VOL: VolumeRef = VolumeRef {
    session: 9,
    token: 7,
};
const DISK: DiskRef = DiskRef {
    session: 9,
    token: 1,
};
const WHEN: i64 = 1_700_000_000;
const LINK: VolumeAssociation = VolumeAssociation {
    volume: VOL,
    disk: DISK,
};

fn reading(at: i64, status: u16) -> HealthReading {
    normalize_read(
        DISK,
        ReadingSource::Fixture,
        Some(at),
        StorageRead::Counters {
            association_verified: true,
            health_status: Some(status),
            counters: ReliabilityCounters {
                temperature_celsius: Some(43),
                max_operating_temperature_celsius: Some(65),
                wear_percent: Some(10),
            },
        },
    )
}

#[test]
fn association_only_with_one_current_session_disk() {
    let observed = reading(WHEN, 0);
    assert_eq!(link_volume(VOL, &[LINK], &[observed]), Ok(observed));
    assert_eq!(
        link_volume(VOL, &[], &[observed]),
        Err(VolumeHealthError::MissingOrAmbiguousAssociation)
    );
    assert_eq!(
        link_volume(VOL, &[LINK, LINK], &[observed]),
        Err(VolumeHealthError::MissingOrAmbiguousAssociation)
    );
    let wrong = VolumeAssociation {
        disk: DiskRef {
            session: 10,
            token: 1,
        },
        ..LINK
    };
    assert_eq!(
        link_volume(VOL, &[wrong], &[observed]),
        Err(VolumeHealthError::MissingOrAmbiguousAssociation)
    );
    assert_eq!(
        link_volume(VOL, &[LINK], &[observed, observed]),
        Err(VolumeHealthError::MissingOrAmbiguousReading)
    );
}

#[test]
fn multiple_distinct_volumes_of_one_disk_are_linked_without_double_count_assumption() {
    let other = VolumeRef { token: 8, ..VOL };
    let other_link = VolumeAssociation {
        volume: other,
        ..LINK
    };
    let observed = reading(WHEN, 1);
    assert_eq!(
        link_volume(VOL, &[LINK, other_link], &[observed]),
        Ok(observed)
    );
    assert_eq!(
        link_volume(other, &[LINK, other_link], &[observed]),
        Ok(observed)
    );
}

#[test]
fn stale_and_future_are_not_current() {
    let sample = reading(WHEN, 0);
    assert!(reading_is_current(&sample, WHEN + MAX_READING_AGE));
    assert!(!reading_is_current(&sample, WHEN + MAX_READING_AGE + 1));
    assert!(!reading_is_current(&sample, WHEN - 1));
    assert!(!reading_is_current(&sample, i64::MIN));
}

#[test]
fn alerts_are_explicit_bounded_and_only_for_fresh_measurement() {
    let sample = normalize_read(
        DISK,
        ReadingSource::Fixture,
        Some(WHEN),
        StorageRead::Counters {
            association_verified: true,
            health_status: Some(2),
            counters: ReliabilityCounters {
                temperature_celsius: Some(67),
                max_operating_temperature_celsius: Some(65),
                wear_percent: Some(100),
            },
        },
    );
    assert_eq!(
        informational_alerts(&sample, WHEN),
        vec![
            InformationalAlert::UnhealthyReported,
            InformationalAlert::MaxOperatingTemperatureReached,
            InformationalAlert::EstimatedWearLimitReached
        ]
    );
    assert!(informational_alerts(&sample, WHEN + MAX_READING_AGE + 1).is_empty());
    assert!(informational_alerts(&sample, WHEN - 1).is_empty());
}

#[test]
fn bounded_history_monotonic_and_stale_display_off() {
    let mut history =
        VolumeHistory::from_observation(VOL, &[LINK], &[reading(WHEN, 0)], WHEN).unwrap();
    for offset in 1..=30 {
        history
            .observe(VOL, &[LINK], &[reading(WHEN + offset, 0)], WHEN + offset)
            .unwrap();
    }
    assert_eq!(history.samples().count(), MAX_HISTORY);
    assert_eq!(
        history.samples().next().unwrap().observed_at,
        Some(WHEN + 15)
    );
    assert_eq!(
        history.observe(VOL, &[LINK], &[reading(WHEN + 29, 1)], WHEN + 30),
        Err(VolumeHealthError::OutOfOrder)
    );
    assert_eq!(
        history.current(WHEN + 30).unwrap().state,
        HealthState::ReportedHealthy
    );
    assert!(history.current(WHEN + 30 + MAX_READING_AGE + 1).is_none());
}

#[test]
fn vanished_device_clears_old_report() {
    let mut history =
        VolumeHistory::from_observation(VOL, &[LINK], &[reading(WHEN, 0)], WHEN).unwrap();
    assert_eq!(
        history.observe(VOL, &[], &[], WHEN + 1),
        Err(VolumeHealthError::MissingOrAmbiguousAssociation)
    );
    assert_eq!(history.samples().count(), 0);
    assert!(history.current(WHEN + 1).is_none());
    assert_eq!(
        history.observe(VOL, &[LINK], &[reading(WHEN + 2, 0)], WHEN + 2),
        Err(VolumeHealthError::ChangedIdentity)
    );
    assert!(history.current(WHEN + 2).is_none());
}

#[test]
fn changed_source_or_disk_identity_clears_previous_samples() {
    for changed in [
        HealthReading {
            source: ReadingSource::WindowsStorageProvider,
            ..reading(WHEN + 1, 0)
        },
        HealthReading {
            disk: DiskRef { token: 2, ..DISK },
            ..reading(WHEN + 1, 0)
        },
    ] {
        let mut history =
            VolumeHistory::from_observation(VOL, &[LINK], &[reading(WHEN, 0)], WHEN).unwrap();
        let link = VolumeAssociation {
            disk: changed.disk,
            ..LINK
        };
        assert_eq!(
            history.observe(VOL, &[link], &[changed], WHEN + 1),
            Err(VolumeHealthError::ChangedIdentity)
        );
        assert_eq!(history.samples().count(), 0);
    }
}

#[test]
fn unknown_new_observation_replaces_healthy_instead_of_falling_back() {
    let mut history =
        VolumeHistory::from_observation(VOL, &[LINK], &[reading(WHEN, 0)], WHEN).unwrap();
    let failure = normalize_read(
        DISK,
        ReadingSource::Fixture,
        Some(WHEN + 1),
        StorageRead::Unavailable(UnknownReason::AccessDenied),
    );
    history.observe(VOL, &[LINK], &[failure], WHEN + 1).unwrap();
    assert_eq!(
        history.current(WHEN + 1).unwrap().state,
        HealthState::Unknown
    );
    assert_eq!(
        history.current(WHEN + 1).unwrap().unknown_reason,
        Some(UnknownReason::AccessDenied)
    );
}

#[test]
fn driver_projection_warning_without_temperature_bounded_and_never_healthy() {
    let driver_warning = normalize_driver_read(
        DISK,
        true,
        Some(WHEN),
        DriverEvidence {
            failure_prediction: Ok(true),
            temperature: Err(UnknownReason::Unsupported),
        },
    );
    let mut history =
        VolumeHistory::from_observation(VOL, &[LINK], &[driver_warning], WHEN).unwrap();
    let shown = history.card_snapshot(WHEN);
    assert_eq!(
        shown.current.unwrap().source,
        ReadingSource::WindowsStorageIoctl
    );
    assert_eq!(shown.current.unwrap().state, HealthState::Warning);
    assert_eq!(shown.alerts, vec![InformationalAlert::WarningReported]);
    let stale = history.card_snapshot(WHEN + MAX_READING_AGE + 1);
    assert_eq!(stale.current, None);
    assert!(stale.alerts.is_empty());
    assert_eq!(stale.history.len(), 1);
    let mut contradicted = driver_warning;
    contradicted.observed_at = Some(WHEN + 1);
    contradicted.state = HealthState::ReportedHealthy;
    contradicted.counters.wear_percent = Some(100);
    history
        .observe(VOL, &[LINK], &[contradicted], WHEN + 1)
        .unwrap();
    let checked = history.card_snapshot(WHEN + 1);
    assert_eq!(checked.current.unwrap().state, HealthState::Unknown);
    assert_eq!(checked.current.unwrap().counters.wear_percent, None);
    assert!(checked.alerts.is_empty());
    // A CIM/fixture sample cannot continue the driver's identity history.
    assert_eq!(
        history.observe(VOL, &[LINK], &[reading(WHEN + 2, 0)], WHEN + 2),
        Err(VolumeHealthError::ChangedIdentity)
    );
    let invalid = history.card_snapshot(WHEN + 2);
    assert!(invalid.current.is_none() && invalid.history.is_empty() && invalid.alerts.is_empty());
}
