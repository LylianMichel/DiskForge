//! Read-only, bounded inspection of explicitly selected client manifest folders.
//! No file paths from the renderer, no recursion, no launch or move.
//! Automatic discovery is a separate, explicitly requested read-only adapter.
use crate::directory_classification::{
    classify_directory, DirectoryCheck, DirectoryEvidence, EvidenceState,
};
use crate::migration_policy::{
    propose_client_migration, InstallationEvidence, MigrationClient, MigrationEvidence,
    ProtectionAssessment, SourceAssessment,
};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_MANIFEST: u64 = 256 * 1024;
const MAX_TOTAL: u64 = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_GAMES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameClient {
    Steam,
    EpicGames,
    BattleNet,
    Xbox,
    Riot,
    Unknown,
}
impl GameClient {
    pub fn folder(self) -> Result<&'static str, String> {
        match self {
            Self::Steam => Ok("steamapps"),
            Self::EpicGames => Ok("Manifests"),
            _ => Err("Adaptateur non disponible : seul Steam et Epic sont pris en charge.".into()),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameEntry {
    pub id: String,
    pub title: String,
    pub client: GameClient,
    pub installation_path: Option<String>,
    /// Manifest-declared size, not actual bytes scanned.
    pub size_bytes: Option<u64>,
    pub provenance: String,
    /// A contained ordinary directory was observed. False = not verified, not necessarily absent.
    pub installed: bool,
    /// Informational only: produced by native policy, never a migration command.
    pub migration_plan: GameMigrationPlan,
    /// Read-only classification of manifest evidence, never authority to move.
    pub directory_classification: GameDirectoryClassification,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameDirectoryClassification {
    pub code: &'static str,
    pub explanation: &'static str,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameMigrationPlan {
    pub decision: &'static str,
    pub explanation: &'static str,
    pub support_url: Option<&'static str>,
    pub steps: &'static [&'static str],
}

/// The detector corroborates local manifest fields, not file ownership,
/// write permissions, absence of DRM or the safety of a future destination.
/// Do not promote unknown evidence into an approval or accept it from React.
fn migration_plan_from_detection(client: GameClient, installed: bool) -> GameMigrationPlan {
    let policy_client = match client {
        GameClient::Steam => MigrationClient::Steam,
        GameClient::EpicGames => MigrationClient::EpicGames,
        GameClient::BattleNet => MigrationClient::BattleNet,
        GameClient::Xbox => MigrationClient::Xbox,
        GameClient::Riot => MigrationClient::Riot,
        GameClient::Unknown => MigrationClient::Unknown,
    };
    let installation = if client == GameClient::Steam && installed {
        InstallationEvidence::VerifiedClientManifest
    } else {
        InstallationEvidence::Unknown
    };
    // These are intentionally Unknown: #30 checks Steam folder presence
    // but deliberately does not collect migration rights or protection.
    let plan = propose_client_migration(MigrationEvidence {
        client: policy_client,
        installation,
        source: SourceAssessment::Unknown,
        protection: ProtectionAssessment::Unknown,
    });
    GameMigrationPlan {
        decision: plan.decision.code(),
        explanation: plan.decision.explanation(),
        support_url: plan.support_url,
        steps: plan.steps,
    }
}
/// Invoked only for the rows returned by the native manifest parsers.
/// A client manifest is positive evidence of client management, not proof of
/// a working installation, protection status, registry absence or move rights.
fn classification_from_detection(
    client: GameClient,
    manifest_corroborated: bool,
) -> GameDirectoryClassification {
    let managed_by_client = match (client, manifest_corroborated) {
        (GameClient::Steam | GameClient::EpicGames, true) => EvidenceState::Present,
        _ => EvidenceState::Unknown,
    };
    let label = classify_directory(DirectoryEvidence {
        directory: DirectoryCheck::Unknown,
        managed_by_client,
        registered_application: EvidenceState::Unknown,
        protection: EvidenceState::Unknown,
    });
    GameDirectoryClassification {
        code: label.code(),
        explanation: label.explanation(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub client: GameClient,
    pub manifest: Option<String>,
    pub message: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct LibraryReport {
    pub games: Vec<GameEntry>,
    pub diagnostics: Vec<Diagnostic>,
    pub clients: Vec<GameClient>,
    pub source: String,
    pub complete: bool,
    /// Native observation time after bounded manifest inspection; unavailable on clock failure.
    pub observed_unix_seconds: Option<u64>,
}
impl LibraryReport {
    fn notice(&mut self, client: GameClient, manifest: Option<String>, message: &str) {
        self.complete = false;
        if self.diagnostics.len() < 128 {
            self.diagnostics.push(Diagnostic {
                client,
                manifest,
                message: message.into(),
            });
        }
    }
}
fn nice_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.encode_utf16().count() <= max
        && !s.chars().any(crate::path_policy::control_or_bidi)
}
fn safe_component(s: &str) -> bool {
    if !nice_text(s, 255)
        || s == "."
        || s == ".."
        || s.ends_with(['.', ' '])
        || s.chars().any(|c| "<>:\"/\\|?*~".contains(c))
    {
        return false;
    }
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !(stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            suffix.chars().count() == 1
                && suffix
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
        }))
}
fn ordinary(meta: &Metadata) -> bool {
    if meta.is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        if crate::path_policy::forbidden_content_attributes(meta.file_attributes()) {
            return false;
        }
    }
    true
}
fn child_dir(dir: &Dir, name: &str) -> io::Result<Dir> {
    if !safe_component(name) {
        return Err(io::Error::other("nom invalide"));
    }
    let meta = dir.symlink_metadata(name)?;
    if !ordinary(&meta) || !meta.is_dir() {
        return Err(io::Error::other("dossier non ordinaire"));
    }
    let child = dir.open_dir_nofollow(name)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let meta = child.try_clone()?.into_std_file().metadata()?;
        if crate::path_policy::forbidden_content_attributes(meta.file_attributes()) {
            return Err(io::Error::other("attribut interdit"));
        }
    }
    Ok(child)
}
fn open_manifest(dir: &Dir, name: &str) -> io::Result<File> {
    if !safe_component(name) {
        return Err(io::Error::other("nom invalide"));
    }
    let metadata = dir.symlink_metadata(name)?;
    if !metadata.is_file() || !ordinary(&metadata) || metadata.len() > MAX_MANIFEST {
        return Err(io::Error::other(
            "manifeste non ordinaire ou trop volumineux",
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let file = dir.open_with(name, &options)?;
    let native = file.try_clone()?.into_std().metadata()?;
    if !native.is_file() || native.len() != metadata.len() || native.len() > MAX_MANIFEST {
        return Err(io::Error::other("manifeste modifié"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        if crate::path_policy::forbidden_content_attributes(native.file_attributes()) {
            return Err(io::Error::other("attribut interdit"));
        }
        let mut info = BY_HANDLE_FILE_INFORMATION::default(); // SAFETY: valid borrowed file handle and writable initialized struct.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
        {
            return Err(io::Error::other("lien physique ou identité inconnue"));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if native.nlink() != 1 {
            return Err(io::Error::other("lien physique refusé"));
        }
    }
    Ok(file)
}
fn read_manifest(dir: &Dir, name: &str, budget: &mut u64) -> io::Result<String> {
    let file = open_manifest(dir, name)?;
    let limit = MAX_MANIFEST.min(*budget);
    let len = file.metadata()?.len();
    if len > limit {
        return Err(io::Error::other("limite de lecture atteinte"));
    }
    let mut bytes = Vec::new();
    let result = file.take(limit + 1).read_to_end(&mut bytes);
    *budget = budget.saturating_sub(bytes.len() as u64);
    result?;
    if bytes.len() as u64 != len || bytes.len() as u64 > limit {
        return Err(io::Error::other("manifeste modifié ou trop volumineux"));
    }
    let data = String::from_utf8(bytes).map_err(|_| io::Error::other("encodage non UTF-8"))?;
    Ok(data.trim_start_matches('\u{feff}').to_owned())
}
#[derive(Debug, PartialEq)]
enum Token {
    Open,
    Close,
    String(String),
}
fn vdf_tokens(text: &str) -> Result<Vec<Token>, &'static str> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                while chars.next().is_some_and(|c| c != '\n') {}
            }
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            '"' => {
                let mut s = String::new();
                loop {
                    match chars.next().ok_or("chaîne VDF incomplète")? {
                        '"' => break,
                        '\\' => {
                            let e = chars.next().ok_or("échappement VDF incomplet")?;
                            if !matches!(e, '\\' | '"') {
                                s.push('\\');
                            }
                            s.push(e);
                        }
                        c => s.push(c),
                    }
                }
                tokens.push(Token::String(s));
            }
            _ => return Err("syntaxe VDF non reconnue"),
        }
    }
    Ok(tokens)
}
fn skip_vdf_object(tokens: &[Token], i: &mut usize) -> Result<(), &'static str> {
    let mut depth = 1;
    while let Some(token) = tokens.get(*i) {
        *i += 1;
        match token {
            Token::Open => {
                depth += 1;
                if depth > 32 {
                    return Err("VDF trop imbriqué");
                }
            }
            Token::Close => {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            }
            _ => {}
        }
    }
    Err("objet VDF incomplet")
}
fn steam_fields(text: &str) -> Result<BTreeMap<String, String>, &'static str> {
    let tokens = vdf_tokens(text)?;
    if !matches!(tokens.first(),Some(Token::String(s)) if s.eq_ignore_ascii_case("AppState"))
        || tokens.get(1) != Some(&Token::Open)
    {
        return Err("AppState Steam absent");
    }
    let mut i = 2;
    let mut fields = BTreeMap::new();
    let mut keys = BTreeSet::new();
    while let Some(token) = tokens.get(i) {
        i += 1;
        match token {
            Token::Close => {
                return if i == tokens.len() {
                    Ok(fields)
                } else {
                    Err("données supplémentaires")
                };
            }
            Token::String(k) => {
                if !keys.insert(k.to_ascii_lowercase()) {
                    return Err("clé VDF dupliquée");
                }
                let value = tokens.get(i).ok_or("valeur manquante")?;
                i += 1;
                match value {
                    Token::String(v) => {
                        let key = k.to_ascii_lowercase();
                        if matches!(key.as_str(), "appid" | "name" | "installdir" | "sizeondisk") {
                            fields.insert(key, v.clone());
                        }
                    }
                    Token::Open => skip_vdf_object(&tokens, &mut i)?,
                    Token::Close => return Err("valeur VDF invalide"),
                }
            }
            Token::Open => return Err("clé VDF absente"),
        }
    }
    Err("objet AppState incomplet")
}
fn steam_id(name: &str) -> Option<&str> {
    let id = name.strip_prefix("appmanifest_")?.strip_suffix(".acf")?;
    if id.is_empty()
        || id.len() > 10
        || !id.bytes().all(|b| b.is_ascii_digit())
        || id
            .parse::<u32>()
            .ok()
            .is_none_or(|v| v == 0 || v.to_string() != id)
    {
        None
    } else {
        Some(id)
    }
}
fn parse_steam(root: &Path, dir: &Dir, name: &str, text: &str) -> Result<GameEntry, &'static str> {
    let fields = steam_fields(text)?;
    let id = steam_id(name).ok_or("nom de manifeste Steam invalide")?;
    let value = |name| {
        fields
            .get(name)
            .map(String::as_str)
            .ok_or("champ Steam absent")
    };
    if value("appid")? != id {
        return Err("AppID incompatible avec le nom du manifeste");
    }
    let title = value("name")?;
    let folder = value("installdir")?;
    if !nice_text(title, 256) || !safe_component(folder) {
        return Err("titre ou dossier Steam invalide");
    }
    let size_bytes = fields
        .get("sizeondisk")
        .and_then(|v| v.parse().ok())
        .and_then(crate::js_number);
    let path = root.join("common").join(folder);
    let installed = child_dir(dir, "common")
        .and_then(|common| child_dir(&common, folder))
        .is_ok();
    Ok(GameEntry {
        id: format!("steam:{id}"),
        title: title.into(),
        client: GameClient::Steam,
        installation_path: path.to_str().map(str::to_owned),
        size_bytes,
        provenance: format!("Steam • {name}"),
        installed,
        migration_plan: migration_plan_from_detection(GameClient::Steam, installed),
        directory_classification: classification_from_detection(GameClient::Steam, true),
    })
}
/// A manifest's external installation path is data only: never follow or open it.
fn declared_windows_path(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    if bytes.len() < 4
        || bytes.len() > 1024
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || !matches!(bytes[2], b'\\' | b'/')
    {
        return None;
    }
    let rest = value.get(3..)?.trim_end_matches(['\\', '/']);
    if rest.is_empty() || !rest.split(['\\', '/']).all(safe_component) {
        return None;
    }
    Some(value.to_owned())
}
#[derive(Deserialize)]
struct EpicManifest {
    #[serde(rename = "AppName")]
    app_name: String,
    #[serde(rename = "DisplayName")]
    display_name: String,
    #[serde(rename = "InstallLocation")]
    location: String,
    #[serde(rename = "InstallSize", default)]
    size: Option<serde_json::Value>,
}
fn parse_epic(name: &str, text: &str) -> Result<GameEntry, &'static str> {
    let m: EpicManifest = serde_json::from_str(text).map_err(|_| "manifeste Epic JSON invalide")?;
    if !nice_text(&m.display_name, 256) || !safe_component(&m.app_name) {
        return Err("identifiant ou titre Epic invalide");
    }
    let location = declared_windows_path(&m.location).ok_or("chemin Epic déclaré invalide")?;
    Ok(GameEntry {
        id: format!("epic:{}", m.app_name),
        title: m.display_name,
        client: GameClient::EpicGames,
        installation_path: Some(location),
        size_bytes: m.size.and_then(|v| v.as_u64()).and_then(crate::js_number),
        provenance: format!("Epic Games • {name}"),
        installed: false,
        migration_plan: migration_plan_from_detection(GameClient::EpicGames, false),
        directory_classification: classification_from_detection(GameClient::EpicGames, true),
    })
}
fn inspect(dir: &Dir, root: &Path, client: GameClient) -> Result<LibraryReport, String> {
    client.folder()?;
    let source = root.to_str().ok_or("Chemin Unicode requis.")?.to_owned();
    let mut report = LibraryReport {
        games: vec![],
        diagnostics: vec![],
        clients: vec![],
        source,
        complete: true,
        observed_unix_seconds: None,
    };
    let mut budget = MAX_TOTAL;
    let mut ids = BTreeSet::new();
    for (count, entry) in dir
        .entries()
        .map_err(|_| "Dossier inaccessible.")?
        .enumerate()
    {
        if count >= MAX_ENTRIES || report.games.len() >= MAX_GAMES || budget == 0 {
            report.notice(
                client,
                None,
                "Limite d’inventaire atteinte : résultats partiels.",
            );
            break;
        }
        let entry = match entry {
            Ok(v) => v,
            Err(_) => {
                report.notice(client, None, "Entrée inaccessible.");
                continue;
            }
        };
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let matches = match client {
            GameClient::Steam => steam_id(name).is_some(),
            GameClient::EpicGames => name.ends_with(".item") && safe_component(name),
            _ => false,
        };
        if !matches {
            continue;
        }
        // Only report the client when a recognizable local manifest was actually parsed.
        let text = match read_manifest(dir, name, &mut budget) {
            Ok(v) => v,
            Err(_) => {
                report.notice(
                    client,
                    Some(name.into()),
                    "Manifeste illisible, non ordinaire ou hors limites.",
                );
                continue;
            }
        };
        let parsed = match client {
            GameClient::Steam => parse_steam(root, dir, name, &text),
            GameClient::EpicGames => parse_epic(name, &text),
            _ => unreachable!(),
        };
        match parsed {
            Ok(game) if ids.insert(game.id.clone()) => {
                if !report.clients.contains(&client) {
                    report.clients.push(client);
                }
                report.games.push(game);
            }
            Ok(_) => report.notice(
                client,
                Some(name.into()),
                "Identifiant de jeu dupliqué : entrée non ajoutée.",
            ),
            Err(message) => report.notice(client, Some(name.into()), message),
        }
    }
    report.games.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    report.observed_unix_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|duration| crate::js_number(duration.as_secs()));
    Ok(report)
}

/// The ordinary scanner keeps all protected roots excluded. This adapter may open
/// just the selected Steam metadata directory or the exact Epic manifest folder
/// under ProgramData, without enumerating any intervening directory.
#[cfg(windows)]
enum LibraryOpenError {
    Missing,
    Refused(String),
}
#[cfg(windows)]
fn open_library_root_detailed(path: &Path, client: GameClient) -> Result<Dir, LibraryOpenError> {
    use cap_std::ambient_authority;
    use std::path::{Component, Prefix};
    crate::volume::validate_local_folder(path).map_err(LibraryOpenError::Refused)?;
    let mut base = PathBuf::new();
    let mut names = vec![];
    for part in path.components() {
        match part {
            Component::Prefix(prefix)
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) =>
            {
                base.push(prefix.as_os_str())
            }
            Component::RootDir => base.push(part.as_os_str()),
            Component::Normal(name) => {
                let name = name
                    .to_str()
                    .ok_or_else(|| LibraryOpenError::Refused("Nom non Unicode.".into()))?;
                if !safe_component(name) {
                    return Err(LibraryOpenError::Refused(
                        "Composant de chemin refusé.".into(),
                    ));
                }
                names.push(name);
            }
            _ => {
                return Err(LibraryOpenError::Refused(
                    "Chemin non local ou ambigu.".into(),
                ))
            }
        }
    }
    if !path.is_absolute()
        || names.is_empty()
        || names.len() > 128
        || !names
            .last()
            .is_some_and(|n| n.eq_ignore_ascii_case(client.folder().unwrap_or("")))
    {
        return Err(LibraryOpenError::Refused(
            "Choisissez le dossier de manifestes du client.".into(),
        ));
    }
    let lower: Vec<_> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let first = lower[0].as_str();
    if matches!(first, "program files" | "program files (x86)") {
        if client != GameClient::Steam
            || lower.len() != 3
            || lower[1] != "steam"
            || lower[2] != "steamapps"
        {
            return Err(LibraryOpenError::Refused(
                "Dossier système refusé (sauf métadonnées Steam explicites).".into(),
            ));
        }
    } else if first == "programdata" {
        if client != GameClient::EpicGames
            || lower
                != [
                    "programdata",
                    "epic",
                    "epicgameslauncher",
                    "data",
                    "manifests",
                ]
        {
            return Err(LibraryOpenError::Refused(
                "Dossier système refusé (sauf manifests Epic explicites).".into(),
            ));
        }
    } else if matches!(
        first,
        "windows" | "$recycle.bin" | "system volume information" | "recovery" | "perflogs"
    ) {
        return Err(LibraryOpenError::Refused("Dossier système refusé.".into()));
    }
    let mut dir = Dir::open_ambient_dir(base, ambient_authority())
        .map_err(|_| LibraryOpenError::Refused("Volume inaccessible.".into()))?;
    for name in names {
        dir = child_dir(&dir, name).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                LibraryOpenError::Missing
            } else {
                LibraryOpenError::Refused("Dossier inaccessible, lien ou attribut interdit.".into())
            }
        })?;
    }
    Ok(dir)
}
#[cfg(windows)]
fn open_library_root(path: &Path, client: GameClient) -> Result<Dir, String> {
    open_library_root_detailed(path, client).map_err(|e| match e {
        LibraryOpenError::Missing => "Dossier de manifestes introuvable.".into(),
        LibraryOpenError::Refused(message) => message,
    })
}
pub mod discovery;

/// Native dialog must supply path; never expose this parameter through the renderer.
pub fn inspect_selected_library(
    path: PathBuf,
    client: GameClient,
) -> Result<LibraryReport, String> {
    client.folder()?;
    #[cfg(windows)]
    {
        let dir = open_library_root(&path, client)?;
        inspect(&dir, &path, client)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Inventaire natif des jeux réservé à Windows.".into())
    }
}

#[cfg(test)]
mod tests;

// DFU-028: optional inventory projection; no IPC is registered for this module.
pub mod ultimate_inventory;
