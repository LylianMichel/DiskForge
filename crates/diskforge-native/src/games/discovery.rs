//! Explicit, bounded Windows discovery of Steam and Epic manifest folders.
//! No filesystem path from the renderer, background job, recursion or migration.
use super::{GameClient, LibraryReport, Token};
use serde::Serialize;

const MAX_ROOTS: usize = 16;
const MAX_HINTS: usize = 64;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    KnownFolder,
    Registry,
    SteamIndex,
}
impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::KnownFolder => "Dossier Windows attendu",
            Self::Registry => "Registre local Steam",
            Self::SteamIndex => "Index local des bibliothèques Steam",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    client: GameClient,
    folder: String,
    origin: Origin,
}

/// Additional automatic-discovery restrictions beyond P07. Arbitrary user
/// profiles, WindowsApps, network/device paths, aliases and system directories
/// remain opt-in manual picker cases, never automatic sources.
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

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        collections::{BTreeMap, BTreeSet, VecDeque},
        io::ErrorKind,
        path::Path,
        ptr::null_mut,
    };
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

    fn note(issues: &mut Vec<DiscoveryIssue>, client: GameClient, code: &'static str) {
        if issues.len() < 128
            && !issues
                .iter()
                .any(|issue| issue.client == client && issue.code == code)
        {
            issues.push(DiscoveryIssue { client, code });
        }
    }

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
        let mut reports = Vec::new();
        let mut seen = BTreeSet::new();
        let mut id_locations = BTreeMap::new();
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
            let dir = match super::super::open_library_root_detailed(path, hint.client) {
                Ok(dir) => dir,
                Err(super::super::LibraryOpenError::Missing)
                    if hint.origin == Origin::KnownFolder =>
                {
                    continue
                }
                Err(_) => {
                    note(&mut issues, hint.client, "library_unavailable");
                    continue;
                }
            };
            // Only initial Steam candidates may list additional libraries.
            // VDF-derived roots do not spawn further discovery (no recursion).
            if hint.client == GameClient::Steam && hint.origin != Origin::SteamIndex {
                let mut budget = super::super::MAX_MANIFEST;
                match super::super::read_manifest(&dir, "libraryfolders.vdf", &mut budget) {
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
            match super::super::inspect(&dir, path, hint.client) {
                Ok(mut report) => {
                    for game in &mut report.games {
                        game.provenance = format!("{} • {}", hint.origin.label(), game.provenance);
                        // Different library observations for the same ID are not
                        // silently collapsed or proof of two installations.
                        if id_locations
                            .insert(
                                (game.client, game.id.to_ascii_lowercase()),
                                game.installation_path.clone(),
                            )
                            .is_some()
                        {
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
}
