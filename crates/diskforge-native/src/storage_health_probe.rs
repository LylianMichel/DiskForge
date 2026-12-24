//! DFU-024 test-only adapter for documented Windows storage queries.
//! NO constructor for an authorized device yet, no runtime mount/open/IPC.
//! The gate requires reliable physical identity/association and bounded I/O.
use diskforge_domain::storage_health::{
    normalize_driver_read, DiskRef, DriverEvidence, HealthReading, ReliabilityCounters,
    UnknownReason,
};

// Current Windows SDK descriptor ABI, verified by the Windows-only test below.
const TEMPERATURE_HEADER: usize = 24;
const TEMPERATURE_INFO: usize = 16;
const TEMPERATURE_VERSION: usize = TEMPERATURE_HEADER + TEMPERATURE_INFO;
const MAX_SENSORS: usize = 16;
const TEMPERATURE_CAP: usize = TEMPERATURE_HEADER + MAX_SENSORS * TEMPERATURE_INFO;
const PREDICTION_BYTES: usize = 516;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn celsius(b: &[u8], at: usize) -> Option<u8> {
    let value = i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?);
    // Same conservative plausibility policy as the existing CIM contract.
    (1..=125).contains(&value).then(|| value as u8)
}

fn parse_temperature(b: &[u8]) -> Result<ReliabilityCounters, UnknownReason> {
    let version = u32_at(b, 0).ok_or(UnknownReason::ProviderFailure)? as usize;
    let size = u32_at(b, 4).ok_or(UnknownReason::ProviderFailure)? as usize;
    let count = u16_at(b, 12).ok_or(UnknownReason::ProviderFailure)? as usize;
    if version != TEMPERATURE_VERSION
        || size != b.len()
        || size > TEMPERATURE_CAP
        || count == 0
        || count > MAX_SENSORS
        || size != TEMPERATURE_HEADER + count * TEMPERATURE_INFO
    {
        return Err(UnknownReason::ProviderFailure);
    }
    // Only the uniquely reported index-0 sensor is used. It may be a
    // composite; no averaging or substitute sensor is inferred.
    let mut matching = (0..count)
        .map(|i| TEMPERATURE_HEADER + i * TEMPERATURE_INFO)
        .filter(|&at| u16_at(b, at) == Some(0));
    let at = matching.next().ok_or(UnknownReason::NoUsableCounter)?;
    if matching.next().is_some() {
        return Err(UnknownReason::ProviderFailure);
    }
    let temperature = celsius(b, at + 2).ok_or(UnknownReason::NoUsableCounter)?;
    Ok(ReliabilityCounters {
        temperature_celsius: Some(temperature),
        // WarningTemperature describes the nominal continuous-operation maximum.
        max_operating_temperature_celsius: celsius(b, 10),
        wear_percent: None,
    })
}

fn parse_prediction(b: &[u8]) -> Result<bool, UnknownReason> {
    if b.len() != PREDICTION_BYTES {
        return Err(UnknownReason::ProviderFailure);
    }
    // Ignore 512 vendor-specific bytes entirely, never parse/persist/export.
    Ok(u32_at(b, 0).ok_or(UnknownReason::ProviderFailure)? != 0)
}

fn normalize(
    disk: DiskRef,
    verified: bool,
    at: Option<i64>,
    prediction: Result<&[u8], UnknownReason>,
    temperature: Result<&[u8], UnknownReason>,
) -> HealthReading {
    normalize_driver_read(
        disk,
        verified,
        at,
        DriverEvidence {
            failure_prediction: prediction.and_then(parse_prediction),
            temperature: temperature.and_then(parse_temperature),
        },
    )
}

#[cfg(windows)]
#[allow(dead_code)] // compiled against the actual Windows ABI; gate deliberately sealed
mod win {
    use super::*;
    use std::{
        os::windows::io::{AsRawHandle, BorrowedHandle},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::{
            GetLastError, ERROR_ACCESS_DENIED, ERROR_DEVICE_NOT_CONNECTED, ERROR_FILE_NOT_FOUND,
            ERROR_INVALID_FUNCTION, ERROR_NOT_READY, ERROR_NOT_SUPPORTED, HANDLE,
        },
        System::{
            Ioctl::{
                PropertyStandardQuery, StorageDeviceTemperatureProperty,
                IOCTL_STORAGE_PREDICT_FAILURE, IOCTL_STORAGE_QUERY_PROPERTY,
                STORAGE_PROPERTY_QUERY,
            },
            IO::DeviceIoControl,
        },
    };

    /// Sealed capability — no constructor in this tranche. A future backend
    /// must establish read-only access and same physical identity before/after
    /// a bounded query. An arbitrary handle, drive letter, volume or number is
    /// not sufficient. There is deliberately no filesystem/device open here.
    struct AttestedDevice<'a> {
        handle: BorrowedHandle<'a>,
        disk: DiskRef,
    }

    fn classify(code: u32) -> UnknownReason {
        match code {
            ERROR_ACCESS_DENIED => UnknownReason::AccessDenied,
            ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED => UnknownReason::Unsupported,
            ERROR_DEVICE_NOT_CONNECTED | ERROR_NOT_READY | ERROR_FILE_NOT_FOUND => {
                UnknownReason::DeviceAbsent
            }
            _ => UnknownReason::ProviderFailure,
        }
    }

    /// Test-only wiring. No call site, no active feature, no physical query in
    /// CI. Synchronous kernel I/O has no proven deadline here: do not expose
    /// this function until bounded/cancellable I/O and identity are verified.
    fn read_test_only(device: AttestedDevice<'_>, at: Option<i64>) -> HealthReading {
        let mut temp = [0u8; TEMPERATURE_CAP];
        let mut pred = [0u8; PREDICTION_BYTES];
        let mut temp_len = 0u32;
        let mut pred_len = 0u32;
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceTemperatureProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let handle = device.handle.as_raw_handle() as HANDLE;
        // SAFETY: borrowed live device handle, documented GET query only;
        // initialized in/out buffers, bounds and returned lengths checked;
        // no reinterpretation of untrusted booleans or vendor bytes.
        let temp_ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                (&query as *const STORAGE_PROPERTY_QUERY).cast(),
                std::mem::size_of_val(&query) as u32,
                temp.as_mut_ptr().cast(),
                temp.len() as u32,
                &mut temp_len,
                null_mut(),
            )
        } != 0;
        let temperature = if temp_ok {
            temp.get(..temp_len as usize)
                .ok_or(UnknownReason::ProviderFailure)
        } else {
            Err(classify(unsafe { GetLastError() }))
        };
        if let Err(reason @ (UnknownReason::AccessDenied | UnknownReason::DeviceAbsent)) =
            temperature
        {
            // Refusal or disconnect is terminal for this attempt; no second query.
            return normalize(device.disk, true, at, Err(reason), Err(reason));
        }
        // SAFETY: same handle, documented read-only prediction, no input;
        // vendor payload is never exposed. No pass-through or SET request.
        let pred_ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_PREDICT_FAILURE,
                null(),
                0,
                pred.as_mut_ptr().cast(),
                pred.len() as u32,
                &mut pred_len,
                null_mut(),
            )
        } != 0;
        let prediction = if pred_ok {
            pred.get(..pred_len as usize)
                .ok_or(UnknownReason::ProviderFailure)
        } else {
            Err(classify(unsafe { GetLastError() }))
        };
        normalize(device.disk, true, at, prediction, temperature)
    }

    #[test]
    fn documented_windows_sdk_layout_and_error_mapping() {
        use windows_sys::Win32::System::Ioctl::{
            STORAGE_PREDICT_FAILURE, STORAGE_TEMPERATURE_DATA_DESCRIPTOR, STORAGE_TEMPERATURE_INFO,
        };
        assert_eq!(
            std::mem::size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>(),
            TEMPERATURE_VERSION
        );
        assert_eq!(
            std::mem::offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, TemperatureInfo),
            TEMPERATURE_HEADER
        );
        assert_eq!(
            std::mem::size_of::<STORAGE_TEMPERATURE_INFO>(),
            TEMPERATURE_INFO
        );
        assert_eq!(
            std::mem::size_of::<STORAGE_PREDICT_FAILURE>(),
            PREDICTION_BYTES
        );
        assert_eq!(classify(ERROR_ACCESS_DENIED), UnknownReason::AccessDenied);
        assert_eq!(
            classify(ERROR_DEVICE_NOT_CONNECTED),
            UnknownReason::DeviceAbsent
        );
        assert_eq!(classify(ERROR_INVALID_FUNCTION), UnknownReason::Unsupported);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diskforge_domain::storage_health::{
        normalize_read, HealthState, ReadingSource, StorageRead,
    };
    fn temperature(count: usize, value: i16) -> Vec<u8> {
        let mut b = vec![0u8; TEMPERATURE_HEADER + count * TEMPERATURE_INFO];
        let size = b.len() as u32;
        b[0..4].copy_from_slice(&(TEMPERATURE_VERSION as u32).to_le_bytes());
        b[4..8].copy_from_slice(&size.to_le_bytes());
        b[10..12].copy_from_slice(&70i16.to_le_bytes());
        b[12..14].copy_from_slice(&(count as u16).to_le_bytes());
        for i in 0..count {
            let at = TEMPERATURE_HEADER + i * TEMPERATURE_INFO;
            b[at..at + 2].copy_from_slice(&(i as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        b
    }
    const DISK: DiskRef = DiskRef {
        session: 1,
        token: 2,
    };
    #[test]
    fn driver_provenance_prediction_never_invents_healthy() {
        let temp = temperature(2, 45);
        let mut pred = [0xA5; PREDICTION_BYTES];
        pred[..4].copy_from_slice(&0u32.to_le_bytes());
        let ok = normalize(DISK, true, Some(20), Ok(&pred), Ok(&temp));
        assert_eq!(ok.source, ReadingSource::WindowsStorageIoctl);
        assert_eq!(ok.state, HealthState::Unknown);
        assert_eq!(ok.counters.temperature_celsius, Some(45));
        assert_eq!(ok.counters.max_operating_temperature_celsius, Some(70));
        assert_eq!(ok.counters.wear_percent, None);
        let wrong_contract = normalize_read(
            DISK,
            ReadingSource::WindowsStorageIoctl,
            Some(20),
            StorageRead::Counters {
                association_verified: true,
                health_status: Some(0),
                counters: ok.counters,
            },
        );
        assert_eq!(wrong_contract.state, HealthState::Unknown);
        assert_eq!(wrong_contract.counters, ReliabilityCounters::default());
        pred[..4].copy_from_slice(&9u32.to_le_bytes());
        let warn = normalize(
            DISK,
            true,
            Some(21),
            Ok(&pred),
            Err(UnknownReason::Unsupported),
        );
        assert_eq!(warn.state, HealthState::Warning);
        assert_eq!(warn.counters, ReliabilityCounters::default());
    }
    #[test]
    fn identity_time_and_api_refusal_fail_closed() {
        let temp = temperature(1, 45);
        let pred = [0xFF; PREDICTION_BYTES];
        for (verified, disk, at) in [
            (false, DISK, Some(20)),
            (true, DISK, None),
            (
                true,
                DiskRef {
                    session: 0,
                    token: 2,
                },
                Some(20),
            ),
        ] {
            let reading = normalize(disk, verified, at, Ok(&pred), Ok(&temp));
            assert_eq!(reading.state, HealthState::Unknown);
            assert_eq!(reading.counters, ReliabilityCounters::default());
        }
        let denied = normalize(
            DISK,
            true,
            Some(20),
            Err(UnknownReason::AccessDenied),
            Err(UnknownReason::ProviderFailure),
        );
        assert_eq!(denied.unknown_reason, Some(UnknownReason::AccessDenied));
        assert_eq!(denied.counters, ReliabilityCounters::default());
        let vanished = normalize(
            DISK,
            true,
            Some(21),
            Err(UnknownReason::DeviceAbsent),
            Ok(&temp),
        );
        assert_eq!(vanished.state, HealthState::Unknown);
        assert_eq!(vanished.counters, ReliabilityCounters::default());
        let refused_temperature = normalize(
            DISK,
            true,
            Some(21),
            Ok(&pred),
            Err(UnknownReason::AccessDenied),
        );
        assert_eq!(refused_temperature.state, HealthState::Unknown);
        assert_eq!(refused_temperature.counters, ReliabilityCounters::default());
    }
    #[test]
    fn malformed_or_ambiguous_descriptor_and_prediction_rejected() {
        let mut t = temperature(2, 45);
        assert_eq!(
            parse_temperature(&t[..t.len() - 1]),
            Err(UnknownReason::ProviderFailure)
        );
        t[TEMPERATURE_HEADER + TEMPERATURE_INFO..TEMPERATURE_HEADER + TEMPERATURE_INFO + 2]
            .copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(parse_temperature(&t), Err(UnknownReason::ProviderFailure));
        for value in [i16::MIN, -1, 0, 126, i16::MAX] {
            assert_eq!(
                parse_temperature(&temperature(1, value)),
                Err(UnknownReason::NoUsableCounter)
            );
        }
        assert_eq!(
            parse_temperature(&temperature(MAX_SENSORS + 1, 45)),
            Err(UnknownReason::ProviderFailure)
        );
        assert_eq!(
            parse_prediction(&[0xFF; 4]),
            Err(UnknownReason::ProviderFailure)
        );
        assert_eq!(
            parse_prediction(&[0xFF; PREDICTION_BYTES + 1]),
            Err(UnknownReason::ProviderFailure)
        );
    }
}
