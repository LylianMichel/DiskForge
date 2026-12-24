use diskforge_domain::storage_health::*;

const WHEN: i64 = 1_700_000_000;
const DISK: DiskRef = DiskRef {
    session: 9,
    token: 1,
};

fn counters(
    health_status: Option<u16>,
    temperature_celsius: Option<u8>,
    wear_percent: Option<u8>,
) -> StorageRead {
    StorageRead::Counters {
        association_verified: true,
        health_status,
        counters: ReliabilityCounters {
            temperature_celsius,
            max_operating_temperature_celsius: Some(65),
            wear_percent,
        },
    }
}

fn read(value: StorageRead) -> HealthReading {
    normalize_read(DISK, ReadingSource::Fixture, Some(WHEN), value)
}

#[test]
fn explicit_provider_state_requires_counter() {
    for (status, expected) in [
        (0, HealthState::ReportedHealthy),
        (1, HealthState::Warning),
        (2, HealthState::Unhealthy),
    ] {
        let r = read(counters(Some(status), Some(42), Some(0)));
        assert_eq!(r.state, expected);
        assert_eq!(r.observed_at, Some(WHEN));
        assert_eq!(r.counters.temperature_celsius, Some(42));
        assert_eq!(r.counters.wear_percent, Some(0));
        assert_eq!(r.source, ReadingSource::Fixture);
        assert_eq!(r.unknown_reason, None);
    }
}

#[test]
fn missing_or_future_health_status_not_healthy() {
    for status in [None, Some(5), Some(255), Some(u16::MAX)] {
        let r = read(counters(status, Some(42), None));
        assert_eq!(r.state, HealthState::Unknown);
        assert_eq!(r.counters.temperature_celsius, Some(42));
        assert_eq!(r.unknown_reason, Some(UnknownReason::UnknownHealthStatus));
    }
}

#[test]
fn unsupported_denied_absence_failure_all_unknown() {
    for reason in [
        UnknownReason::Unsupported,
        UnknownReason::AccessDenied,
        UnknownReason::DeviceAbsent,
        UnknownReason::ProviderFailure,
    ] {
        let r = read(StorageRead::Unavailable(reason));
        assert_eq!(r.state, HealthState::Unknown);
        assert_eq!(r.unknown_reason, Some(reason));
        assert_eq!(r.counters, ReliabilityCounters::default());
    }
}

#[test]
fn healthy_provider_with_missing_or_ambiguous_values_is_unknown() {
    for (temperature, wear) in [
        (None, None),
        (Some(0), Some(0)),
        (Some(126), Some(101)),
        (Some(255), Some(255)),
    ] {
        let r = read(counters(Some(0), temperature, wear));
        assert_eq!(r.state, HealthState::Unknown);
        assert_eq!(r.unknown_reason, Some(UnknownReason::NoUsableCounter));
        assert_eq!(r.counters, ReliabilityCounters::default());
    }
}

#[test]
fn valid_wear_without_temperature_is_preserved_in_correct_units() {
    let r = read(counters(Some(1), None, Some(100)));
    assert_eq!(r.state, HealthState::Warning);
    assert_eq!(r.counters.wear_percent, Some(100));
    assert_eq!(r.counters.temperature_celsius, None);
}

#[test]
fn invalid_optional_counter_not_represented_as_zero() {
    let r = read(counters(Some(0), Some(35), Some(255)));
    assert_eq!(r.counters.wear_percent, None);
    assert_eq!(r.counters.temperature_celsius, Some(35));
}

#[test]
fn unverified_association_discards_all_provider_values() {
    let r = read(StorageRead::Counters {
        association_verified: false,
        health_status: Some(0),
        counters: ReliabilityCounters {
            temperature_celsius: Some(41),
            ..Default::default()
        },
    });
    assert_eq!(r.state, HealthState::Unknown);
    assert_eq!(r.unknown_reason, Some(UnknownReason::AssociationUnverified));
    assert_eq!(r.counters, ReliabilityCounters::default());
}

#[test]
fn absent_identity_or_timestamp_never_accepted() {
    for disk in [
        DiskRef {
            session: 0,
            token: 1,
        },
        DiskRef {
            session: 1,
            token: 0,
        },
    ] {
        let r = normalize_read(
            disk,
            ReadingSource::Fixture,
            Some(WHEN),
            counters(Some(0), Some(34), Some(1)),
        );
        assert_eq!(r.state, HealthState::Unknown);
        assert_eq!(r.observed_at, None);
    }
    for timestamp in [None, Some(0), Some(-1)] {
        let r = normalize_read(
            DISK,
            ReadingSource::Fixture,
            timestamp,
            counters(Some(0), Some(34), Some(1)),
        );
        assert_eq!(r.unknown_reason, Some(UnknownReason::InvalidTimestamp));
        assert_eq!(r.counters, ReliabilityCounters::default());
    }
}
