//! P11-011: read-only catalog scoped to one explicitly selected directory.
//! Identifiers correlate bounded observations; they are not filesystem authority.
//! Read-only catalog; no file-content open. Re-selection creates a new catalog.
#[cfg(windows)]
use crate::path_policy::forbidden_content_attributes;
use crate::path_policy::{conservative_subfolder_syntax, unsafe_confirmation_char};
use cap_fs_ext::DirExt;
pub(crate) mod association_policy;
#[cfg(windows)]
pub(crate) mod edits;
pub(crate) mod resume;
#[cfg(windows)]
mod txt_choices;
#[cfg(windows)]
use cap_fs_ext::OsMetadataExt;
use cap_std::fs::{Dir, Metadata};
use diskforge_domain::{
    fileforge::{
        EntryRef, FileCatalog, FileError, FileItem, Identifier, ListPage, ListRequest,
        MAX_SAFE_INTEGER,
    },
    EntryKind,
};
use std::{
    collections::HashMap,
    ffi::OsStr,
    io,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
#[cfg(windows)]
pub(crate) use txt_choices::{TxtCandidate, MAX_TXT_BYTES};

const MAX_OBSERVATIONS: usize = 4096;
const MAX_DEPTH: usize = 64;
const MAX_DISPLAY_BYTES: usize = 4096;
static NEXT_ROOT: AtomicU64 = AtomicU64::new(1);

// Keep the existing root-[0-9]+ wire grammar and 64-byte Identifier limit.
// Fresh OS entropy on each catalogue separates process instances (including
// a fork); the local sequence prevents reuse within this process even if
// entropy repeats. No path, machine identity, timestamp, or persisted state
// participates. A failed entropy source or exhausted sequence refuses the
// catalogue rather than falling back to a predictable identifier.
fn allocate_root_id(
    counter: &AtomicU64,
    fill: impl FnOnce(&mut [u8]) -> Result<(), FileError>,
) -> Result<Identifier, FileError> {
    let mut bytes = [0u8; 16];
    fill(&mut bytes)?;
    let entropy = u128::from_be_bytes(bytes);
    if entropy == 0 {
        return Err(FileError::Unavailable);
    }
    let mut sequence = counter.load(Ordering::Relaxed);
    loop {
        let next = sequence.checked_add(1).ok_or(FileError::Unavailable)?;
        match counter.compare_exchange_weak(sequence, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(observed) => sequence = observed,
        }
    }
    // 39 decimal digits for u128 + 20 for u64 + 5-byte prefix = 64.
    Identifier::new(&format!("root-{entropy:039}{sequence:020}"))
}
fn next_root_id() -> Result<Identifier, FileError> {
    allocate_root_id(&NEXT_ROOT, |bytes| {
        getrandom::getrandom(bytes).map_err(|_| FileError::Unavailable)
    })
}

type Identity = (u64, u64);
#[derive(Clone)]
struct Observed {
    item: FileItem,
    parent: Option<String>,
    name: String,
    directory: Option<Identity>,
    #[cfg(windows)]
    file_identity: Option<Identity>,
}
#[derive(Default)]
struct Observations {
    entries: HashMap<String, Observed>,
    pages: HashMap<Option<String>, Vec<String>>,
    next: u64,
}
pub struct NativeCatalog {
    root_id: Identifier,
    root: Dir,
    root_identity: Identity,
    display: String,
    volume_scope: Option<diskforge_scanner::volume_scope::VolumeScope>,
    #[cfg(windows)]
    volume_binding: Option<crate::volume_browse::VolumeBinding>,
    data: Mutex<Observations>,
}
fn io_error(error: io::Error) -> FileError {
    match error.kind() {
        io::ErrorKind::NotFound => FileError::NotFound,
        io::ErrorKind::PermissionDenied => FileError::AccessDenied,
        _ => FileError::Unavailable,
    }
}
fn checked_name(name: &OsStr) -> Result<&str, FileError> {
    let name = name.to_str().ok_or(FileError::InvalidDisplay)?;
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.encode_utf16().count() > 255
        || name.ends_with(['.', ' '])
        || name.chars().any(|c| {
            unsafe_confirmation_char(c)
                || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
    {
        return Err(FileError::InvalidDisplay);
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p).is_some_and(|s| {
            matches!(
                s,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if reserved {
        return Err(FileError::InvalidDisplay);
    }
    Ok(name)
}
fn excluded(meta: &Metadata) -> bool {
    if meta.is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        forbidden_content_attributes(meta.file_attributes())
    }
    #[cfg(not(windows))]
    {
        false
    }
}
fn identity(dir: &Dir) -> Result<Identity, FileError> {
    let meta = dir.dir_metadata().map_err(io_error)?;
    if !meta.is_dir() || excluded(&meta) {
        return Err(FileError::AccessDenied);
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: held directory handle and fixed-size initialized output structure.
        if unsafe { GetFileInformationByHandle(dir.as_raw_handle(), &mut info) } == 0 {
            return Err(io_error(io::Error::last_os_error()));
        }
        let id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
        if id == 0 || forbidden_content_attributes(info.dwFileAttributes) {
            return Err(FileError::Unavailable);
        }
        Ok((info.dwVolumeSerialNumber as u64, id))
    }
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        Ok((meta.dev(), meta.ino()))
    }
    #[cfg(not(any(windows, unix)))]
    {
        Err(FileError::Unavailable)
    }
}
#[cfg(windows)]
fn require_ntfs(dir: &Dir) -> Result<(), FileError> {
    use std::{os::windows::io::AsRawHandle, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW;
    let mut fs = [0u16; 64];
    // SAFETY: held directory handle; optional outputs null, writable UTF-16 buffer.
    if unsafe {
        GetVolumeInformationByHandleW(
            dir.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    } == 0
    {
        return Err(io_error(io::Error::last_os_error()));
    }
    let end = fs
        .iter()
        .position(|v| *v == 0)
        .ok_or(FileError::Unavailable)?;
    if String::from_utf16(&fs[..end]).ok().as_deref() != Some("NTFS") {
        return Err(FileError::Unavailable);
    }
    Ok(())
}
fn open_child(dir: &Dir, name: &str) -> Result<Dir, FileError> {
    checked_name(OsStr::new(name))?;
    let before = dir.symlink_metadata(name).map_err(io_error)?;
    if excluded(&before) || !before.is_dir() {
        return Err(FileError::AccessDenied);
    }
    let child = dir.open_dir_nofollow(name).map_err(io_error)?;
    // The opened object, not just the preceding pathname observation, is checked.
    identity(&child)?;
    Ok(child)
}
impl NativeCatalog {
    /// Called only with a folder chosen by a trusted native interaction. Never
    /// expose as a renderer path argument. The separate session owns native
    /// selection; this catalog does not pick or register a Tauri command.
    pub fn from_selected_root(path: &Path) -> Result<Self, FileError> {
        conservative_subfolder_syntax(path).map_err(|_| FileError::OutsideRoot)?;
        for component in path.components() {
            if let Component::Normal(name) = component {
                checked_name(name)?;
            }
        }
        let display = path
            .to_str()
            .filter(|s| s.len() <= MAX_DISPLAY_BYTES)
            .ok_or(FileError::InvalidDisplay)?
            .to_owned();
        crate::volume::validate_local_folder(path).map_err(|_| FileError::AccessDenied)?;
        let root =
            diskforge_scanner::open_selected_root(path).map_err(|_| FileError::AccessDenied)?;
        #[cfg(windows)]
        require_ntfs(&root)?;
        Self::new_catalog(
            root,
            display,
            None,
            #[cfg(windows)]
            None,
        )
    }
    #[cfg(windows)]
    pub(crate) fn from_verified_volume(
        binding: &crate::volume_browse::VolumeBinding,
        root: Dir,
        scope: diskforge_scanner::volume_scope::VolumeScope,
    ) -> Result<Self, FileError> {
        let display = binding
            .root()
            .to_str()
            .ok_or(FileError::InvalidDisplay)?
            .to_owned();
        if binding
            .verify_held_root(&root)
            .map_err(|_| FileError::Unavailable)?
            != binding.identity()
            || !scope.permits_directory(binding.root(), &root)
        {
            return Err(FileError::Unavailable);
        }
        Self::new_catalog(root, display, Some(scope), Some(binding.clone()))
    }
    fn new_catalog(
        root: Dir,
        display: String,
        volume_scope: Option<diskforge_scanner::volume_scope::VolumeScope>,
        #[cfg(windows)] volume_binding: Option<crate::volume_browse::VolumeBinding>,
    ) -> Result<Self, FileError> {
        #[cfg(windows)]
        let root_identity = match &volume_binding {
            Some(binding) => binding
                .verify_held_root(&root)
                .map_err(|_| FileError::Unavailable)?,
            None => identity(&root)?,
        };
        #[cfg(not(windows))]
        let root_identity = identity(&root)?;
        let root_id = next_root_id()?;
        Ok(Self {
            root_id,
            root,
            root_identity,
            display,
            volume_scope,
            #[cfg(windows)]
            volume_binding,
            data: Mutex::new(Observations::default()),
        })
    }
    pub fn root_id(&self) -> &Identifier {
        &self.root_id
    }
    /// Re-open the selected name using the scanner's component-by-component
    /// no-follow reader. A moved, unplugged or substituted root is unavailable
    /// even if the old held handle happens to remain usable.
    pub(crate) fn checked_root_path(&self) -> Result<&Path, FileError> {
        if self.volume_scope.is_some() {
            return Err(FileError::AccessDenied);
        }
        self.validate_root_binding()?;
        Ok(Path::new(&self.display))
    }

    fn validate_root_binding(&self) -> Result<(), FileError> {
        #[cfg(windows)]
        if let Some(binding) = &self.volume_binding {
            let current = binding.reopen().map_err(|_| FileError::Unavailable)?;
            if binding
                .verify_held_root(&current)
                .map_err(|_| FileError::Unavailable)?
                != self.root_identity
            {
                return Err(FileError::Unavailable);
            }
            return Ok(());
        }
        let path = Path::new(&self.display);
        crate::volume::validate_local_folder(path).map_err(|_| FileError::Unavailable)?;
        let current =
            diskforge_scanner::open_selected_root(path).map_err(|_| FileError::Unavailable)?;
        if identity(&current)? != self.root_identity {
            return Err(FileError::Unavailable);
        }
        Ok(())
    }

    pub(crate) fn breadcrumb(
        &self,
        parent: Option<&EntryRef>,
    ) -> Result<Vec<(String, Option<EntryRef>)>, FileError> {
        if let Some(reference) = parent {
            self.checked_ref(reference)?;
        }
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        self.open_observed_directory(&data, parent.map(|r| r.id.as_str()))?;
        let mut result = Vec::new();
        let mut next = parent.map(|r| r.id.as_str());
        while let Some(id) = next {
            if result.len() >= MAX_DEPTH {
                return Err(FileError::Unavailable);
            }
            let entry = data.entries.get(id).ok_or(FileError::NotFound)?;
            result.push((entry.name.clone(), Some(entry.item.entry_ref().clone())));
            next = entry.parent.as_deref();
        }
        result.push(("Racine sélectionnée".into(), None));
        result.reverse();
        Ok(result)
    }

    fn checked_ref(&self, r: &EntryRef) -> Result<(), FileError> {
        if r.root_id != self.root_id {
            Err(FileError::OutsideRoot)
        } else {
            Ok(())
        }
    }
    fn open_observed_directory(
        &self,
        data: &Observations,
        parent: Option<&str>,
    ) -> Result<(Dir, PathBuf), FileError> {
        self.validate_root_binding()?;
        let mut chain = Vec::new();
        let mut next = parent;
        while let Some(id) = next {
            if chain.len() >= MAX_DEPTH {
                return Err(FileError::Unavailable);
            }
            let entry = data.entries.get(id).ok_or(FileError::NotFound)?;
            if entry.item.kind() != EntryKind::Directory {
                return Err(FileError::NotDirectory);
            }
            chain.push(entry);
            next = entry.parent.as_deref();
        }
        let mut current = self.root.try_clone().map_err(io_error)?;
        #[cfg(windows)]
        let current_identity = match &self.volume_binding {
            Some(binding) => binding
                .verify_held_root(&current)
                .map_err(|_| FileError::Unavailable)?,
            None => identity(&current)?,
        };
        #[cfg(not(windows))]
        let current_identity = identity(&current)?;
        if current_identity != self.root_identity {
            return Err(FileError::Unavailable);
        }
        let mut display = PathBuf::from(&self.display);
        for entry in chain.into_iter().rev() {
            let expected = entry.directory.ok_or(FileError::AccessDenied)?;
            let child = open_child(&current, &entry.name)?;
            if identity(&child)? != expected || expected.0 != self.root_identity.0 {
                return Err(FileError::Unavailable);
            }
            display.push(&entry.name);
            if self
                .volume_scope
                .as_ref()
                .is_some_and(|scope| !scope.permits_directory(&display, &child))
            {
                return Err(FileError::AccessDenied);
            }
            current = child;
        }
        Ok((current, display))
    }
}
impl FileCatalog for NativeCatalog {
    fn list(&self, request: &ListRequest) -> Result<ListPage, FileError> {
        if request.root_id() != &self.root_id {
            return Err(FileError::OutsideRoot);
        }
        if let Some(parent) = request.parent() {
            self.checked_ref(parent)?;
        }
        let key = request.parent().map(|r| r.id.as_str().to_owned());
        let mut data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        let (dir, display) = self.open_observed_directory(&data, key.as_deref())?;
        if !data.pages.contains_key(&key) {
            let mut candidates = Vec::new();
            let mut visited = 0usize;
            for entry in dir.entries().map_err(io_error)? {
                visited += 1;
                if self.volume_scope.is_some() && visited > MAX_OBSERVATIONS {
                    return Err(FileError::Unavailable);
                }
                // Fail entire snapshot rather than silently omit observations.
                if candidates.len() + data.entries.len() >= MAX_OBSERVATIONS {
                    return Err(FileError::Unavailable);
                }
                let entry = match entry {
                    Ok(v) => v,
                    Err(_) if self.volume_scope.is_some() => continue,
                    Err(e) => return Err(io_error(e)),
                };
                let filename = entry.file_name();
                let name = match checked_name(&filename) {
                    Ok(n) => n.to_owned(),
                    Err(_) if self.volume_scope.is_some() => continue,
                    Err(e) => return Err(e),
                };
                let mut path = display.clone();
                path.push(&name);
                if self
                    .volume_scope
                    .as_ref()
                    .is_some_and(|scope| !scope.permits_path(&path))
                {
                    continue;
                }
                let meta = match dir.symlink_metadata(&name) {
                    Ok(m) => m,
                    Err(_) if self.volume_scope.is_some() => continue,
                    Err(e) => return Err(io_error(e)),
                };
                if self
                    .volume_scope
                    .as_ref()
                    .is_some_and(|scope| !scope.permits_metadata(&path, &meta))
                {
                    continue;
                }
                let text = path
                    .to_str()
                    .filter(|s| s.len() <= MAX_DISPLAY_BYTES)
                    .ok_or(FileError::InvalidDisplay)?
                    .to_owned();
                let kind = if meta.is_symlink() {
                    EntryKind::Symlink
                } else if excluded(&meta) {
                    EntryKind::Unknown
                } else if meta.is_dir() {
                    EntryKind::Directory
                } else if meta.is_file() {
                    EntryKind::File
                } else {
                    EntryKind::Unknown
                };
                // Observe directory identity via a short-lived no-follow
                // directory handle only; an inaccessible directory stays listed.
                let directory = if kind == EntryKind::Directory {
                    open_child(&dir, &name)
                        .and_then(|d| {
                            if self
                                .volume_scope
                                .as_ref()
                                .is_some_and(|scope| !scope.permits_directory(&path, &d))
                            {
                                return Err(FileError::AccessDenied);
                            }
                            identity(&d)
                        })
                        .ok()
                        .filter(|id| id.0 == self.root_identity.0)
                } else {
                    None
                };
                if self.volume_scope.is_some()
                    && kind == EntryKind::Directory
                    && directory.is_none()
                {
                    continue;
                }
                let size = if kind == EntryKind::File && meta.len() <= MAX_SAFE_INTEGER {
                    Some(meta.len())
                } else {
                    None
                };
                // A Windows mutation may later identify an ordinary file only
                // if its metadata-only no-follow handle was observed here.
                // No file content is read; an unavailable identity disables edits.
                #[cfg(windows)]
                let file_identity = if kind == EntryKind::File && self.volume_scope.is_none() {
                    edits::observe_file(&dir, &name, meta.len())
                } else {
                    None
                };
                #[cfg(not(windows))]
                let file_identity = ();
                candidates.push((name, text, kind, size, directory, file_identity));
            }
            candidates.sort_by(|a, b| a.0.cmp(&b.0));
            let mut pending = Vec::with_capacity(candidates.len());
            let mut ids = Vec::with_capacity(candidates.len());
            let mut next = data.next;
            for (name, text, kind, size, directory, _file_identity) in candidates {
                next = next.checked_add(1).ok_or(FileError::Unavailable)?;
                let id = format!("entry-{next}");
                // Last modification deliberately unavailable until metadata
                // ticket #99 defines and tests timestamp semantics.
                let item = FileItem::new(
                    EntryRef::new(self.root_id.as_str(), &id)?,
                    &text,
                    kind,
                    size,
                    None,
                )?;
                pending.push((
                    id.clone(),
                    Observed {
                        item,
                        parent: key.clone(),
                        name,
                        directory,
                        #[cfg(windows)]
                        file_identity: _file_identity,
                    },
                ));
                ids.push(id);
            }
            data.next = next;
            data.entries.extend(pending);
            data.pages.insert(key.clone(), ids);
        }
        let ids = data.pages.get(&key).ok_or(FileError::Unavailable)?;
        let items = ids
            .iter()
            .skip(request.offset())
            .take(request.limit())
            .map(|id| {
                data.entries
                    .get(id)
                    .map(|e| e.item.clone())
                    .ok_or(FileError::Unavailable)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ListPage {
            items,
            offset: request.offset(),
            total: ids.len(),
        })
    }
    fn metadata(&self, entry: &EntryRef) -> Result<FileItem, FileError> {
        self.checked_ref(entry)?;
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        let observed = data
            .entries
            .get(entry.id.as_str())
            .ok_or(FileError::NotFound)?;
        // A new no-follow metadata observation, still not an identity proof
        // for regular files and never launch authority. Changed measurements or
        // disappeared names invalidate this observed entry.
        let (dir, display) = self.open_observed_directory(&data, observed.parent.as_deref())?;
        let path = display.join(&observed.name);
        let meta = dir.symlink_metadata(&observed.name).map_err(io_error)?;
        if self
            .volume_scope
            .as_ref()
            .is_some_and(|scope| !scope.permits_metadata(&path, &meta))
        {
            return Err(FileError::AccessDenied);
        }
        let kind = if meta.is_symlink() {
            EntryKind::Symlink
        } else if excluded(&meta) {
            EntryKind::Unknown
        } else if meta.is_dir() {
            EntryKind::Directory
        } else if meta.is_file() {
            EntryKind::File
        } else {
            EntryKind::Unknown
        };
        let size = if kind == EntryKind::File && meta.len() <= MAX_SAFE_INTEGER {
            Some(meta.len())
        } else {
            None
        };
        if kind != observed.item.kind() || size != observed.item.size_bytes() {
            return Err(FileError::Unavailable);
        }
        if let Some(expected) = observed.directory {
            let child = open_child(&dir, &observed.name)?;
            if identity(&child)? != expected
                || self
                    .volume_scope
                    .as_ref()
                    .is_some_and(|scope| !scope.permits_directory(&path, &child))
            {
                return Err(FileError::Unavailable);
            }
        }
        Ok(observed.item.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let temp = std::env::temp_dir().canonicalize().unwrap(); // fixture only
            let root = temp.join(format!("dfu-p11-fixture-{}-{stamp}", std::process::id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn request(
        c: &NativeCatalog,
        parent: Option<EntryRef>,
        offset: usize,
        limit: usize,
    ) -> ListRequest {
        ListRequest::new(c.root_id().clone(), parent, offset, limit).unwrap()
    }
    #[test]
    fn root_identifier_entropy_failure_zero_and_exhaustion_fail_closed() {
        let counter = AtomicU64::new(1);
        assert!(matches!(
            allocate_root_id(&counter, |_| Err(FileError::Unavailable)),
            Err(FileError::Unavailable)
        ));
        assert!(matches!(
            allocate_root_id(&counter, |bytes| {
                bytes.fill(0);
                Ok(())
            }),
            Err(FileError::Unavailable)
        ));
        assert_eq!(counter.load(Ordering::Relaxed), 1);
        let source = |bytes: &mut [u8]| {
            bytes.fill(0xff);
            Ok(())
        };
        let first = allocate_root_id(&counter, source).unwrap();
        let second = allocate_root_id(&counter, source).unwrap();
        assert_ne!(first, second); // even identical synthetic entropy
        for id in [&first, &second] {
            let text = id.as_str();
            assert_eq!(text.len(), 64);
            assert!(text
                .strip_prefix("root-")
                .unwrap()
                .bytes()
                .all(|b| b.is_ascii_digit()));
            assert!(Identifier::new(text).is_ok());
        }
        let exhausted = AtomicU64::new(u64::MAX);
        assert!(matches!(
            allocate_root_id(&exhausted, source),
            Err(FileError::Unavailable)
        ));
        assert_eq!(exhausted.load(Ordering::Relaxed), u64::MAX);
    }

    #[cfg(unix)]
    #[test]
    fn separate_volume_catalog_omits_protected_and_replaced_profiles() {
        use diskforge_scanner::volume_scope::{directory_identity, OwnProfile, VolumeScope};
        let f = Fixture::new();
        let base = &f.0;
        for path in [
            "Users/Synthetic/Documents",
            "Users/Synthetic/AppData",
            "Users/Other/Documents",
            "Windows/System32",
            "Projects",
        ] {
            fs::create_dir_all(base.join(path)).unwrap();
            fs::write(base.join(path).join("example.txt"), b"abc").unwrap();
        }
        let root = diskforge_scanner::open_selected_root(base).unwrap();
        let users = root.open_dir_nofollow("Users").unwrap();
        let profile = users.open_dir_nofollow("Synthetic").unwrap();
        let scope = VolumeScope::new(
            base.clone(),
            directory_identity(&root).unwrap(),
            Some(OwnProfile {
                name: "Synthetic".into(),
                users_identity: directory_identity(&users).unwrap(),
                profile_identity: directory_identity(&profile).unwrap(),
            }),
        );
        let c =
            NativeCatalog::new_catalog(root, base.to_str().unwrap().into(), Some(scope)).unwrap();
        assert!(matches!(
            c.checked_root_path(),
            Err(FileError::AccessDenied)
        ));
        let page = c.list(&request(&c, None, 0, 20)).unwrap();
        assert_eq!(page.total, 2);
        let users = page
            .items
            .iter()
            .find(|i| i.display_path().ends_with("Users"))
            .unwrap()
            .entry_ref()
            .clone();
        let own = c.list(&request(&c, Some(users), 0, 20)).unwrap();
        assert_eq!(own.total, 1);
        assert!(own.items[0].display_path().ends_with("Synthetic"));
        let selected = own.items[0].entry_ref().clone();
        let personal = c.list(&request(&c, Some(selected.clone()), 0, 20)).unwrap();
        assert_eq!(personal.total, 1);
        assert!(personal.items[0].display_path().ends_with("Documents"));
        fs::rename(base.join("Users/Synthetic"), base.join("Users/Former")).unwrap();
        fs::create_dir_all(base.join("Users/Synthetic/Documents")).unwrap();
        assert!(c.list(&request(&c, Some(selected), 0, 20)).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn volume_scope_still_excludes_hidden_and_system_descendants() {
        use diskforge_scanner::volume_scope::{directory_identity, VolumeScope};
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_SYSTEM,
        };
        fn set_attributes(path: &Path, attributes: u32) -> bool {
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: NUL-terminated fixture path; no other directory is changed.
            unsafe { SetFileAttributesW(wide.as_ptr(), attributes) != 0 }
        }
        let fixture = Fixture::new();
        let base = &fixture.0;
        struct ResetAttributes(Vec<PathBuf>);
        impl Drop for ResetAttributes {
            fn drop(&mut self) {
                for path in &self.0 {
                    let _ = set_attributes(path, FILE_ATTRIBUTE_NORMAL);
                }
            }
        }
        let mut reset = ResetAttributes(Vec::new());
        for (name, attr, directory) in [
            ("normal.txt", FILE_ATTRIBUTE_NORMAL, false),
            ("hidden.txt", FILE_ATTRIBUTE_HIDDEN, false),
            ("system.txt", FILE_ATTRIBUTE_SYSTEM, false),
            ("hidden-dir", FILE_ATTRIBUTE_HIDDEN, true),
            ("system-dir", FILE_ATTRIBUTE_SYSTEM, true),
        ] {
            let path = base.join(name);
            if directory {
                fs::create_dir(&path).unwrap();
            } else {
                fs::write(&path, b"fixture").unwrap();
            }
            reset.0.push(path.clone());
            assert!(set_attributes(&path, attr), "Fixture attributes");
        }
        let root = diskforge_scanner::open_selected_root(base).unwrap();
        let scope = VolumeScope::new(base.clone(), directory_identity(&root).unwrap(), None);
        // Fixture scope has no VolumeBinding: no root-specific exception or write authority.
        let catalog =
            NativeCatalog::new_catalog(root, base.to_str().unwrap().into(), Some(scope), None)
                .unwrap();
        let page = catalog.list(&request(&catalog, None, 0, 20)).unwrap();
        assert_eq!(page.total, 1);
        assert!(page.items[0].display_path().ends_with("normal.txt"));
        assert!(catalog.checked_root_path().is_err());
        assert!(matches!(
            catalog.observed_txt_choices(),
            Err(FileError::AccessDenied)
        ));
        // Generic selected-folder root still refuses SYSTEM.
        assert!(NativeCatalog::from_selected_root(&base.join("system-dir")).is_err());
    }
    #[test]
    fn bounded_pages_unicode_metadata_and_scope() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("épreuve")).unwrap();
        fs::write(f.0.join("épreuve").join("vide.txt"), b"").unwrap();
        for n in 0..203 {
            fs::write(f.0.join(format!("f-{n:03}")), b"fixture").unwrap();
        }
        let c = NativeCatalog::from_selected_root(&f.0).unwrap();
        let first = c.list(&request(&c, None, 0, 200)).unwrap();
        assert_eq!(first.total, 204);
        assert_eq!(first.items.len(), 200);
        let last = c.list(&request(&c, None, 200, 200)).unwrap();
        assert_eq!(last.items.len(), 4);
        assert_eq!(last.total, first.total);
        let folder = last
            .items
            .iter()
            .find(|e| e.kind() == EntryKind::Directory)
            .unwrap();
        assert!(folder.display_path().contains("épreuve"));
        let children = c
            .list(&request(&c, Some(folder.entry_ref().clone()), 0, 20))
            .unwrap();
        assert_eq!(children.items.len(), 1);
        assert_eq!(children.items[0].size_bytes(), Some(0));
        assert_eq!(
            c.metadata(children.items[0].entry_ref()).unwrap(),
            children.items[0]
        );
        assert!(matches!(
            c.list(&ListRequest::new(Identifier::new("other").unwrap(), None, 0, 10).unwrap()),
            Err(FileError::OutsideRoot)
        ));
        assert!(matches!(
            c.metadata(&EntryRef::new(c.root_id().as_str(), "forged").unwrap()),
            Err(FileError::NotFound)
        ));
        let replacement = NativeCatalog::from_selected_root(&f.0).unwrap();
        assert_ne!(replacement.root_id(), c.root_id());
        assert!(matches!(
            replacement.metadata(folder.entry_ref()),
            Err(FileError::OutsideRoot)
        ));
    }
    #[test]
    fn moved_directory_id_is_not_permission_to_enter_replacement() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("child")).unwrap();
        let c = NativeCatalog::from_selected_root(&f.0).unwrap();
        let listed = c.list(&request(&c, None, 0, 10)).unwrap();
        let old = listed.items[0].entry_ref().clone();
        fs::rename(f.0.join("child"), f.0.join("retained-original")).unwrap();
        fs::create_dir(f.0.join("child")).unwrap();
        fs::write(f.0.join("child").join("not-observed.txt"), b"fixture").unwrap();
        assert!(matches!(
            c.list(&request(&c, Some(old), 0, 10)),
            Err(FileError::Unavailable)
        ));
    }
    #[cfg(unix)]
    #[test]
    fn links_never_navigated_and_ambiguous_names_rejected() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        let external = Fixture::new();
        fs::write(external.0.join("unselected.txt"), b"fixture").unwrap();
        symlink(&external.0, f.0.join("link")).unwrap();
        let c = NativeCatalog::from_selected_root(&f.0).unwrap();
        let p = c.list(&request(&c, None, 0, 10)).unwrap();
        assert_eq!(p.items[0].kind(), EntryKind::Symlink);
        assert!(matches!(
            c.list(&request(&c, Some(p.items[0].entry_ref().clone()), 0, 10)),
            Err(FileError::NotDirectory)
        ));
        fs::write(f.0.join("COM¹.txt"), b"fixture").unwrap();
        let next = NativeCatalog::from_selected_root(&f.0).unwrap();
        assert!(matches!(
            next.list(&request(&next, None, 0, 10)),
            Err(FileError::InvalidDisplay)
        ));
        assert!(checked_name(OsStr::new("bidi\u{202e}.txt")).is_err());
    }
}
