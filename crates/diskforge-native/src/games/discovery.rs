//! Explicit, bounded Windows discovery of Steam and Epic manifest folders.
//! No filesystem path from the renderer, background job, recursion or migration.
#[cfg(any(windows, test))]
use super::Token;
use super::{GameClient, LibraryReport};
use serde::Serialize;

#[cfg(any(windows, test))]
const MAX_ROOTS: usize = 16;
#[cfg(any(windows, test))]
const MAX_HINTS: usize = 64;
#[cfg(any(windows, test))]
const MAX_CONFIG_ENTRIES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryStatus {
    Detected,
    NoGamesObserved,
    NotDetected,
    Partial,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DiscoveryClient {
    pub client: GameClient,
    pub status: DiscoveryStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DiscoveryIssue {
    pub client: GameClient,
    /// Fixed code, not a path, OS error, registry value or manifest payload.
    pub code: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiscoveryReport {
    pub reports: Vec<LibraryReport>,
    pub clients: Vec<DiscoveryClient>,
    pub issues: Vec<DiscoveryIssue>,
}

/// Strictly consume the local libraryfolders.vdf convention. Only numeric
/// library keys and their exact path field become hints. Never inspect apps,
/// content metadata, loginusers, or external config referenced by the file.
#[cfg(any(windows, test))]
fn library_hints(text: &str) -> Result<Vec<String>, &'static str> {
    let tokens = super::vdf_tokens(text)?;
    if !matches!(tokens.first(), Some(Token::String(s)) if s.eq_ignore_ascii_case("libraryfolders"))
        || tokens.get(1) != Some(&Token::Open)
    {
        return Err("invalid_library_index");
    }
    let mut keys = std::collections::BTreeSet::new();
    let mut i = 2;
    let mut hints = Vec::new();
    loop {
        match tokens.get(i) {
            Some(Token::Close) if i + 1 == tokens.len() => return Ok(hints),
            Some(Token::String(key)) => {
                if keys.len() >= MAX_CONFIG_ENTRIES || !keys.insert(key.to_ascii_lowercase()) {
                    return Err("invalid_library_index");
                }
                let numeric =
                    !key.is_empty() && key.len() <= 10 && key.bytes().all(|v| v.is_ascii_digit());
                i += 1;
                match tokens.get(i) {
                    Some(Token::String(path)) => {
                        if numeric {
                            hints.push(path.clone());
                        }
                        i += 1;
                    }
                    Some(Token::Open) => {
                        i += 1;
                        if numeric {
                            let mut inner_keys = std::collections::BTreeSet::new();
                            let mut path = None;
                            loop {
                                match tokens.get(i) {
                                    Some(Token::Close) => {
                                        i += 1;
                                        break;
                                    }
                                    Some(Token::String(field)) => {
                                        if inner_keys.len() >= MAX_CONFIG_ENTRIES
                                            || !inner_keys.insert(field.to_ascii_lowercase())
                                        {
                                            return Err("invalid_library_index");
                                        }
                                        i += 1;
                                        match tokens.get(i) {
                                            Some(Token::String(value)) => {
                                                if field.eq_ignore_ascii_case("path") {
                                                    path = Some(value.clone());
                                                }
                                                i += 1;
                                            }
                                            Some(Token::Open)
                                                if !field.eq_ignore_ascii_case("path") =>
                                            {
                                                i += 1;
                                                super::skip_vdf_object(&tokens, &mut i)?;
                                            }
                                            _ => return Err("invalid_library_index"),
                                        }
                                    }
                                    _ => return Err("invalid_library_index"),
                                }
                            }
                            hints.push(path.ok_or("invalid_library_index")?);
                        } else {
                            super::skip_vdf_object(&tokens, &mut i)?;
                        }
                    }
                    _ => return Err("invalid_library_index"),
                }
                if hints.len() > MAX_HINTS {
                    return Err("library_limit");
                }
            }
            _ => return Err("invalid_library_index"),
        }
    }
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    KnownFolder,
    Registry,
    SteamIndex,
}
#[cfg(any(windows, test))]
impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::KnownFolder => "Dossier Windows attendu",
            Self::Registry => "Registre local Steam",
            Self::SteamIndex => "Index local des bibliothèques Steam",
        }
    }
}
#[cfg(any(windows, test))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    client: GameClient,
    folder: String,
    origin: Origin,
}

/// Additional automatic-discovery restrictions beyond P07. Arbitrary user
/// profiles, WindowsApps, network/device paths, aliases and system directories
/// remain opt-in manual picker cases, never automatic sources.
#[cfg(any(windows, test))]
fn candidate(client: GameClient, parent: &str, origin: Origin) -> Option<Candidate> {
    let normalized = super::declared_windows_path(parent)?.replace('/', "\\");
    let normalized = normalized.trim_end_matches('\\');
    let components: Vec<_> = normalized
        .get(3..)?
        .split('\\')
        .map(str::to_ascii_lowercase)
        .collect();
    if components.len() > 124
        || components.iter().any(|name| {
            matches!(
                name.as_str(),
                "users"
                    | "documents and settings"
                    | "windows"
                    | "windowsapps"
                    | "wpsystem"
                    | "system volume information"
                    | "$recycle.bin"
                    | "recovery"
                    | "perflogs"
            )
        })
    {
        return None;
    }
    // Only the exact known ProgramData/Epic path is generated, not Registry/VDF candidates.
    if components.iter().any(|name| name == "programdata")
        && !(client == GameClient::EpicGames && origin == Origin::KnownFolder)
    {
        return None;
    }
    if client == GameClient::EpicGames && origin != Origin::KnownFolder {
        return None;
    }
    let suffix = match client {
        GameClient::Steam => "steamapps",
        GameClient::EpicGames => "Epic\\EpicGamesLauncher\\Data\\Manifests",
        _ => return None,
    };
    Some(Candidate {
        client,
        folder: format!("{normalized}\\{suffix}"),
        origin,
    })
}

#[cfg(any(windows, test))]
fn status(
    reports: &[LibraryReport],
    issues: &[DiscoveryIssue],
    client: GameClient,
) -> DiscoveryStatus {
    let observed: Vec<_> = reports
        .iter()
        .filter(|r| {
            r.clients.contains(&client)
                || r.diagnostics.iter().any(|d| d.client == client)
                || (r.source.to_ascii_lowercase().ends_with("steamapps")
                    && client == GameClient::Steam)
                || (r.source.to_ascii_lowercase().ends_with("manifests")
                    && client == GameClient::EpicGames)
        })
        .collect();
    let errors =
        issues.iter().any(|issue| issue.client == client) || observed.iter().any(|r| !r.complete);
    match (
        observed.is_empty(),
        errors,
        observed.iter().any(|r| !r.games.is_empty()),
    ) {
        (true, true, _) => DiscoveryStatus::Unavailable,
        (true, false, _) => DiscoveryStatus::NotDetected,
        (false, true, _) => DiscoveryStatus::Partial,
        (false, false, true) => DiscoveryStatus::Detected,
        (false, false, false) => DiscoveryStatus::NoGamesObserved,
    }
}

#[cfg(any(windows, test))]
use std::{
    collections::{BTreeSet, VecDeque},
    io::ErrorKind,
    path::Path,
};
#[cfg(any(windows, test))]
enum CandidateOpenError {
    Missing,
    Refused,
}

#[cfg(any(windows, test))]
fn note(issues: &mut Vec<DiscoveryIssue>, client: GameClient, code: &'static str) {
    if issues.len() < 128
        && !issues
            .iter()
            .any(|issue| issue.client == client && issue.code == code)
    {
        issues.push(DiscoveryIssue { client, code });
    }
}

#[cfg(any(windows, test))]
fn add(
    queue: &mut VecDeque<Candidate>,
    issues: &mut Vec<DiscoveryIssue>,
    client: GameClient,
    path: &str,
    origin: Origin,
) {
    if let Some(value) = candidate(client, path, origin) {
        if queue.len() < MAX_HINTS {
            queue.push_back(value);
        } else {
            note(issues, client, "library_limit");
        }
    } else {
        note(issues, client, "unsafe_location");
    }
}

/// The platform supplies an already-confined directory handle. Tests inject
/// only synthetic fixture handles, never registry or the user's volumes.
#[cfg(any(windows, test))]
fn discover_candidates(
    mut queue: VecDeque<Candidate>,
    mut issues: Vec<DiscoveryIssue>,
    mut open: impl FnMut(&Candidate) -> Result<cap_std::fs::Dir, CandidateOpenError>,
) -> DiscoveryReport {
    let mut reports = Vec::new();
    let mut seen = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut examined = 0;
    while let Some(hint) = queue.pop_front() {
        if !seen.insert((hint.client, hint.folder.to_ascii_lowercase())) {
            continue;
        }
        if examined >= MAX_ROOTS {
            note(&mut issues, hint.client, "library_limit");
            for other in queue {
                note(&mut issues, other.client, "library_limit");
            }
            break;
        }
        examined += 1;
        let path = Path::new(&hint.folder);
        let dir = match open(&hint) {
            Ok(dir) => dir,
            Err(CandidateOpenError::Missing) if hint.origin == Origin::KnownFolder => continue,
            Err(_) => {
                note(&mut issues, hint.client, "library_unavailable");
                continue;
            }
        };
        // Only initial Steam candidates may list additional libraries.
        // VDF-derived roots do not spawn further discovery (no recursion).
        if hint.client == GameClient::Steam && hint.origin != Origin::SteamIndex {
            let mut budget = super::MAX_MANIFEST;
            match super::read_manifest(&dir, "libraryfolders.vdf", &mut budget) {
                Ok(text) => match library_hints(&text) {
                    Ok(paths) => {
                        for parent in paths {
                            add(
                                &mut queue,
                                &mut issues,
                                GameClient::Steam,
                                &parent,
                                Origin::SteamIndex,
                            );
                        }
                    }
                    Err(_) => note(&mut issues, GameClient::Steam, "library_index_invalid"),
                },
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    note(&mut issues, GameClient::Steam, "library_index_missing")
                }
                Err(_) => note(&mut issues, GameClient::Steam, "library_index_unavailable"),
            }
        }
        match super::inspect(&dir, path, hint.client) {
            Ok(mut report) => {
                for game in &mut report.games {
                    game.provenance = format!("{} • {}", hint.origin.label(), game.provenance);
                    // Different library observations for the same ID are not
                    // silently collapsed or proof of two installations.
                    if !seen_ids.insert((game.client, game.id.to_ascii_lowercase())) {
                        note(&mut issues, hint.client, "repeated_game_identity");
                        report.complete = false;
                    }
                }
                reports.push(report);
            }
            Err(_) => note(&mut issues, hint.client, "library_unavailable"),
        }
    }
    let clients = [GameClient::Steam, GameClient::EpicGames]
        .into_iter()
        .map(|client| DiscoveryClient {
            client,
            status: status(&reports, &issues, client),
        })
        .collect();
    DiscoveryReport {
        reports,
        clients,
        issues,
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::{
        core::GUID,
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
            System::{
                Com::CoTaskMemFree,
                Registry::{
                    RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_NOEXPAND,
                    RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY,
                },
            },
            UI::Shell::{
                FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86,
                SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY,
            },
        },
    };

    // Shell allocation is freed on every return. Do not request folder creation
    // or enumerate their content. The path is still an untrusted hint.
    fn known_folder(id: &GUID) -> Result<String, ()> {
        let mut ptr = null_mut();
        let hr =
            unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut ptr) };
        let result = if hr >= 0 && !ptr.is_null() {
            // Official API promises a NUL-terminated allocated UTF-16 string.
            let mut len = 0usize;
            while len < 1024 && unsafe { *ptr.add(len) } != 0 {
                len += 1;
            }
            if len == 0 || len == 1024 {
                Err(())
            } else {
                String::from_utf16(unsafe { std::slice::from_raw_parts(ptr, len) }).map_err(|_| ())
            }
        } else {
            Err(())
        };
        if !ptr.is_null() {
            unsafe { CoTaskMemFree(ptr.cast()) };
        }
        result
    }

    // Only these fixed installation-directory values; never enumerate keys or
    // read SteamExe, loginusers, account identifiers, auth data or credentials.
    fn steam_registry(key: HKEY, name: &str, view: u32) -> Result<Option<String>, ()> {
        let subkey: Vec<u16> = "Software\\Valve\\Steam".encode_utf16().chain([0]).collect();
        let value: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut buf = [0u16; 1024];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        let result = unsafe {
            RegGetValueW(
                key,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ | RRF_NOEXPAND | view,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if matches!(result, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            return Ok(None);
        }
        if result != ERROR_SUCCESS
            || bytes < 2
            || bytes % 2 != 0
            || bytes as usize > std::mem::size_of_val(&buf)
        {
            return Err(());
        }
        let value = &buf[..bytes as usize / 2];
        if value.last() != Some(&0) || value[..value.len() - 1].contains(&0) {
            return Err(());
        }
        String::from_utf16(&value[..value.len() - 1])
            .map(Some)
            .map_err(|_| ())
    }

    pub fn discover() -> DiscoveryReport {
        let mut queue = VecDeque::new();
        let mut issues = Vec::new();
        // Registration hints support custom installation locations and x64/ARM64 views.
        for (root, value, view) in [
            (HKEY_CURRENT_USER, "SteamPath", 0),
            (HKEY_LOCAL_MACHINE, "InstallPath", RRF_SUBKEY_WOW6432KEY),
            (HKEY_LOCAL_MACHINE, "InstallPath", RRF_SUBKEY_WOW6464KEY),
        ] {
            match steam_registry(root, value, view) {
                Ok(Some(path)) => add(
                    &mut queue,
                    &mut issues,
                    GameClient::Steam,
                    &path,
                    Origin::Registry,
                ),
                Ok(None) => {}
                Err(()) => note(&mut issues, GameClient::Steam, "registry_unavailable"),
            }
        }
        for id in [FOLDERID_ProgramFilesX86, FOLDERID_ProgramFiles] {
            match known_folder(&id) {
                Ok(path) => add(
                    &mut queue,
                    &mut issues,
                    GameClient::Steam,
                    &format!("{path}\\Steam"),
                    Origin::KnownFolder,
                ),
                Err(()) => note(&mut issues, GameClient::Steam, "known_folder_unavailable"),
            }
        }
        match known_folder(&FOLDERID_ProgramData) {
            Ok(path) => add(
                &mut queue,
                &mut issues,
                GameClient::EpicGames,
                &path,
                Origin::KnownFolder,
            ),
            Err(()) => note(
                &mut issues,
                GameClient::EpicGames,
                "known_folder_unavailable",
            ),
        }
        discover_candidates(queue, issues, |hint| {
            super::super::open_library_root_detailed(
                std::path::Path::new(&hint.folder),
                hint.client,
            )
            .map_err(|error| match error {
                super::super::LibraryOpenError::Missing => CandidateOpenError::Missing,
                super::super::LibraryOpenError::Refused(_) => CandidateOpenError::Refused,
            })
        })
    }
}

/// No path/client arguments; the caller explicitly requests one local scan.
pub fn discover_game_libraries() -> DiscoveryReport {
    #[cfg(windows)]
    {
        platform::discover()
    }
    #[cfg(not(windows))]
    {
        let clients = [GameClient::Steam, GameClient::EpicGames]
            .into_iter()
            .map(|client| DiscoveryClient {
                client,
                status: DiscoveryStatus::Unavailable,
            })
            .collect();
        DiscoveryReport {
            reports: vec![],
            clients,
            issues: vec![
                DiscoveryIssue {
                    client: GameClient::Steam,
                    code: "windows_only",
                },
                DiscoveryIssue {
                    client: GameClient::EpicGames,
                    code: "windows_only",
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_modern_index_extract_only_numeric_paths() {
        let hints=library_hints(r#""libraryfolders" {"TimeNextStatsReport" "999" "0" {"path" "C:\\Program Files (x86)\\Steam" "apps" {"123" "42"} "label" "X"} "1" "D:\\SteamLibrary"}"#).unwrap();
        assert_eq!(
            hints,
            vec![r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]
        );
    }
    #[test]
    fn malformed_duplicate_or_complex_index_fails_closed() {
        for input in [
            r#""libraryfolders" {"1" {"path" "D:\\Games" "PATH" "C:\\Private"}}"#,
            r#""libraryfolders" {"1" "D:\\Steam" "1" "C:\\Other"}"#,
            r#""libraryfolders" {"0" {"path" {}}}"#,
            r#""libraryfolders" {"0" {"apps" {"1" "2"}}}"#,
            r#""libraryfolders" {"1" "D:\\Steam"} garbage"#,
        ] {
            assert!(library_hints(input).is_err());
        }
        let giant = format!(
            "\"libraryfolders\" {{{}}}",
            (0..65)
                .map(|i| format!("\"{i}\" \"D:/Games\""))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!(library_hints(&giant).is_err());
    }
    #[test]
    fn location_validation_rejects_hostile_or_profile_paths() {
        for path in [
            r"\\server\share",
            r"C:relative",
            r"\\?\C:\Steam",
            r"D:\Games\..\Windows",
            r"C:\Users\Other\Steam",
            r"D:\WindowsApps\Steam",
            r"D:\Games\CON",
            r"D:\Games\name.",
            r"C:\ProgramData\Steam",
            r"D:\Game~1",
            r"D:\Games\Sub:Name",
        ] {
            assert!(
                candidate(GameClient::Steam, path, Origin::SteamIndex).is_none(),
                "{path}"
            );
        }
        assert!(candidate(GameClient::EpicGames, r"D:\Other", Origin::Registry).is_none());
        assert_eq!(
            candidate(GameClient::Steam, "D:/SteamLibrary", Origin::Registry)
                .unwrap()
                .folder,
            r"D:\SteamLibrary\steamapps"
        );
        assert_eq!(
            candidate(
                GameClient::EpicGames,
                r"C:\ProgramData",
                Origin::KnownFolder
            )
            .unwrap()
            .folder,
            r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests"
        );
    }
    #[test]
    fn absent_and_unavailable_are_not_installation_proofs() {
        assert_eq!(
            status(&[], &[], GameClient::Steam),
            DiscoveryStatus::NotDetected
        );
        let issues = [DiscoveryIssue {
            client: GameClient::Steam,
            code: "registry_unavailable",
        }];
        assert_eq!(
            status(&[], &issues, GameClient::Steam),
            DiscoveryStatus::Unavailable
        );
        assert_eq!(
            status(&[], &issues, GameClient::EpicGames),
            DiscoveryStatus::NotDetected
        );
        let report = LibraryReport {
            games: vec![],
            diagnostics: vec![],
            clients: vec![],
            source: "D:\\Test\\steamapps".into(),
            complete: true,
            observed_unix_seconds: Some(123),
        };
        assert_eq!(
            status(&[report.clone()], &[], GameClient::Steam),
            DiscoveryStatus::NoGamesObserved
        );
        assert_eq!(
            status(&[report], &issues, GameClient::Steam),
            DiscoveryStatus::Partial
        );
    }
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "dfu037-fixture-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn dir(&self, name: &str) -> std::path::PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir(&path).unwrap();
            path
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn fixture_dir(path: &Path) -> cap_std::fs::Dir {
        cap_std::fs::Dir::open_ambient_dir(path, cap_std::ambient_authority()).unwrap()
    }
    #[test]
    fn bounded_discovery_reads_two_steam_libraries_and_epic_without_recursing() {
        let f = Fixture::new();
        let steam = f.dir("steam");
        let second = f.dir("secondary");
        let epic = f.dir("epic");
        let primary_manifest = r#""AppState" {"appid" "42" "name" "Fixture one" "installdir" "Jeu" "SizeOnDisk" "110" "LastOwner" "PRIVATE_FIXTURE_ONLY"}"#;
        std::fs::write(steam.join("appmanifest_42.acf"), primary_manifest).unwrap();
        std::fs::create_dir_all(steam.join("common/Jeu")).unwrap();
        let index = r#""libraryfolders" {"0" {"path" "C:\\Steam"} "1" {"path" "D:\\Second"} "2" "\\\\server\\share"}"#;
        std::fs::write(steam.join("libraryfolders.vdf"), index).unwrap();
        std::fs::write(
            second.join("appmanifest_43.acf"),
            r#""AppState" {"appid" "43" "name" "Fixture two" "installdir" "Second"}"#,
        )
        .unwrap();
        // Must never read this second-order index or attempt another root.
        std::fs::write(
            second.join("libraryfolders.vdf"),
            r#""libraryfolders" {"0" "Z:\\Never"}"#,
        )
        .unwrap();
        std::fs::write(epic.join("fixture.item"),r#"{"AppName":"fixture","DisplayName":"Epic fixture","InstallLocation":"Z:\\Never\\Opened","InstallSize":12}"#).unwrap();
        let queue = VecDeque::from([
            candidate(GameClient::Steam, r"C:\Steam", Origin::Registry).unwrap(),
            candidate(
                GameClient::EpicGames,
                r"C:\ProgramData",
                Origin::KnownFolder,
            )
            .unwrap(),
        ]);
        let mut opened = vec![];
        let result = discover_candidates(queue, vec![], |hint| {
            opened.push(hint.folder.clone());
            match hint.folder.as_str() {
                r"C:\Steam\steamapps" => Ok(fixture_dir(&steam)),
                r"D:\Second\steamapps" => Ok(fixture_dir(&second)),
                r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests" => Ok(fixture_dir(&epic)),
                unexpected => panic!("Unexpected path: {unexpected}"),
            }
        });
        assert_eq!(opened.len(), 3);
        assert_eq!(result.reports.len(), 3);
        assert_eq!(result.clients[0].status, DiscoveryStatus::Partial);
        assert_eq!(result.clients[1].status, DiscoveryStatus::Detected);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.code == "unsafe_location"));
        let games: Vec<_> = result
            .reports
            .iter()
            .flat_map(|report| report.games.iter())
            .collect();
        assert_eq!(games.len(), 3);
        assert_eq!(games[0].size_bytes, Some(110));
        assert!(games[0].installed);
        assert_eq!(games[1].client, GameClient::EpicGames);
        assert!(!games[1].installed);
        assert_eq!(games[2].size_bytes, None);
        assert!(games[2].provenance.contains("Index local"));
        assert!(games
            .iter()
            .all(|game| game.migration_plan.steps.is_empty()));
        assert_eq!(
            std::fs::read_to_string(steam.join("appmanifest_42.acf")).unwrap(),
            primary_manifest
        );
        assert_eq!(
            std::fs::read_to_string(steam.join("libraryfolders.vdf")).unwrap(),
            index
        );
        let wire = serde_json::to_string(&result).unwrap();
        assert!(!wire.contains("PRIVATE_FIXTURE_ONLY"));
        assert!(!wire.contains("server"));
        assert!(!super::super::steam_fields(primary_manifest)
            .unwrap()
            .contains_key("lastowner"));
    }
    #[test]
    fn hardlinked_index_and_unavailable_roots_do_not_expand_scope() {
        let f = Fixture::new();
        let steam = f.dir("steam");
        let external = f.0.join("external.vdf");
        std::fs::write(&external, r#""libraryfolders" {"0" "Z:\\Never"}"#).unwrap();
        std::fs::hard_link(&external, steam.join("libraryfolders.vdf")).unwrap();
        let queue = VecDeque::from([
            candidate(GameClient::Steam, r"C:\Steam", Origin::Registry).unwrap(),
            candidate(
                GameClient::EpicGames,
                r"C:\ProgramData",
                Origin::KnownFolder,
            )
            .unwrap(),
        ]);
        let result = discover_candidates(queue, vec![], |hint| match hint.client {
            GameClient::Steam => {
                assert_eq!(hint.folder, r"C:\Steam\steamapps");
                Ok(fixture_dir(&steam))
            }
            GameClient::EpicGames => Err(CandidateOpenError::Refused),
            _ => panic!("Unexpected client"),
        });
        assert_eq!(result.clients[0].status, DiscoveryStatus::Partial);
        assert_eq!(result.clients[1].status, DiscoveryStatus::Unavailable);
        assert!(result
            .issues
            .iter()
            .any(|i| i.code == "library_index_unavailable"));
        assert!(result.reports[0].games.is_empty());
    }
    #[test]
    fn candidate_cap_and_no_client_are_explicit() {
        let queue = (0..MAX_ROOTS + 1)
            .map(|i| {
                candidate(
                    GameClient::Steam,
                    &format!("D:\\Library{i}"),
                    Origin::KnownFolder,
                )
                .unwrap()
            })
            .collect();
        let mut opened = 0;
        let result = discover_candidates(queue, vec![], |_| {
            opened += 1;
            Err(CandidateOpenError::Missing)
        });
        assert_eq!(opened, MAX_ROOTS);
        assert_eq!(result.clients[0].status, DiscoveryStatus::Unavailable);
        assert!(result.issues.iter().any(|i| i.code == "library_limit"));
        assert_eq!(result.clients[1].status, DiscoveryStatus::NotDetected);
        let absent = discover_candidates(
            VecDeque::from([
                candidate(GameClient::Steam, r"C:\Steam", Origin::KnownFolder).unwrap(),
            ]),
            vec![],
            |_| Err(CandidateOpenError::Missing),
        );
        assert_eq!(absent.clients[0].status, DiscoveryStatus::NotDetected);
    }

    // Test only: use actual Win32 volume checks and P07 capability-root opener,
    // with injected, synthetic hints. No registry or known-folder access.
    #[cfg(windows)]
    #[test]
    #[ignore = "requires dedicated GitHub-hosted Windows fixture"]
    fn hosted_ntfs_discovery_fixture() {
        use std::{fs, path::PathBuf};
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        assert_eq!(std::env::var("RUNNER_OS").as_deref(), Ok("Windows"));
        assert_eq!(
            std::env::var("RUNNER_ENVIRONMENT").as_deref(),
            Ok("github-hosted")
        );
        assert_eq!(
            std::env::var("DFU037_FIXTURE").as_deref(),
            Ok("hosted-native-v1")
        );
        // Use the disposable checkout only, not TEMP (which may be in Users or
        // have a DOS-short-name alias) and never an installed client folder.
        let checkout = PathBuf::from(std::env::var_os("GITHUB_WORKSPACE").unwrap());
        let canonical = fs::canonicalize(checkout).unwrap();
        let path = canonical.to_str().unwrap();
        let path = path.strip_prefix(r"\\?\").unwrap_or(path);
        assert!(candidate(GameClient::Steam, path, Origin::Registry).is_some());
        let root = PathBuf::from(path).join(format!("dfu037-fixture-{}", std::process::id()));
        fs::create_dir(&root).expect("fresh isolated fixture directory required");
        let fixture = Fixture(root);
        let primary = fixture.dir("primary");
        let other = fixture.dir("secondary");
        let epic = fixture.dir("epic-fixture");
        let index = primary.join("steamapps/libraryfolders.vdf");
        let steam = primary.join("steamapps");
        let steam2 = other.join("steamapps");
        let epic_manifests = epic.join("Epic/EpicGamesLauncher/Data/Manifests");
        fs::create_dir_all(steam.join("common/FixtureOne")).unwrap();
        fs::create_dir_all(&steam2).unwrap();
        fs::create_dir_all(&epic_manifests).unwrap();
        let first = r#""AppState" {"appid" "42" "name" "Steam fixture" "installdir" "FixtureOne" "SizeOnDisk" "6500" "LastOwner" "DO_NOT_RETURN_SYNTHETIC_OWNER"}"#;
        let second =
            r#""AppState" {"appid" "43" "name" "Secondary fixture" "installdir" "FixtureTwo"}"#;
        let bad = r#""AppState" {"appid" "44" "name" "Hostile" "installdir" "../escape"}"#;
        let index_content = format!(
            r#""libraryfolders" {{"0" "{}" "1" "{}" "2" "C:\\Users\\Other\\Never"}}"#,
            primary.to_str().unwrap().replace('\\', "\\\\"),
            other.to_str().unwrap().replace('\\', "\\\\")
        );
        let epic_content = r#"{"AppName":"fixture","DisplayName":"Epic fixture","InstallLocation":"Z:\\Fake\\NeverOpened","InstallSize":12}"#;
        let files = [
            (steam.join("appmanifest_42.acf"), first),
            (steam2.join("appmanifest_43.acf"), second),
            (steam2.join("appmanifest_44.acf"), bad),
            (
                steam2.join("libraryfolders.vdf"),
                r#""libraryfolders" {"0" "Z:\\Never"}"#,
            ),
            (index.clone(), index_content.as_str()),
            (epic_manifests.join("fixture.item"), epic_content),
            (
                steam.join("common/FixtureOne/untouched.txt"),
                "synthetic payload",
            ),
            (
                fixture.0.join("external.item"),
                r#"{"AppName":"private","DisplayName":"Never read","InstallLocation":"Z:\\Fake","InstallSize":99}"#,
            ),
        ];
        for (file, content) in &files {
            fs::write(file, content).unwrap();
        }
        fs::hard_link(&files[7].0, epic_manifests.join("linked.item")).unwrap();
        let roots = VecDeque::from([
            candidate(
                GameClient::Steam,
                primary.to_str().unwrap(),
                Origin::Registry,
            )
            .unwrap(),
            candidate(
                GameClient::EpicGames,
                epic.to_str().unwrap(),
                Origin::KnownFolder,
            )
            .unwrap(),
        ]);
        let mut opened = Vec::new();
        let mut real_open = |hint: &Candidate| {
            opened.push(hint.folder.clone());
            super::super::open_library_root_detailed(Path::new(&hint.folder), hint.client).map_err(
                |error| match error {
                    super::super::LibraryOpenError::Missing => CandidateOpenError::Missing,
                    super::super::LibraryOpenError::Refused(_) => CandidateOpenError::Refused,
                },
            )
        };
        let report = discover_candidates(roots, vec![], &mut real_open);
        assert_eq!(opened.len(), 3); // no traversal or second-order index
        assert_eq!(report.reports.len(), 3);
        assert_eq!(report.clients[0].status, DiscoveryStatus::Partial);
        assert_eq!(report.clients[1].status, DiscoveryStatus::Partial);
        assert!(report
            .issues
            .iter()
            .any(|issue| issue.code == "unsafe_location"));
        let rows: Vec<_> = report.reports.iter().flat_map(|r| r.games.iter()).collect();
        assert_eq!(rows.len(), 3);
        let known = rows.iter().find(|r| r.id == "steam:42").unwrap();
        assert_eq!(known.title, "Steam fixture");
        assert_eq!(known.size_bytes, Some(6500));
        assert!(known.installed);
        assert_eq!(
            known.installation_path.as_deref(),
            Some(steam.join("common").join("FixtureOne").to_str().unwrap())
        );
        assert!(known.provenance.contains("Registre local Steam"));
        let unknown = rows.iter().find(|r| r.id == "steam:43").unwrap();
        assert_eq!(unknown.size_bytes, None);
        assert!(!unknown.installed);
        assert!(unknown.provenance.contains("Index local"));
        let declared = rows.iter().find(|r| r.id == "epic:fixture").unwrap();
        assert_eq!(declared.size_bytes, Some(12));
        assert_eq!(
            declared.installation_path.as_deref(),
            Some(r"Z:\Fake\NeverOpened")
        );
        assert!(!declared.installed);
        assert!(rows.iter().all(|r| r.migration_plan.steps.is_empty()));
        let wire = serde_json::to_string(&report).unwrap();
        assert!(!wire.contains("DO_NOT_RETURN_SYNTHETIC_OWNER"));
        assert!(!wire.contains("Never read"));
        assert!(!wire.contains("../escape"));
        // Native no-client result: missing ordinary fixture directory only.
        let absent = fixture.0.join("absent");
        let absent = VecDeque::from([candidate(
            GameClient::Steam,
            absent.to_str().unwrap(),
            Origin::KnownFolder,
        )
        .unwrap()]);
        let missing = discover_candidates(absent, vec![], |hint| {
            super::super::open_library_root_detailed(Path::new(&hint.folder), hint.client).map_err(
                |error| match error {
                    super::super::LibraryOpenError::Missing => CandidateOpenError::Missing,
                    super::super::LibraryOpenError::Refused(_) => CandidateOpenError::Refused,
                },
            )
        });
        assert!(missing.reports.is_empty());
        assert!(missing
            .clients
            .iter()
            .all(|c| c.status == DiscoveryStatus::NotDetected));
        for (file, content) in &files {
            assert_eq!(fs::read_to_string(file).unwrap(), *content);
        }
        assert_eq!(
            fs::read_to_string(epic_manifests.join("linked.item")).unwrap(),
            files[7].1
        );
        println!("DFU037_NATIVE_NTFS_OK: three fixture rows, native opener, hostile manifest/link refusal, missing client and untouched content");
    }
}
