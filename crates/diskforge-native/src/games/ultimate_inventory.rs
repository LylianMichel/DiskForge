//! Optional, read-only projection of P07 reports. Only the native selection
//! entry point may create a production snapshot. No new filesystem authority.
use super::{inspect_selected_library, GameClient, LibraryReport, MAX_GAMES};
use crate::js_number;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const MAX_LIBRARIES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeEvidence {
    ManifestDeclared(u64),
    Unknown,
}

/// "Observed" means a contained directory was observed at selection time,
/// not that the title is playable, complete, movable or DRM-free.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocationEvidence {
    ObservedDirectory { path: String },
    UnverifiedManifestPath { path: String },
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterStatus {
    ManifestReadOnly,
    Unsupported,
    Unrecognized,
}

pub fn adapter_status(client: GameClient) -> AdapterStatus {
    match client {
        GameClient::Steam | GameClient::EpicGames => AdapterStatus::ManifestReadOnly,
        GameClient::Unknown => AdapterStatus::Unrecognized,
        _ => AdapterStatus::Unsupported,
    }
}

/// The DTO is display-only, never an authorization. All fields are private
/// to this module and its child handoff code; do not deserialize native evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InventoryRow {
    id: String,
    title: String,
    client: GameClient,
    location: LocationEvidence,
    size: SizeEvidence,
}

impl InventoryRow {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn size(&self) -> SizeEvidence {
        self.size
    }

    pub fn location(&self) -> &LocationEvidence {
        &self.location
    }
}

/// Captures a fresh selection observation. Not cloned/deserialized or loaded
/// from the cache. Private provenance fields cannot be supplied via IPC.
#[derive(Debug)]
pub struct InventorySnapshot {
    client: GameClient,
    rows: Vec<InventoryRow>,
    complete: bool,
    observed_unix_seconds: u64,
    observed_at: Instant,
}

impl InventorySnapshot {
    pub fn rows(&self) -> &[InventoryRow] {
        &self.rows
    }

    pub fn complete(&self) -> bool {
        self.complete
    }

    pub fn observed_unix_seconds(&self) -> u64 {
        self.observed_unix_seconds
    }

    pub fn client(&self) -> GameClient {
        self.client
    }

    pub fn observation_age(&self) -> std::time::Duration {
        self.observed_at.elapsed()
    }
}

fn capture(client: GameClient, report: LibraryReport) -> Result<InventorySnapshot, String> {
    if adapter_status(client) != AdapterStatus::ManifestReadOnly || report.games.len() > MAX_GAMES {
        return Err("Inventaire non reconnu ou hors limites.".into());
    }
    let complete = report.complete && report.games.iter().all(|row| row.client == client);
    let rows = report
        .games
        .into_iter()
        .filter(|row| row.client == client)
        .map(|row| {
            let location = match row.installation_path {
                Some(path) if client == GameClient::Steam && row.installed => {
                    LocationEvidence::ObservedDirectory { path }
                }
                Some(path) => LocationEvidence::UnverifiedManifestPath { path },
                None => LocationEvidence::Unknown,
            };
            InventoryRow {
                id: row.id,
                title: row.title,
                client,
                location,
                size: row
                    .size_bytes
                    .and_then(js_number)
                    .map_or(SizeEvidence::Unknown, SizeEvidence::ManifestDeclared),
            }
        })
        .collect();
    let observed_unix_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| js_number(duration.as_secs()))
        .ok_or("Date d'observation indisponible.")?;
    Ok(InventorySnapshot {
        client,
        rows,
        complete,
        observed_unix_seconds,
        observed_at: Instant::now(),
    })
}

/// Call only after a native picker. P07 retains its platform and path policy.
/// This is intentionally not exposed as a new Tauri command in DFU-028.
pub fn inspect_ultimate_selection(
    path: PathBuf,
    client: GameClient,
) -> Result<InventorySnapshot, String> {
    let report = inspect_selected_library(path, client)?;
    capture(client, report)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct InventoryTotals {
    pub manifest_count: usize,
    pub distinct_title_count: usize,
    pub unknown_size_count: usize,
    pub repeated_id_count: usize,
    /// Never label this as actual bytes consumed. Unavailable for partial,
    /// ambiguous, unknown or overflowing inventories.
    pub total_declared_bytes: Option<u64>,
}

pub fn summarize(snapshots: &[&InventorySnapshot]) -> Result<InventoryTotals, String> {
    if snapshots.len() > MAX_LIBRARIES {
        return Err("Trop de bibliothèques sélectionnées.".into());
    }
    let mut ids = BTreeSet::new();
    let mut result = InventoryTotals {
        manifest_count: 0,
        distinct_title_count: 0,
        unknown_size_count: 0,
        repeated_id_count: 0,
        total_declared_bytes: Some(0),
    };
    for snapshot in snapshots {
        if !snapshot.complete {
            result.total_declared_bytes = None;
        }
        for row in &snapshot.rows {
            result.manifest_count += 1;
            // Conflicting records may denote the same title. Do not silently
            // discard one or pretend it is a second installed copy.
            if !ids.insert((row.client, row.id.to_ascii_lowercase())) {
                result.repeated_id_count += 1;
                result.total_declared_bytes = None;
            }
            match row.size {
                SizeEvidence::ManifestDeclared(bytes) => {
                    result.total_declared_bytes = result
                        .total_declared_bytes
                        .and_then(|total| total.checked_add(bytes))
                        .and_then(js_number);
                }
                SizeEvidence::Unknown => {
                    result.unknown_size_count += 1;
                    result.total_declared_bytes = None;
                }
            }
        }
    }
    result.distinct_title_count = ids.len();
    if snapshots.is_empty() {
        result.total_declared_bytes = None;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::inspect;
    use cap_std::{ambient_authority, fs::Dir};
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "dfu028-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn steam(&self, size: &str, present: bool) -> InventorySnapshot {
            let manifest = format!(
                r#""AppState" {{"appid" "42" "name" "Fixture" "installdir" "Jeu" "SizeOnDisk" "{size}"}}"#
            );
            let root = self.0.join("steamapps");
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join("appmanifest_42.acf"), &manifest).unwrap();
            if present {
                fs::create_dir_all(root.join("common/Jeu")).unwrap();
            }
            let snapshot = observe(&root, GameClient::Steam);
            assert_eq!(
                fs::read_to_string(root.join("appmanifest_42.acf")).unwrap(),
                manifest
            );
            snapshot
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn observe(root: &Path, client: GameClient) -> InventorySnapshot {
        let dir = Dir::open_ambient_dir(root, ambient_authority()).unwrap();
        capture(client, inspect(&dir, root, client).unwrap()).unwrap()
    }

    #[test]
    fn p07_steam_evidence_remains_declared_and_observed() {
        let f = Fixture::new();
        let snapshot = f.steam("6500", true);
        let row = &snapshot.rows()[0];
        assert_eq!(row.id(), "steam:42");
        assert_eq!(row.size(), SizeEvidence::ManifestDeclared(6500));
        assert!(matches!(
            row.location(),
            LocationEvidence::ObservedDirectory { .. }
        ));
        assert!(snapshot.complete());
        assert_eq!(
            summarize(&[&snapshot]).unwrap().total_declared_bytes,
            Some(6500)
        );
        assert!(snapshot.observed_unix_seconds() > 0);
    }

    #[test]
    fn epic_manifest_location_never_promoted_to_observed() {
        let f = Fixture::new();
        fs::write(f.0.join("fixture.item"), r#"{"AppName":"fixture","DisplayName":"Test","InstallLocation":"Z:\\Fake\\Game","InstallSize":0}"#).unwrap();
        let snapshot = observe(&f.0, GameClient::EpicGames);
        assert!(matches!(
            snapshot.rows()[0].location(),
            LocationEvidence::UnverifiedManifestPath { .. }
        ));
        assert_eq!(snapshot.rows()[0].size(), SizeEvidence::ManifestDeclared(0));
        assert_eq!(
            summarize(&[&snapshot]).unwrap().total_declared_bytes,
            Some(0)
        );
    }

    #[test]
    fn unknown_size_missing_folder_and_partial_refuse_total() {
        let f = Fixture::new();
        let snapshot = f.steam("9007199254740992", false);
        assert!(matches!(
            snapshot.rows()[0].location(),
            LocationEvidence::UnverifiedManifestPath { .. }
        ));
        assert_eq!(snapshot.rows()[0].size(), SizeEvidence::Unknown);
        let total = summarize(&[&snapshot]).unwrap();
        assert_eq!(total.unknown_size_count, 1);
        assert_eq!(total.total_declared_bytes, None);
        fs::write(f.0.join("steamapps/appmanifest_43.acf"), "bad").unwrap();
        let partial = f.steam("7", true);
        assert!(!partial.complete());
        assert_eq!(summarize(&[&partial]).unwrap().total_declared_bytes, None);
    }

    #[test]
    fn repeated_identity_and_sum_overflow_do_not_invent_storage() {
        let a = Fixture::new();
        let b = Fixture::new();
        let first = a.steam("5", true);
        let second = b.steam("8", true);
        let total = summarize(&[&first, &second]).unwrap();
        assert_eq!(
            (
                total.distinct_title_count,
                total.manifest_count,
                total.repeated_id_count
            ),
            (1, 2, 1)
        );
        assert_eq!(total.total_declared_bytes, None);
        let large = a.steam("9007199254740991", true);
        fs::write(b.0.join("fixture.item"), r#"{"AppName":"other","DisplayName":"Other","InstallLocation":"Z:\\Game","InstallSize":1}"#).unwrap();
        let other = observe(&b.0, GameClient::EpicGames);
        assert_eq!(
            summarize(&[&large, &other]).unwrap().total_declared_bytes,
            None
        );
    }

    #[test]
    fn unsupported_unknown_and_bounds_explicit() {
        for client in [GameClient::BattleNet, GameClient::Xbox, GameClient::Riot] {
            assert_eq!(adapter_status(client), AdapterStatus::Unsupported);
            assert!(inspect_ultimate_selection(PathBuf::from("anything"), client).is_err());
        }
        assert_eq!(
            adapter_status(GameClient::Unknown),
            AdapterStatus::Unrecognized
        );
        assert_eq!(summarize(&[]).unwrap().total_declared_bytes, None);
        let f = Fixture::new();
        let snapshot = f.steam("0", true);
        assert!(summarize(&[&snapshot; 17]).is_err());
    }
}

/// Optional local preview, not a transport or launch mechanism.
pub mod gameforge;
