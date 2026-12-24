//! Versioned, minimized GameForge preview and read-only re-observation.
//! Deliberately no file export, transport, executable, protocol URL or launcher.
use super::{InventoryRow, InventorySnapshot, LocationEvidence, SizeEvidence};
use crate::{
    games::GameClient,
    migration_policy::{
        propose_client_migration, InstallationEvidence, MigrationClient, MigrationEvidence,
        MigrationPlan, ProtectionAssessment, SourceAssessment,
    },
};
use serde::Serialize;
use std::{collections::BTreeSet, time::Duration};

const MAX_EXPORT_ROWS: usize = 256;
const MAX_OBSERVATION_AGE: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum LocationKind {
    ObservedDirectory,
    UnverifiedManifestPath,
    Unknown,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct PreviewRow {
    client: GameClient,
    game_id: String,
    declared_size_bytes: Option<u64>,
    location_kind: LocationKind,
}

/// This data remains in memory. An explicit selection previews the exact
/// fields that could be exported later, but is NOT authorization to transmit.
/// No Deserialize: remote responses do not reconstitute local observations.
#[derive(Debug, Serialize)]
pub struct GameForgePreview {
    version: u8,
    consumer: &'static str,
    state: &'static str,
    observed_unix_seconds: u64,
    games: Vec<PreviewRow>,
}

pub fn preview_selected(
    snapshot: &InventorySnapshot,
    selected_ids: &[&str],
) -> Result<GameForgePreview, &'static str> {
    if !snapshot.complete() || snapshot.observation_age() > MAX_OBSERVATION_AGE {
        return Err("Observation partielle ou périmée.");
    }
    if selected_ids.is_empty() || selected_ids.len() > MAX_EXPORT_ROWS {
        return Err("Sélection explicite bornée requise.");
    }
    let mut ids = BTreeSet::new();
    let mut games = Vec::with_capacity(selected_ids.len());
    for id in selected_ids {
        if !ids.insert(id.to_ascii_lowercase()) {
            return Err("Identité répétée.");
        }
        let row = unique_row(snapshot, id)?;
        if !matches!(row.client, GameClient::Steam | GameClient::EpicGames) {
            return Err("Client non pris en charge.");
        }
        games.push(PreviewRow {
            client: row.client,
            game_id: row.id.clone(),
            declared_size_bytes: match row.size() {
                SizeEvidence::ManifestDeclared(bytes) => Some(bytes),
                SizeEvidence::Unknown => None,
            },
            location_kind: match row.location() {
                LocationEvidence::ObservedDirectory { .. } => LocationKind::ObservedDirectory,
                LocationEvidence::UnverifiedManifestPath { .. } => {
                    LocationKind::UnverifiedManifestPath
                }
                LocationEvidence::Unknown => LocationKind::Unknown,
            },
        });
    }
    Ok(GameForgePreview {
        version: 1,
        consumer: "gameforge",
        state: "preview_only",
        observed_unix_seconds: snapshot.observed_unix_seconds(),
        games,
    })
}

fn unique_row<'a>(
    snapshot: &'a InventorySnapshot,
    id: &str,
) -> Result<&'a InventoryRow, &'static str> {
    // Treat case variants as ambiguous, never map one client's ID to another.
    let mut matches = snapshot
        .rows()
        .iter()
        .filter(|row| row.id.eq_ignore_ascii_case(id));
    let row = matches.next().ok_or("Titre non observé.")?;
    if matches.next().is_some() || row.id != id {
        return Err("Identité ambiguë.");
    }
    Ok(row)
}

/// Information only. P07 cannot establish source permissions/protection from
/// manifest evidence; do not promote a location observation to migration rights.
pub fn client_guide(snapshot: &InventorySnapshot, id: &str) -> Result<MigrationPlan, &'static str> {
    if !snapshot.complete() || snapshot.observation_age() > MAX_OBSERVATION_AGE {
        return Err("Refaire l'observation.");
    }
    let row = unique_row(snapshot, id)?;
    let client = match row.client {
        GameClient::Steam => MigrationClient::Steam,
        GameClient::EpicGames => MigrationClient::EpicGames,
        GameClient::BattleNet => MigrationClient::BattleNet,
        GameClient::Xbox => MigrationClient::Xbox,
        GameClient::Riot => MigrationClient::Riot,
        GameClient::Unknown => MigrationClient::Unknown,
    };
    Ok(propose_client_migration(MigrationEvidence {
        client,
        installation: if row.client == GameClient::Steam
            && matches!(row.location(), LocationEvidence::ObservedDirectory { .. })
        {
            InstallationEvidence::VerifiedClientManifest
        } else {
            InstallationEvidence::Unknown
        },
        source: SourceAssessment::Unknown,
        protection: ProtectionAssessment::Unknown,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reobservation {
    Unverified,
    SameLocationText,
    ChangedLocationTextNeedsClientCheck,
}

/// Before and after must be observations created by the native selection
/// adapter in this process. A change of displayed text (even after a new
/// selection) is not proof of distinct physical directories, source absence,
/// file integrity or success. Epic declared paths never qualify.
pub fn compare_after_client_action(
    before: &InventorySnapshot,
    after: &InventorySnapshot,
    id: &str,
) -> Reobservation {
    if !before.complete()
        || !after.complete()
        || after.observed_at <= before.observed_at
        || after.observation_age() > MAX_OBSERVATION_AGE
        || before.client() != GameClient::Steam
        || after.client() != GameClient::Steam
    {
        return Reobservation::Unverified;
    }
    let (Ok(old), Ok(new)) = (unique_row(before, id), unique_row(after, id)) else {
        return Reobservation::Unverified;
    };
    let (
        LocationEvidence::ObservedDirectory { path: old },
        LocationEvidence::ObservedDirectory { path: new },
    ) = (old.location(), new.location())
    else {
        return Reobservation::Unverified;
    };
    // ASCII case/slash aliases conservatively treated as same display location.
    if old
        .replace('/', "\\")
        .eq_ignore_ascii_case(&new.replace('/', "\\"))
    {
        Reobservation::SameLocationText
    } else {
        Reobservation::ChangedLocationTextNeedsClientCheck
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{inspect, ultimate_inventory::capture};
    use cap_std::{ambient_authority, fs::Dir};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "dfu029-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn steam(&self, present: bool) -> InventorySnapshot {
            let root = self.0.join("steamapps");
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join("appmanifest_42.acf"), r#""AppState" {"appid" "42" "name" "PRIVATE GAME TITLE" "installdir" "PRIVATE_FOLDER" "SizeOnDisk" "42"}"#).unwrap();
            if present {
                fs::create_dir_all(root.join("common/PRIVATE_FOLDER")).unwrap();
            }
            let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
            capture(
                GameClient::Steam,
                inspect(&dir, &root, GameClient::Steam).unwrap(),
            )
            .unwrap()
        }
        fn epic(&self) -> InventorySnapshot {
            fs::write(self.0.join("fixture.item"), r#"{"AppName":"fixture","DisplayName":"PRIVATE","InstallLocation":"Z:\\Private\\Game"}"#).unwrap();
            let dir = Dir::open_ambient_dir(&self.0, ambient_authority()).unwrap();
            capture(
                GameClient::EpicGames,
                inspect(&dir, &self.0, GameClient::EpicGames).unwrap(),
            )
            .unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn preview_requires_explicit_bounded_exact_selection_and_minimizes_fields() {
        let f = Fixture::new();
        let snapshot = f.steam(true);
        assert!(preview_selected(&snapshot, &[]).is_err());
        assert!(preview_selected(&snapshot, &["steam:42"; 257]).is_err());
        assert!(preview_selected(&snapshot, &["steam:42", "steam:42"]).is_err());
        assert!(preview_selected(&snapshot, &["STEAM:42"]).is_err());
        assert!(preview_selected(&snapshot, &["steam:43"]).is_err());
        let preview = preview_selected(&snapshot, &["steam:42"]).unwrap();
        let value = serde_json::to_value(&preview).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["consumer"], "gameforge");
        assert_eq!(value["state"], "preview_only");
        assert_eq!(
            value["games"][0],
            serde_json::json!({"client":"steam","game_id":"steam:42","declared_size_bytes":42,"location_kind":"observed_directory"})
        );
        assert_eq!(value.as_object().unwrap().len(), 5);
        let serialized = serde_json::to_string(&preview).unwrap();
        assert!(!serialized.contains("PRIVATE"));
        assert!(!serialized.contains("steamapps"));
        assert!(!serialized.contains("command"));
        assert!(!serialized.contains("token"));
    }

    #[test]
    fn epic_unknown_size_and_declared_location_remain_unverified() {
        let f = Fixture::new();
        let snapshot = f.epic();
        let value =
            serde_json::to_value(preview_selected(&snapshot, &["epic:fixture"]).unwrap()).unwrap();
        assert_eq!(
            value["games"][0]["declared_size_bytes"],
            serde_json::Value::Null
        );
        assert_eq!(
            value["games"][0]["location_kind"],
            "unverified_manifest_path"
        );
        assert_eq!(
            compare_after_client_action(&snapshot, &f.epic(), "epic:fixture"),
            Reobservation::Unverified
        );
    }

    #[test]
    fn guide_read_only_and_refused_for_unverified_protection() {
        let f = Fixture::new();
        let snapshot = f.steam(true);
        let plan = client_guide(&snapshot, "steam:42").unwrap();
        assert_eq!(
            plan.decision,
            crate::migration_policy::MigrationDecision::SourceUnverified
        );
        assert!(plan.steps.is_empty());
        assert!(plan
            .support_url
            .unwrap()
            .starts_with("https://help.steampowered.com/"));
        assert!(client_guide(&snapshot, "steam:43").is_err());
    }

    #[test]
    fn location_change_only_information_and_fresh_observations_required() {
        let a = Fixture::new();
        let before = a.steam(true);
        let b = Fixture::new();
        let second = b.steam(true);
        assert_eq!(
            compare_after_client_action(&before, &before, "steam:42"),
            Reobservation::Unverified
        );
        assert_eq!(
            compare_after_client_action(&second, &before, "steam:42"),
            Reobservation::Unverified
        );
        assert_eq!(
            compare_after_client_action(&before, &a.steam(true), "steam:42"),
            Reobservation::SameLocationText
        );
        assert_eq!(
            compare_after_client_action(&before, &second, "steam:42"),
            Reobservation::ChangedLocationTextNeedsClientCheck
        );
        let absent = Fixture::new().steam(false);
        assert_eq!(
            compare_after_client_action(&before, &absent, "steam:42"),
            Reobservation::Unverified
        );
        assert_eq!(
            compare_after_client_action(&before, &second, "steam:43"),
            Reobservation::Unverified
        );
        // Both fixture originals still exist. A changed location is no success.
        assert!(a.0.join("steamapps/common/PRIVATE_FOLDER").exists());
    }

    #[test]
    fn partial_stale_and_duplicate_observations_refused() {
        let f = Fixture::new();
        let mut stale = f.steam(true);
        stale.observed_at = std::time::Instant::now()
            .checked_sub(MAX_OBSERVATION_AGE + Duration::from_secs(1))
            .unwrap();
        assert!(preview_selected(&stale, &["steam:42"]).is_err());
        assert!(client_guide(&stale, "steam:42").is_err());
        let mut partial = f.steam(true);
        partial.complete = false;
        assert!(preview_selected(&partial, &["steam:42"]).is_err());
        assert_eq!(
            compare_after_client_action(&partial, &f.steam(true), "steam:42"),
            Reobservation::Unverified
        );
        let mut duplicate = f.steam(true);
        duplicate.rows.push(duplicate.rows[0].clone());
        assert!(preview_selected(&duplicate, &["steam:42"]).is_err());
    }
}
