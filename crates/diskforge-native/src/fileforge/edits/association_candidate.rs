//! Dormant native TXT source candidate. No IPC, launch, or association lookup.
//! Fixture consent and hosted association observations remain test-only.
#![allow(dead_code)] // no approved runtime caller for TXT consent
#[cfg(test)]
mod embedded_signature_shape;
#[cfg(test)]
mod handler_observation;
#[cfg(test)]
mod native_reader_observation;
#[cfg(test)]
mod signer_state_contract;
#[cfg(test)]
mod trusted_reader_policy;
mod txt_consent;
pub(crate) use txt_consent::{
    invite_txt_choice_on_owner_thread, owner_thread_is_current, pick_txt_index_on_owner_thread,
    run_from_desktop,
};

use super::*;
use diskforge_domain::fileforge::open_policy::{
    review_open_preflight, ObservedFormat, ObservedIdentity, OpenObservation, OpenPreflight,
    OpenSelectionEvidence,
};
use std::io::Read;
use windows_sys::Win32::Storage::FileSystem::FILE_READ_DATA;

const MAX_TEXT_BYTES: u64 = crate::fileforge::MAX_TXT_BYTES;
type Refusal = &'static str;

fn locked_parents(
    catalog: &NativeCatalog,
    data: &Observations,
    parent: Option<&str>,
) -> Result<Vec<Dir>, Refusal> {
    // Match the native edit driver's containment model without borrowing
    // its DELETE authority. All ancestor opens here are read-only.
    catalog.checked_root_path().map_err(|_| "root refused")?;
    let chosen = Path::new(&catalog.display);
    crate::volume::validate_local_folder(chosen).map_err(|_| "drive refused")?;
    let mut base = PathBuf::new();
    let mut names = Vec::new();
    for part in chosen.components() {
        match part {
            Component::Prefix(prefix) => base.push(prefix.as_os_str()),
            Component::RootDir => base.push(part.as_os_str()),
            Component::Normal(name) => {
                let name = checked_name(name).map_err(|_| "invalid component")?;
                if name.contains('~') {
                    return Err("alias refused");
                }
                names.push(name);
            }
            _ => return Err("root refused"),
        }
    }
    if names.is_empty() {
        return Err("volume root refused");
    }
    let mut ancestors =
        vec![Dir::open_ambient_dir(base, ambient_authority()).map_err(|_| "drive unavailable")?];
    for name in names {
        let dir = locked_directory(ancestors.last().unwrap(), name)
            .map_err(|_| "ancestor unavailable")?;
        ancestors.push(dir);
    }
    let selected = ancestors.last().unwrap();
    if identity(selected).map_err(|_| "identity unavailable")? != catalog.root_identity {
        return Err("root changed");
    }
    require_ntfs(selected).map_err(|_| "not NTFS")?;
    let mut chain = Vec::new();
    let mut next = parent;
    while let Some(id) = next {
        if chain.len() >= MAX_DEPTH {
            return Err("depth exceeded");
        }
        let item = data.entries.get(id).ok_or("parent not observed")?;
        if item.item.kind() != EntryKind::Directory || item.name.contains('~') {
            return Err("invalid parent");
        }
        chain.push(item);
        next = item.parent.as_deref();
    }
    for item in chain.into_iter().rev() {
        let expected = item.directory.ok_or("parent identity unavailable")?;
        let dir = locked_directory(ancestors.last().unwrap(), &item.name)
            .map_err(|_| "parent unavailable")?;
        if identity(&dir).map_err(|_| "identity unavailable")? != expected
            || expected.0 != catalog.root_identity.0
        {
            return Err("parent changed");
        }
        ancestors.push(dir);
    }
    Ok(ancestors)
}

fn observed_id(id: Identity) -> ObservedIdentity {
    ObservedIdentity {
        volume: id.0,
        object: u128::from(id.1),
    }
}

fn observation(
    selection: &OpenSelectionEvidence,
    name: &str,
    info: &BY_HANDLE_FILE_INFORMATION,
    expected: Identity,
    length: u64,
    format: ObservedFormat,
) -> Result<OpenObservation, Refusal> {
    if check_info(info, false).map_err(|_| "not an ordinary file")? != expected
        || file_size(info) != length
    {
        return Err("file changed");
    }
    Ok(OpenObservation {
        entry: selection.entry.clone(),
        selection_epoch: selection.selection_epoch,
        root_identity: selection.root_identity,
        file_identity: observed_id(expected),
        basename: name.to_owned(),
        kind: EntryKind::File,
        local_ntfs: true,
        containment_verified: true,
        ordinary_attributes: true,
        reparse: false,
        links: info.nNumberOfLinks,
        length,
        modification_marker: (u64::from(info.ftLastWriteTime.dwHighDateTime) << 32)
            | u64::from(info.ftLastWriteTime.dwLowDateTime),
        format,
    })
}

fn strict_text(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|value| {
        value.chars().all(|c| {
            // The shared path policy rejects tab/newline; these are
            // ordinary text separators, not name or command input.
            matches!(c, '\t' | '\r' | '\n') || !unsafe_confirmation_char(c)
        })
    })
}

struct PreparedTxt {
    ancestors: Vec<Dir>,
    file: File,
    selection: OpenSelectionEvidence,
    initial: OpenObservation,
    expected: Identity,
}

#[cfg(test)]
thread_local! {
    static READ_ATTEMPTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn prepare_txt(catalog: &NativeCatalog, reference: &EntryRef) -> Result<PreparedTxt, Refusal> {
    catalog
        .checked_ref(reference)
        .map_err(|_| "foreign reference")?;
    let data = catalog.data.lock().map_err(|_| "catalog unavailable")?;
    let item = data
        .entries
        .get(reference.id.as_str())
        .ok_or("not observed")?;
    if item.item.kind() != EntryKind::File {
        return Err("not an ordinary file");
    }
    let length = item.item.size_bytes().ok_or("size unavailable")?;
    if length > MAX_TEXT_BYTES {
        return Err("size bound");
    }
    let expected = item.file_identity.ok_or("file identity unavailable")?;
    if expected.0 != catalog.root_identity.0 {
        return Err("foreign volume");
    }
    let ancestors = locked_parents(catalog, &data, item.parent.as_deref())?;
    let parent = ancestors.last().unwrap();

    // Acquire the source identity by relative handle, never by its displayed
    // path. Read sharing only denies competing writes and deletes.
    let file = open_object(
        parent,
        &item.name,
        false,
        FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
        FILE_SHARE_READ,
    )
    .map_err(|_| "source unavailable")?;
    let selection = OpenSelectionEvidence {
        entry: reference.clone(),
        // A fixture-local marker only: native catalogue root IDs are unique
        // per selection; no claim that this value grants authority.
        selection_epoch: 1,
        root_identity: observed_id(catalog.root_identity),
    };
    let initial = observation(
        &selection,
        &item.name,
        &info(&file).map_err(|_| "metadata unavailable")?,
        expected,
        length,
        ObservedFormat::Utf8Text,
    )?;
    // Check name policy before any content read. The candidate format here
    // is a request to check TXT only, not a claim about actual bytes.
    review_open_preflight(&selection, &initial, &initial).map_err(|_| "unsafe name")?;

    Ok(PreparedTxt {
        ancestors,
        file,
        selection,
        initial,
        expected,
    })
}

fn read_prepared_txt(
    catalog: &NativeCatalog,
    prepared: PreparedTxt,
) -> Result<OpenPreflight, Refusal> {
    let PreparedTxt {
        ancestors,
        mut file,
        selection,
        initial,
        expected,
    } = prepared;
    let parent = ancestors.last().ok_or("parent unavailable")?;
    let name = &initial.basename;
    let length = initial.length;
    catalog
        .checked_ref(&selection.entry)
        .map_err(|_| "foreign reference")?;
    if observed_id(catalog.root_identity) != selection.root_identity {
        return Err("root changed");
    }
    catalog
        .validate_root_binding()
        .map_err(|_| "root changed")?;
    if opened_identity(parent, name, false).map_err(|_| "source changed")? != expected {
        return Err("source changed");
    }

    let before = observation(
        &selection,
        name,
        &info(&file).map_err(|_| "metadata unavailable")?,
        expected,
        length,
        ObservedFormat::Utf8Text,
    )?;
    review_open_preflight(&selection, &initial, &before).map_err(|_| "proof changed")?;

    #[cfg(test)]
    READ_ATTEMPTS.with(|count| count.set(count.get() + 1));
    let mut bytes = Vec::new();
    (&mut file)
        .take(length)
        .read_to_end(&mut bytes)
        .map_err(|_| "read refused")?;
    let valid_text = bytes.len() as u64 == length && strict_text(&bytes);
    if !valid_text {
        return Err("unsupported content");
    }

    // Re-read the handle identity, length and write marker after the bounded
    // read, while the parent and source locks are still held. Compare the
    // actual TXT observation to the initial request; nothing is returned
    // except the existing permanently blocked enum.
    catalog
        .validate_root_binding()
        .map_err(|_| "root changed")?;
    if opened_identity(parent, name, false).map_err(|_| "source changed")? != expected {
        return Err("source changed");
    }
    let fresh = observation(
        &selection,
        name,
        &info(&file).map_err(|_| "metadata unavailable")?,
        expected,
        length,
        ObservedFormat::Utf8Text,
    )?;
    review_open_preflight(&selection, &initial, &fresh).map_err(|_| "proof changed")
}

#[cfg(test)]
fn proof(
    catalog: &NativeCatalog,
    reference: &EntryRef,
    fixture_confirmation: impl FnOnce() -> bool,
) -> Result<OpenPreflight, Refusal> {
    let prepared = prepare_txt(catalog, reference)?;
    if !fixture_confirmation() {
        return Err("cancelled");
    }
    read_prepared_txt(catalog, prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT: AtomicU64 = AtomicU64::new(1);

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "df-open-proof-{}-{time}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn item(catalog: &NativeCatalog, parent: Option<EntryRef>, name: &str) -> EntryRef {
        let request = ListRequest::new(catalog.root_id().clone(), parent, 0, 100).unwrap();
        catalog
            .list(&request)
            .unwrap()
            .items
            .into_iter()
            .find(|item| Path::new(item.display_path()).file_name() == Some(OsStr::new(name)))
            .unwrap()
            .entry_ref()
            .clone()
    }

    #[test]
    fn p11_013_native_txt_source_read_is_locked_and_still_blocks_launch() {
        let fixture = Fixture::new();
        let folder = fixture.0.join("épreuve");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("été.txt");
        let body = "Texte synthétique\r\n\tfin".as_bytes();
        fs::write(&path, body).unwrap();
        let catalog = NativeCatalog::from_selected_root(&fixture.0).unwrap();
        let parent = item(&catalog, None, "épreuve");
        let file = item(&catalog, Some(parent), "été.txt");
        let result = proof(&catalog, &file, || {
            // Merely request a competing write handle, never write.
            assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
            true
        });
        assert_eq!(
            result,
            Ok(OpenPreflight::BlockedUntilNativeAssociationProof)
        );
        assert_eq!(fs::read(path).unwrap(), body);
    }

    #[test]
    fn p11_013_native_cancel_does_not_read_or_act() {
        let fixture = Fixture::new();
        let path = fixture.0.join("cancel.txt");
        // Even invalid UTF-8 reaches the cancellation gate before content.
        fs::write(&path, [0xffu8]).unwrap();
        let catalog = NativeCatalog::from_selected_root(&fixture.0).unwrap();
        let reference = item(&catalog, None, "cancel.txt");
        assert_eq!(proof(&catalog, &reference, || false), Err("cancelled"));
        assert_eq!(fs::read(path).unwrap(), [0xff]);
    }

    #[test]
    fn p11_013_native_rejects_active_names_invalid_text_bounds_and_hardlinks() {
        let fixture = Fixture::new();
        for (name, bytes) in [
            ("active.exe", b"fixture".as_slice()),
            ("spoof.exe.txt", b"fixture".as_slice()),
            ("shortcut.url", b"fixture".as_slice()),
            ("picture.png", b"fixture".as_slice()),
            ("invalid.txt", &[0xff]),
            ("control.txt", b"fixture\0"),
            ("linked.txt", b"fixture"),
        ] {
            fs::write(fixture.0.join(name), bytes).unwrap();
        }
        fs::hard_link(fixture.0.join("linked.txt"), fixture.0.join("alias.txt")).unwrap();
        fs::write(
            fixture.0.join("large.txt"),
            vec![b'x'; MAX_TEXT_BYTES as usize + 1],
        )
        .unwrap();
        let catalog = NativeCatalog::from_selected_root(&fixture.0).unwrap();
        for name in [
            "active.exe",
            "spoof.exe.txt",
            "shortcut.url",
            "picture.png",
            "linked.txt",
            "alias.txt",
            "large.txt",
        ] {
            assert!(
                proof(&catalog, &item(&catalog, None, name), || {
                    panic!("unsafe name accepted")
                })
                .is_err(),
                "{name}"
            );
        }
        for name in ["invalid.txt", "control.txt"] {
            assert_eq!(
                proof(&catalog, &item(&catalog, None, name), || true),
                Err("unsupported content")
            );
        }
        assert_eq!(fs::read(fixture.0.join("linked.txt")).unwrap(), b"fixture");
    }

    #[test]
    fn p11_013_native_refuses_same_size_replacement_and_foreign_session() {
        let fixture = Fixture::new();
        let path = fixture.0.join("source.txt");
        fs::write(&path, b"original").unwrap();
        let catalog = NativeCatalog::from_selected_root(&fixture.0).unwrap();
        let reference = item(&catalog, None, "source.txt");
        fs::rename(&path, fixture.0.join("retained.txt")).unwrap();
        fs::write(&path, b"replaced").unwrap();
        assert!(proof(&catalog, &reference, || panic!("changed identity accepted")).is_err());
        let other = NativeCatalog::from_selected_root(&fixture.0).unwrap();
        assert!(proof(&other, &reference, || panic!("stale reference accepted")).is_err());
        assert_eq!(fs::read(path).unwrap(), b"replaced");
        assert_eq!(
            fs::read(fixture.0.join("retained.txt")).unwrap(),
            b"original"
        );
    }
}
