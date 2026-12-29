//! Non-authorizing, salted directory observations for an explicit new root.
//! No path strings or raw file/volume IDs leave this native module. A digest
//! is a comparison hint, not a credential, encryption or permanent identity.
use super::*;
use sha2::{Digest, Sha256};

pub(crate) const MAX_RESUME_DEPTH: usize = 8;
pub(crate) type Fingerprint = [u8; 32];

fn fingerprint(
    domain: &[u8],
    salt: &Fingerprint,
    parent: &[u8],
    identity: Identity,
    label: &[u8],
) -> Fingerprint {
    let mut sha = Sha256::new();
    let volume = identity.0.to_le_bytes();
    let index = identity.1.to_le_bytes();
    for component in [domain, salt.as_slice(), parent, &volume, &index, label] {
        sha.update((component.len() as u64).to_le_bytes());
        sha.update(component);
    }
    sha.finalize().into()
}
fn child_fingerprint(
    salt: &Fingerprint,
    parent: &Fingerprint,
    observed: &Observed,
    volume: u64,
) -> Result<Fingerprint, FileError> {
    if observed.item.kind() != EntryKind::Directory {
        return Err(FileError::NotDirectory);
    }
    let id = observed.directory.ok_or(FileError::AccessDenied)?;
    if id.0 != volume {
        return Err(FileError::OutsideRoot);
    }
    Ok(fingerprint(
        b"df-fileforge-session-child-v1",
        salt,
        parent,
        id,
        observed.name.as_bytes(),
    ))
}
/// Reopened metadata handles can remain usable without listing rights (e.g.
/// Linux O_PATH). Prove directory enumeration without retaining any child;
/// some backends defer errors until the first iterator step.
fn require_listable(directory: &Dir) -> Result<(), FileError> {
    let mut entries = directory.entries().map_err(io_error)?;
    if let Some(entry) = entries.next() {
        entry.map_err(io_error)?;
    }
    Ok(())
}
impl NativeCatalog {
    pub(crate) fn require_fresh_resume_scope(&self) -> Result<(), FileError> {
        self.checked_root_path()?;
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        if data.next != 0 || !data.entries.is_empty() || !data.pages.is_empty() {
            return Err(FileError::Unavailable);
        }
        Ok(())
    }

    /// A generic folder root must have been independently selected, never a
    /// drive hint or broad volume scope. Reopen the selected path no-follow.
    pub(crate) fn resume_root(&self, salt: &Fingerprint) -> Result<Fingerprint, FileError> {
        self.checked_root_path()?;
        Ok(fingerprint(
            b"df-fileforge-session-root-v1",
            salt,
            &[],
            self.root_identity,
            self.display.as_bytes(),
        ))
    }
    pub(crate) fn capture_resume_location(
        &self,
        salt: &Fingerprint,
        root: &Fingerprint,
        parent: Option<&EntryRef>,
    ) -> Result<Vec<Fingerprint>, FileError> {
        if self.resume_root(salt)? != *root {
            return Err(FileError::OutsideRoot);
        }
        if let Some(reference) = parent {
            self.checked_ref(reference)?;
        }
        let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
        let mut chain = Vec::new();
        let mut next = parent.map(|r| r.id.as_str());
        while let Some(id) = next {
            if chain.len() >= MAX_RESUME_DEPTH {
                return Err(FileError::Unavailable);
            }
            let entry = data.entries.get(id).ok_or(FileError::NotFound)?;
            chain.push(entry);
            next = entry.parent.as_deref();
        }
        // A saved comparison chain can only be reconstructed by listing each
        // ancestor from the fresh root. A readable leaf behind an execute-only
        // ancestor is not a restorable location. Check the exact reopened
        // root and each bounded ancestor through the ordinary no-follow and
        // identity policy; never reuse an old listing as proof of permission.
        // Open a new root handle for the permission probe, rather than a clone
        // of the handle held at original selection (Windows ACL changes need
        // not revoke access granted to an existing handle). Keep the same
        // ordinary local-folder policy and exact identity check.
        let current_root = self.checked_root_path()?;
        let directory = diskforge_scanner::open_selected_root(current_root)
            .map_err(|_| FileError::AccessDenied)?;
        if identity(&directory)? != self.root_identity {
            return Err(FileError::Unavailable);
        }
        require_listable(&directory)?;
        for entry in chain.iter().rev() {
            let (directory, _) =
                self.open_observed_directory(&data, Some(entry.item.entry_ref().id.as_str()))?;
            require_listable(&directory)?;
        }
        let mut previous = *root;
        let mut result = Vec::with_capacity(chain.len());
        for entry in chain.into_iter().rev() {
            previous = child_fingerprint(salt, &previous, entry, self.root_identity.0)?;
            result.push(previous);
        }
        Ok(result)
    }
    /// Resolve only the bounded chain of immediate children of this fresh
    /// selected root. The ordinary catalogue's global observation bound and
    /// no-follow/identity/volume checks apply to every step. No recursive
    /// search, content read, path supplied by renderer or old ID replay.
    pub(crate) fn resolve_resume_location(
        &self,
        salt: &Fingerprint,
        root: &Fingerprint,
        chain: &[Fingerprint],
    ) -> Result<Option<EntryRef>, FileError> {
        if chain.len() > MAX_RESUME_DEPTH || self.resume_root(salt)? != *root {
            return Err(FileError::OutsideRoot);
        }
        let mut parent: Option<EntryRef> = None;
        let mut previous = *root;
        for expected in chain {
            // A catalogue page observes the immediate directory only, with
            // all entries bounded internally, even though we request 1 row.
            self.list(&ListRequest::new(
                self.root_id.clone(),
                parent.clone(),
                0,
                1,
            )?)?;
            let key = parent.as_ref().map(|r| r.id.as_str().to_owned());
            let data = self.data.lock().map_err(|_| FileError::Unavailable)?;
            let ids = data.pages.get(&key).ok_or(FileError::Unavailable)?;
            let mut matched: Option<EntryRef> = None;
            for id in ids {
                let observed = data.entries.get(id).ok_or(FileError::Unavailable)?;
                if child_fingerprint(salt, &previous, observed, self.root_identity.0)
                    .ok()
                    .as_ref()
                    == Some(expected)
                {
                    if matched.is_some() {
                        return Err(FileError::Unavailable);
                    }
                    matched = Some(observed.item.entry_ref().clone());
                }
            }
            let fresh = matched.ok_or(FileError::NotFound)?;
            self.open_observed_directory(&data, Some(fresh.id.as_str()))?;
            parent = Some(fresh);
            previous = *expected;
        }
        // Reconfirm the entire chain at its last step. A cached directory
        // observation or previously valid digest is insufficient on its own.
        if self.capture_resume_location(salt, root, parent.as_ref())? != chain {
            return Err(FileError::Unavailable);
        }
        Ok(parent)
    }
}

#[cfg(all(windows, test))]
#[path = "resume_qa_root_observation.rs"]
mod qa_root_observation;
