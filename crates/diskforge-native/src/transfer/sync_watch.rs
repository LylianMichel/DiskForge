//! P14-012: bounded, explicit local reconciliation session.
//! OS notifications are dirty hints only, never paths or authorization.
use super::sync_versions::VersionSummary;
use diskforge_scanner::CancellationToken;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    DurationLimit,
    ObservationLimit,
    Cancelled,
    Unavailable,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WatchReport {
    pub status: WatchStatus,
    pub observations: u32,
    pub notifications: u32,
    pub last_version: Option<VersionSummary>,
}
#[derive(Clone, Copy)]
pub(super) struct WatchLimits {
    pub duration: Duration,
    pub periodic: Duration,
    pub debounce: Duration,
    pub max_observations: u32,
}
impl Default for WatchLimits {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(180),
            periodic: Duration::from_secs(30),
            debounce: Duration::from_secs(3),
            max_observations: 4,
        }
    }
}

/// Start with an exhaustive observation, then reconcile on a dirty hint or a
/// periodic deadline. Even a missed/overflowed notification cannot authorize a
/// delta. Each failed capture stops without replacing the last valid history.
pub(super) fn reconcile(
    limits: WatchLimits,
    cancel: &CancellationToken,
    mut wait: impl FnMut(Duration) -> Result<bool, String>,
    mut capture: impl FnMut() -> Result<VersionSummary, String>,
) -> WatchReport {
    let started = Instant::now();
    let mut report = WatchReport {
        status: WatchStatus::DurationLimit,
        observations: 0,
        notifications: 0,
        last_version: None,
    };
    let mut dirty = true;
    let mut last = started;
    loop {
        if cancel.is_cancelled() {
            report.status = WatchStatus::Cancelled;
            break;
        }
        if started.elapsed() >= limits.duration {
            break;
        }
        if report.observations >= limits.max_observations {
            report.status = WatchStatus::ObservationLimit;
            break;
        }
        if report.observations == 0
            || last.elapsed() >= limits.periodic
            || (dirty && last.elapsed() >= limits.debounce)
        {
            match capture() {
                Ok(version) => {
                    report.observations += 1;
                    report.last_version = Some(version);
                    last = Instant::now();
                    dirty = false;
                }
                Err(_) => {
                    report.status = if cancel.is_cancelled() {
                        WatchStatus::Cancelled
                    } else {
                        WatchStatus::Unavailable
                    };
                    break;
                }
            }
            continue;
        }
        let remaining = limits.duration.saturating_sub(started.elapsed());
        // Short waits permit cooperative cancellation even without events.
        let periodic_due = limits.periodic.saturating_sub(last.elapsed());
        let next_due = if dirty {
            periodic_due.min(limits.debounce.saturating_sub(last.elapsed()))
        } else {
            periodic_due
        };
        let timeout = remaining.min(next_due).min(Duration::from_millis(250));
        match wait(timeout) {
            Ok(true) => {
                report.notifications = report.notifications.saturating_add(1);
                dirty = true;
                // Coalesce a busy directory rather than spin or hash per event.
                std::thread::sleep(timeout);
            }
            Ok(false) => (),
            Err(_) => {
                report.status = WatchStatus::Unavailable;
                break;
            }
        }
    }
    report
}

#[cfg(windows)]
pub(super) mod windows {
    use std::{os::windows::ffi::OsStrExt, path::Path, time::Duration};
    use windows_sys::Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::{
            FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
            FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
            FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
        },
        System::Threading::WaitForMultipleObjects,
    };
    struct Signal(HANDLE);
    impl Signal {
        fn open(path: &Path) -> Result<Self, String> {
            let path: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // The caller already obtained native confirmation and verifies the
            // selected handles both before and after registering. This API
            // reports only a boolean dirty hint; no file name is read.
            let handle = unsafe {
                FindFirstChangeNotificationW(
                    path.as_ptr(),
                    1,
                    FILE_NOTIFY_CHANGE_FILE_NAME
                        | FILE_NOTIFY_CHANGE_DIR_NAME
                        | FILE_NOTIFY_CHANGE_SIZE
                        | FILE_NOTIFY_CHANGE_LAST_WRITE
                        | FILE_NOTIFY_CHANGE_ATTRIBUTES,
                )
            };
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                Err("Notifications du dossier indisponibles.".into())
            } else {
                Ok(Self(handle))
            }
        }
    }
    impl Drop for Signal {
        fn drop(&mut self) {
            unsafe {
                FindCloseChangeNotification(self.0);
            }
        }
    }
    pub(crate) struct PairSignals(Signal, Signal);
    impl PairSignals {
        pub(crate) fn open(a: &Path, b: &Path) -> Result<Self, String> {
            Ok(Self(Signal::open(a)?, Signal::open(b)?))
        }
        pub(crate) fn wait(&mut self, timeout: Duration) -> Result<bool, String> {
            let handles = [self.0 .0, self.1 .0];
            // Handles owned for the duration; reset only the signaled handle.
            let status = unsafe {
                WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout.as_millis().min(250) as u32)
            };
            if status == WAIT_TIMEOUT {
                return Ok(false);
            }
            let index = status
                .checked_sub(WAIT_OBJECT_0)
                .filter(|i| *i < 2)
                .ok_or("Notification indisponible.")? as usize;
            if unsafe { FindNextChangeNotification(handles[index]) } == 0 {
                return Err("Réarmement du watcher refusé.".into());
            }
            Ok(true)
        }
    }
}
