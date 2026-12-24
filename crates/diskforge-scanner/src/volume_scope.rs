//! Strict scope for a separate, explicitly authorized local-volume metadata scan.
use cap_fs_ext::MetadataExt;
use cap_std::fs::{Dir, Metadata};
use std::path::{Component, Path, PathBuf};
pub type DirectoryIdentity = (u64, u64);
pub fn directory_identity(dir: &Dir) -> Option<DirectoryIdentity> {
    let m = dir.dir_metadata().ok()?;
    m.is_dir().then(|| (m.dev(), m.ino()))
}
/// Constructed from the current process user's token and verified native handles.
#[derive(Clone, Debug)]
pub struct OwnProfile {
    pub name: String,
    pub users_identity: DirectoryIdentity,
    pub profile_identity: DirectoryIdentity,
}
#[derive(Clone, Debug)]
pub struct VolumeScope {
    root: PathBuf,
    root_identity: DirectoryIdentity,
    profile: Option<OwnProfile>,
}
impl VolumeScope {
    pub fn new(
        root: PathBuf,
        root_identity: DirectoryIdentity,
        profile: Option<OwnProfile>,
    ) -> Self {
        Self {
            root,
            root_identity,
            profile,
        }
    }
    fn parts<'a>(&self, path: &'a Path) -> Option<Vec<&'a str>> {
        path.strip_prefix(&self.root)
            .ok()?
            .components()
            .map(|c| match c {
                Component::Normal(n) => n.to_str(),
                _ => None,
            })
            .collect()
    }
    pub fn permits_path(&self, path: &Path) -> bool {
        let Some(parts) = self.parts(path) else {
            return false;
        };
        if parts.is_empty() {
            return true;
        }
        if parts.iter().any(|name| !ordinary_name(name)) {
            return false;
        }
        if parts[0].eq_ignore_ascii_case("users") {
            let Some(profile) = &self.profile else {
                return false;
            };
            if parts.len() >= 2 && !parts[1].eq_ignore_ascii_case(&profile.name) {
                return false;
            }
            if parts.len() >= 3 && !personal_folder(parts[2]) {
                return false;
            }
        }
        true
    }
    pub fn permits_metadata(&self, path: &Path, meta: &Metadata) -> bool {
        if !self.permits_path(path) || meta.is_symlink() || !(meta.is_file() || meta.is_dir()) {
            return false;
        }
        #[cfg(windows)]
        {
            use cap_fs_ext::OsMetadataExt;
            if !ordinary_attributes(meta.file_attributes()) {
                return false;
            }
        }
        let Some(parts) = self.parts(path) else {
            return false;
        };
        if parts
            .first()
            .is_some_and(|p| p.eq_ignore_ascii_case("users"))
            && parts.len() <= 3
            && !meta.is_dir()
        {
            return false;
        }
        true
    }
    pub fn permits_directory(&self, path: &Path, dir: &Dir) -> bool {
        let Some(parts) = self.parts(path) else {
            return false;
        };
        if !self.permits_path(path) {
            return false;
        }
        let Some(id) = directory_identity(dir) else {
            return false;
        };
        if id.0 != self.root_identity.0 {
            return false;
        }
        if parts.is_empty() {
            return id == self.root_identity;
        }
        let Ok(meta) = dir.dir_metadata() else {
            return false;
        };
        if !self.permits_metadata(path, &meta) {
            return false;
        }
        if parts[0].eq_ignore_ascii_case("users") {
            let Some(profile) = &self.profile else {
                return false;
            };
            if parts.len() == 1 && id != profile.users_identity {
                return false;
            }
            if parts.len() == 2 && id != profile.profile_identity {
                return false;
            }
        }
        true
    }
}
fn personal_folder(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "desktop"
            | "documents"
            | "downloads"
            | "pictures"
            | "music"
            | "videos"
            | "saved games"
            | "bureau"
            | "téléchargements"
            | "images"
            | "musique"
            | "vidéos"
    )
}
/// Conservative recognized secrets and system names; never reads contents.
pub fn ordinary_name(name: &str) -> bool {
    if name.is_empty()||name.starts_with(['.','$'])||name.ends_with(['.',' '])||name.encode_utf16().count()>255||name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'<'|'>'|'"'|'|'|'?'|'*'|'~'|'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')){return false;}
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("ntuser.")
        || lower.starts_with("dumpstack.log")
        || lower.starts_with("windows.")
        || lower.starts_with("id_rsa")
        || lower.starts_with("id_ed25519")
        || [".pem", ".key", ".pfx", ".p12", ".kdbx", ".env"]
            .iter()
            .any(|e| lower.ends_with(e))
    {
        return false;
    }
    let stem = lower.split('.').next().unwrap_or("").trim_end_matches(' ');
    if matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || ["com", "lpt"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|n| {
                matches!(
                    n,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
    {
        return false;
    }
    !matches!(
        lower.as_str(),
        "windows"
            | "winnt"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "system volume information"
            | "recovery"
            | "perflogs"
            | "documents and settings"
            | "boot"
            | "bootmgr"
            | "efi"
            | "pagefile.sys"
            | "swapfile.sys"
            | "hiberfil.sys"
            | "config.msi"
            | "msocache"
            | "windowsapps"
            | "wpsystem"
            | "filehistory"
            | "appdata"
            | "credentials"
            | "credential"
            | "vault"
            | "cookies"
            | "secrets"
            | "system32"
            | "ntds"
            | "sysvol"
            | "local settings"
    )
}
#[cfg(any(windows, test))]
pub fn ordinary_attributes(attributes: u32) -> bool {
    attributes & (0x2 | 0x4 | 0x400 | 0x1000 | 0x4000 | 0x40000 | 0x400000) == 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denied_names_and_attributes_are_not_metadata_targets() {
        for n in [
            "Windows",
            "WINDOWS.old",
            "AppData",
            "pagefile.sys",
            "NTUSER.DAT",
            ".ssh",
            "secret.pem",
            "$Recycle.Bin",
            "PROGRA~1",
            "abc\u{202e}txt",
            "Program Files (x86)",
        ] {
            assert!(!ordinary_name(n), "{n}");
        }
        assert!(ordinary_name("Mes œuvres"));
        for a in [0x2, 0x4, 0x400, 0x1000, 0x4000, 0x40000, 0x400000] {
            assert!(!ordinary_attributes(a));
        }
        assert!(ordinary_attributes(0x20));
    }
    #[test]
    fn only_proved_profile_personal_folders_are_allowed() {
        let root = PathBuf::from("fixture");
        let p = OwnProfile {
            name: "Synthetic".into(),
            users_identity: (1, 2),
            profile_identity: (1, 3),
        };
        let scope = VolumeScope::new(root.clone(), (1, 1), Some(p));
        for n in [
            "Users",
            "Users/Synthetic",
            "Users/Synthetic/Documents",
            "Users/Synthetic/Downloads/asset.txt",
            "Project/data.txt",
        ] {
            assert!(scope.permits_path(&root.join(n)), "{n}");
        }
        for n in [
            "Users/Other",
            "Users/Public/Documents",
            "Users/Synthetic/AppData",
            "Users/Synthetic/Custom",
            "Users/Synthetic/Downloads/.env",
            "Windows/file.txt",
        ] {
            assert!(!scope.permits_path(&root.join(n)), "{n}");
        }
        assert!(!VolumeScope::new(root.clone(), (1, 1), None).permits_path(&root.join("Users")));
    }
}
