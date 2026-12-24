use super::*;
use cap_std::ambient_authority;
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir()
            .join(format!(
                "diskforge-games-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ))
            .join(name);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }
    fn read(&self, client: GameClient) -> LibraryReport {
        let dir = Dir::open_ambient_dir(&self.root, ambient_authority()).unwrap();
        inspect(&dir, &self.root, client).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.root.parent().unwrap());
    }
}
const STEAM: &str = r#""AppState" {"appid" "42" "name" "Jeu de test" "installdir" "Jeu" "SizeOnDisk" "6500" "InstalledDepots" {"1" { "manifest" "123" }}}"#;
#[test]
fn steam_manifest_report_observes_contained_folder() {
    let fixture = Fixture::new("steamapps");
    fixture.write("appmanifest_42.acf", STEAM);
    fs::create_dir_all(fixture.root.join("common/Jeu")).unwrap();
    let r = fixture.read(GameClient::Steam);
    assert!(r.complete);
    assert_eq!(r.clients, vec![GameClient::Steam]);
    assert!(r.observed_unix_seconds.is_some_and(|time| time > 0));
    assert_eq!(r.games.len(), 1);
    let game = &r.games[0];
    assert_eq!(game.id, "steam:42");
    assert_eq!(game.title, "Jeu de test");
    assert_eq!(game.size_bytes, Some(6500));
    assert!(game.installed);
    assert_eq!(game.directory_classification.code, "installed_application");
    assert_eq!(game.migration_plan.decision, "source_unverified");
    assert!(game.migration_plan.steps.is_empty());
    assert_eq!(
        game.migration_plan.support_url,
        Some("https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327")
    );
    let wire = serde_json::to_value(&game.migration_plan).unwrap();
    let object = wire.as_object().unwrap();
    assert_eq!(object.len(), 4);
    for key in ["decision", "explanation", "support_url", "steps"] {
        assert!(object.contains_key(key));
    }
    assert!(wire.get("command").is_none());
    assert!(wire.get("path").is_none());
    assert_eq!(
        fs::read_to_string(fixture.root.join("appmanifest_42.acf")).unwrap(),
        STEAM
    );
}
#[test]
fn steam_manifest_refuses_traversal_mismatches_and_duplicate_keys() {
    let f = Fixture::new("steamapps");
    f.write(
        "appmanifest_42.acf",
        &STEAM.replace("\"Jeu\"", "\"../secret\""),
    );
    f.write("appmanifest_43.acf", STEAM);
    assert!(f.read(GameClient::Steam).games.is_empty());
    assert!(steam_fields(r#""AppState" {"name" "a" "NAME" "b"}"#).is_err());
    assert!(steam_fields(r#""AppState" { "app" {"bad" "nested"}"#).is_err());
    assert!(steam_fields(r#""AppState" { "name" "jeu"} garbage"#).is_err());
}
#[test]
fn missing_game_directory_not_reported_as_confirmed() {
    let f = Fixture::new("steamapps");
    f.write(
        "appmanifest_42.acf",
        &STEAM.replace("6500", "9007199254740992"),
    );
    let r = f.read(GameClient::Steam);
    assert_eq!(r.games.len(), 1);
    assert!(!r.games[0].installed);
    assert_eq!(
        r.games[0].directory_classification.code,
        "installed_application"
    );
    assert_eq!(r.games[0].migration_plan.decision, "source_unverified");
    assert!(r.games[0].migration_plan.steps.is_empty());
    assert_eq!(r.games[0].size_bytes, None);
}
#[test]
fn epic_location_is_unverified_and_no_external_files_opened() {
    let f = Fixture::new("Manifests");
    f.write("fixture.item",r#"{"AppName":"fixture","DisplayName":"Epic fictif","InstallLocation":"Z:\\Fake\\Game","InstallSize":12}"#);
    f.write("broken.item", "{");
    f.write(
        "danger.item",
        r#"{"AppName":"bad","DisplayName":"Mauvais","InstallLocation":"Z:\\..\\Windows"}"#,
    );
    let r = f.read(GameClient::EpicGames);
    assert!(!r.complete);
    assert_eq!(r.diagnostics.len(), 2);
    assert_eq!(r.games.len(), 1);
    assert_eq!(r.games[0].size_bytes, Some(12));
    assert!(!r.games[0].installed);
    assert_eq!(
        r.games[0].directory_classification.code,
        "installed_application"
    );
    assert_eq!(r.games[0].migration_plan.decision, "source_unverified");
    assert_eq!(
        r.games[0].installation_path.as_deref(),
        Some(r"Z:\Fake\Game")
    );
    assert!(declared_windows_path(r"\\server\share\game").is_none());
    assert!(declared_windows_path(r"Z:\CON").is_none());
    assert!(declared_windows_path(r"Z:\").is_none());
}
#[test]
fn oversized_and_non_manifest_files_are_not_read() {
    let f = Fixture::new("steamapps");
    f.write("appmanifest_42.acf", &"x".repeat(MAX_MANIFEST as usize + 1));
    f.write("other.txt", STEAM);
    let r = f.read(GameClient::Steam);
    assert_eq!(r.games.len(), 0);
    assert!(!r.complete);
    assert_eq!(r.diagnostics.len(), 1);
    assert!(r.clients.is_empty());
}
#[cfg(unix)]
#[test]
fn manifest_links_and_directory_links_refused() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new("steamapps");
    f.write("ordinary.txt", STEAM);
    symlink(
        f.root.join("ordinary.txt"),
        f.root.join("appmanifest_42.acf"),
    )
    .unwrap();
    let r = f.read(GameClient::Steam);
    assert!(r.games.is_empty());
    assert!(!r.complete);
    fs::remove_file(f.root.join("appmanifest_42.acf")).unwrap();
    fs::hard_link(
        f.root.join("ordinary.txt"),
        f.root.join("appmanifest_42.acf"),
    )
    .unwrap();
    assert!(f.read(GameClient::Steam).games.is_empty());
    fs::remove_file(f.root.join("appmanifest_42.acf")).unwrap();
    f.write("appmanifest_42.acf", STEAM);
    fs::create_dir(f.root.join("external")).unwrap();
    fs::create_dir(f.root.join("external/Jeu")).unwrap();
    symlink(f.root.join("external"), f.root.join("common")).unwrap();
    let report = f.read(GameClient::Steam);
    assert!(!report.games[0].installed);
    assert_eq!(
        report.games[0].directory_classification.code,
        "installed_application"
    );
    assert_eq!(report.games[0].migration_plan.decision, "source_unverified");
}
#[test]
fn unsupported_adapters_fail_closed() {
    assert!(GameClient::Riot.folder().is_err());
    assert!(GameClient::BattleNet.folder().is_err());
    assert!(GameClient::Xbox.folder().is_err());
}

#[test]
fn rejects_ambiguous_names_and_vdf_objects() {
    assert!(!safe_component("COM¹"));
    assert!(!safe_component("LPT²"));
    assert!(!safe_component("RUNNER~1"));
    assert!(!nice_text("jeu\u{202e}txt", 256));
    assert!(steam_id("appmanifest_042.acf").is_none());
    assert!(steam_id("appmanifest_4294967296.acf").is_none());
    assert!(steam_fields(r#""AppState" {"name" {} "name" "test"}"#).is_err());
}

#[test]
fn hardlinked_manifest_refused() {
    let f = Fixture::new("steamapps");
    f.write("ordinary.txt", STEAM);
    fs::hard_link(
        f.root.join("ordinary.txt"),
        f.root.join("appmanifest_42.acf"),
    )
    .unwrap();
    let r = f.read(GameClient::Steam);
    assert!(r.games.is_empty());
    assert!(!r.complete);
}
#[cfg(windows)]
#[test]
fn selected_windows_metadata_folder_native_entrypoint() {
    let f = Fixture::new("steamapps");
    f.write("appmanifest_42.acf", STEAM);
    fs::create_dir_all(f.root.join("common/Jeu")).unwrap();
    // TEMP supplied by Windows runners may use the DOS short name RUNNER~1.
    // Canonicalize ONLY the synthetic test fixture created by this test so
    // the native entrypoint receives a real long path. Production rejects
    // aliases and never canonicalizes a user's selection.
    let original_ambiguous = f.root.components().any(|part| match part {
        std::path::Component::Normal(name) => !name.to_str().is_some_and(safe_component),
        _ => false,
    });
    eprintln!("Le chemin TEMP initial possède un composant refusé : {original_ambiguous}");
    if original_ambiguous {
        assert!(inspect_selected_library(f.root.clone(), GameClient::Steam).is_err());
    }
    let selected = fs::canonicalize(&f.root).unwrap();
    assert!(selected.components().all(|part| match part {
        std::path::Component::Normal(name) => name.to_str().is_some_and(safe_component),
        _ => true,
    }));
    let r = inspect_selected_library(selected.clone(), GameClient::Steam).unwrap();
    assert_eq!(r.games.len(), 1);
    assert!(r.complete);
    assert!(r.games[0].installed);
    assert_eq!(
        r.games[0].directory_classification.code,
        "installed_application"
    );
    assert_eq!(r.games[0].migration_plan.decision, "source_unverified");
    assert!(inspect_selected_library(selected, GameClient::EpicGames).is_err());
}
#[cfg(not(windows))]
#[test]
fn native_picker_entrypoint_fails_closed_outside_windows() {
    let f = Fixture::new("steamapps");
    f.write("appmanifest_42.acf", STEAM);
    assert!(inspect_selected_library(f.root.clone(), GameClient::Steam).is_err());
}

#[test]
fn detected_rows_never_promote_missing_migration_guards() {
    for client in [
        GameClient::Steam,
        GameClient::EpicGames,
        GameClient::BattleNet,
        GameClient::Xbox,
        GameClient::Riot,
        GameClient::Unknown,
    ] {
        for installed in [false, true] {
            let plan = migration_plan_from_detection(client, installed);
            assert_eq!(plan.decision, "source_unverified");
            assert!(plan.steps.is_empty());
            match client {
                GameClient::Steam => assert_eq!(
                    plan.support_url,
                    Some("https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327")
                ),
                GameClient::EpicGames => assert_eq!(
                    plan.support_url,
                    Some("https://www.epicgames.com/help/c-32735058/c-36403860/a12469649?lang=fr")
                ),
                _ => assert!(plan.support_url.is_none()),
            }
        }
    }
}

#[test]
fn classification_output_cannot_approve_moves_and_unknown_clients_are_not_candidates() {
    for client in [
        GameClient::Steam,
        GameClient::EpicGames,
        GameClient::BattleNet,
        GameClient::Xbox,
        GameClient::Riot,
        GameClient::Unknown,
    ] {
        for corroborated in [false, true] {
            let label = classification_from_detection(client, corroborated);
            let expected = match (client, corroborated) {
                (GameClient::Steam | GameClient::EpicGames, true) => "installed_application",
                _ => "unknown",
            };
            assert_eq!(label.code, expected);
            let wire = serde_json::to_value(&label).unwrap();
            let object = wire.as_object().unwrap();
            assert_eq!(object.len(), 2);
            assert!(object.contains_key("code"));
            assert!(object.contains_key("explanation"));
            assert!(wire.get("path").is_none());
            assert!(wire.get("command").is_none());
            assert!(wire.get("allowed").is_none());
            assert_ne!(label.code, "ordinary_folder_candidate");
        }
        assert_eq!(
            migration_plan_from_detection(client, true).decision,
            "source_unverified"
        );
    }
}

#[test]
fn epic_unusable_size_remains_unknown_without_losing_recognized_manifest() {
    let fixture = Fixture::new("Manifests");
    for (id, value) in [
        ("missing", ""),
        ("string", r#","InstallSize":"123""#),
        ("negative", r#","InstallSize":-1"#),
        ("large", r#","InstallSize":9007199254740992"#),
        ("zero", r#","InstallSize":0"#),
    ] {
        let json = format!(
            r#"{{"AppName":"{id}","DisplayName":"Test","InstallLocation":"Z:\\Fake\\Game"{value}}}"#
        );
        fixture.write(&format!("{id}.item"), &json);
    }
    let report = fixture.read(GameClient::EpicGames);
    assert!(report.complete);
    assert_eq!(report.games.len(), 5);
    for game in report.games {
        assert_eq!(
            game.size_bytes,
            if game.id == "epic:zero" {
                Some(0)
            } else {
                None
            }
        );
        assert!(!game.installed);
    }
}
