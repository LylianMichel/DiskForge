//! Dormant native session persistence, separate from the existing layout DB.
//! No Tauri/renderer IPC, auto restore, plaintext paths, old EntryRefs, token,
//! permission, file content, operation intention or external service.
use super::{open, read_payload, SessionLayout, StoreSpec, ERR};
use crate::fileforge::{
    resume::{Fingerprint, MAX_RESUME_DEPTH},
    NativeCatalog,
};
use diskforge_domain::fileforge::{EntryRef, MAX_BOOKMARKS, MAX_NAV_HISTORY};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::Path,
    sync::{Arc, Mutex},
};

const RESUME_FILE: &str = "fileforge-session.sqlite3";
const RESUME_PAYLOAD: usize = 32 * 1024;
const RESUME_SQL: &str = "CREATE TABLE layout(id INTEGER PRIMARY KEY CHECK(id=1), payload TEXT NOT NULL CHECK(length(CAST(payload AS BLOB)) BETWEEN 1 AND 32768)) STRICT";
const RESUME_SPEC: StoreSpec = StoreSpec {
    file: RESUME_FILE,
    schema: RESUME_SQL,
    max_payload: RESUME_PAYLOAD,
};
// Keep the fixed SQLite schema/page limits; the strictly typed payload evolves
// independently of layout v1. A v1 resume document is refused without rewrite.
const DOCUMENT_VERSION: u8 = 2;
const MAX_LOCATIONS: usize = 128;
const MAX_DIGESTS: usize = 192;
const RESUME_ERR: &str =
    "Session FileForge indisponible, modifiée ou hors de la racine fraîchement sélectionnée.";

/// In-memory session or explicit candidate IPC only. A null history entry denotes the selected root;
/// favorites always refer to an observed directory, never the root itself.
/// No path, display metadata, file selection, filter, job or rights are stored.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaneSession<T> {
    pub history: Vec<Option<T>>,
    pub cursor: usize,
    pub favorites: Vec<T>,
}
impl<T> PaneSession<T> {
    #[cfg(test)]
    pub(crate) fn single(current: Option<T>) -> Self {
        Self {
            history: vec![current],
            cursor: 0,
            favorites: vec![],
        }
    }
    pub fn current(&self) -> Option<&T> {
        self.history.get(self.cursor).and_then(Option::as_ref)
    }
}
impl PaneSession<EntryRef> {
    fn validate(&self) -> Result<(), String> {
        if self.history.is_empty()
            || self.history.len() > MAX_NAV_HISTORY
            || self.cursor >= self.history.len()
            || self.favorites.len() > MAX_BOOKMARKS
            || self.favorites.iter().collect::<HashSet<_>>().len() != self.favorites.len()
        {
            return Err(RESUME_ERR.into());
        }
        Ok(())
    }
}

/// The comparison witness is native-only, not a credential and not a root
/// selection. Debug deliberately does not disclose even the digest bytes.
#[derive(Clone, Eq, PartialEq)]
pub struct SessionRevision(Fingerprint);
impl fmt::Debug for SessionRevision {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("SessionRevision(<opaque>)")
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionPreview {
    pub layout: SessionLayout,
    /// Per-tab counts, followed by the right pane when enabled.
    pub history_entries: Vec<usize>,
    pub favorite_entries: Vec<usize>,
    pub revision: SessionRevision,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredPane {
    history: Vec<usize>,
    cursor: usize,
    favorites: Vec<usize>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    salt: Fingerprint,
    root: Fingerprint,
    layout: SessionLayout,
    // Intern bounded location chains rather than persisting the same
    // pseudonym repeatedly in tabs, histories and favorites.
    locations: Vec<Vec<Fingerprint>>,
    tabs: Vec<StoredPane>,
    #[serde(deserialize_with = "required_optional_pane")]
    right: Option<StoredPane>,
}
fn required_optional_pane<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<StoredPane>, D::Error> {
    Option::<StoredPane>::deserialize(deserializer)
}
fn fail<T>(_: T) -> String {
    RESUME_ERR.into()
}
impl Document {
    fn validate(&self) -> Result<(), String> {
        self.layout.validate()?;
        if self.version != DOCUMENT_VERSION
            || self.salt == [0; 32]
            || self.root == [0; 32]
            || self.tabs.len() != self.layout.tabs.len()
            || self.right.is_some() != self.layout.right_mode.is_some()
            || self.locations.is_empty()
            || self.locations.len() > MAX_LOCATIONS
            || self.locations.iter().map(Vec::len).sum::<usize>() > MAX_DIGESTS
            || self.locations.iter().collect::<HashSet<_>>().len() != self.locations.len()
            || self.locations.iter().any(|chain| {
                chain.len() > MAX_RESUME_DEPTH || chain.iter().any(|digest| *digest == [0; 32])
            })
        {
            return Err(RESUME_ERR.into());
        }
        let mut used = HashSet::new();
        for pane in self.tabs.iter().chain(self.right.iter()) {
            if pane.history.is_empty()
                || pane.history.len() > MAX_NAV_HISTORY
                || pane.cursor >= pane.history.len()
                || pane.favorites.len() > MAX_BOOKMARKS
                || pane.favorites.iter().collect::<HashSet<_>>().len() != pane.favorites.len()
            {
                return Err(RESUME_ERR.into());
            }
            for index in pane.history.iter().chain(pane.favorites.iter()) {
                if *index >= self.locations.len() {
                    return Err(RESUME_ERR.into());
                }
                used.insert(*index);
            }
            if pane
                .favorites
                .iter()
                .any(|index| self.locations[*index].is_empty())
            {
                return Err(RESUME_ERR.into());
            }
        }
        // No unreferenced digest can cause additional metadata exploration.
        if used.len() != self.locations.len() {
            return Err(RESUME_ERR.into());
        }
        Ok(())
    }
    fn revision(&self) -> Result<SessionRevision, String> {
        let encoded = serde_json::to_vec(self).map_err(fail)?;
        let mut hash = Sha256::new();
        hash.update(b"df-fileforge-session-revision-v2\0");
        hash.update(encoded);
        Ok(SessionRevision(hash.finalize().into()))
    }
    fn preview(&self) -> Result<SessionPreview, String> {
        Ok(SessionPreview {
            layout: self.layout.clone(),
            history_entries: self
                .tabs
                .iter()
                .chain(self.right.iter())
                .map(|p| p.history.len())
                .collect(),
            favorite_entries: self
                .tabs
                .iter()
                .chain(self.right.iter())
                .map(|p| p.favorites.len())
                .collect(),
            revision: self.revision()?,
        })
    }
}
fn read(conn: &Connection) -> Result<Option<Document>, String> {
    let Some(payload) = read_payload(conn, RESUME_SPEC)? else {
        return Ok(None);
    };
    let doc: Document = serde_json::from_str(&payload).map_err(fail)?;
    doc.validate()?;
    Ok(Some(doc))
}
fn salt() -> Result<Fingerprint, String> {
    // SQLite's local randomness is used only as a pseudonymization salt,
    // not a secret key, authentication proof, or encryption.
    let conn = Connection::open_in_memory().map_err(fail)?;
    let bytes: Vec<u8> = conn
        .query_row("SELECT randomblob(32)", [], |row| row.get(0))
        .map_err(fail)?;
    bytes.try_into().map_err(fail)
}
fn store_pane(
    pane: &PaneSession<EntryRef>,
    capture: &mut impl FnMut(&Option<EntryRef>) -> Result<usize, String>,
) -> Result<StoredPane, String> {
    Ok(StoredPane {
        history: pane
            .history
            .iter()
            .map(&mut *capture)
            .collect::<Result<_, _>>()?,
        cursor: pane.cursor,
        favorites: pane
            .favorites
            .iter()
            .map(|reference| capture(&Some(reference.clone())))
            .collect::<Result<_, _>>()?,
    })
}
fn restore_pane(
    pane: &StoredPane,
    references: &[Option<EntryRef>],
) -> Result<PaneSession<EntryRef>, String> {
    let history = pane
        .history
        .iter()
        .map(|index| {
            references
                .get(*index)
                .cloned()
                .ok_or_else(|| RESUME_ERR.to_owned())
        })
        .collect::<Result<_, _>>()?;
    let favorites = pane
        .favorites
        .iter()
        .map(|index| {
            references
                .get(*index)
                .cloned()
                .flatten()
                .ok_or_else(|| RESUME_ERR.to_owned())
        })
        .collect::<Result<_, _>>()?;
    let restored = PaneSession {
        history,
        cursor: pane.cursor,
        favorites,
    };
    restored.validate()?;
    Ok(restored)
}

/// A newly selected catalog, committed only when every history and favorite
/// observation is fresh. Current pointers are derived conveniences for legacy
/// native callers, not independently persisted or authorized references.
pub struct RestoredSession {
    pub(crate) catalog: NativeCatalog,
    pub layout: SessionLayout,
    pub tabs: Vec<Option<EntryRef>>,
    pub right: Option<EntryRef>,
    pub tab_sessions: Vec<PaneSession<EntryRef>>,
    pub right_session: Option<PaneSession<EntryRef>>,
}

/// Native service only, deliberately not registered with Tauri. App directory
/// must be fixed by its future trusted native caller, never renderer input.
#[derive(Clone, Default)]
pub struct ResumeStore {
    lock: Arc<Mutex<()>>,
}
impl ResumeStore {
    /// Closed-root preview reads structural preferences and counts only.
    /// Reading a missing document makes no DB or directory and opens no catalog.
    pub fn preview_workspace(&self, app_dir: &Path) -> Result<Option<SessionPreview>, String> {
        let _lock = self.lock.lock().map_err(fail)?;
        let Some((conn, _guard)) = open(app_dir, false, false, RESUME_SPEC)? else {
            return Ok(None);
        };
        read(&conn)?.as_ref().map(Document::preview).transpose()
    }
    /// Fixture compatibility preview only; cannot be used to resume.
    #[cfg(test)]
    fn preview(&self, app_dir: &Path) -> Result<Option<SessionLayout>, String> {
        Ok(self
            .preview_workspace(app_dir)?
            .map(|preview| preview.layout))
    }
    /// Fixture compatibility only. Production entry points must receive the
    /// complete pane state rather than accidentally overwriting its history.
    #[cfg(test)]
    pub(crate) fn save_selected(
        &self,
        app_dir: &Path,
        catalog: &NativeCatalog,
        layout: SessionLayout,
        tabs: &[Option<EntryRef>],
        right: Option<EntryRef>,
    ) -> Result<(), String> {
        if layout.right_mode.is_none() && right.is_some() {
            return Err(RESUME_ERR.into());
        }
        let tabs = tabs
            .iter()
            .cloned()
            .map(PaneSession::single)
            .collect::<Vec<_>>();
        let right = layout
            .right_mode
            .is_some()
            .then(|| PaneSession::single(right));
        self.save_workspace(app_dir, catalog, layout, &tabs, right)
    }
    /// Snapshot a bounded workspace from the exact selected catalog only. All
    /// history/favorites are observed directory references and revalidated even
    /// when they are not current. No partial or truncated session is saved.
    pub fn save_workspace(
        &self,
        app_dir: &Path,
        catalog: &NativeCatalog,
        layout: SessionLayout,
        tabs: &[PaneSession<EntryRef>],
        right: Option<PaneSession<EntryRef>>,
    ) -> Result<(), String> {
        layout.validate()?;
        if tabs.len() != layout.tabs.len() || layout.right_mode.is_some() != right.is_some() {
            return Err(RESUME_ERR.into());
        }
        for pane in tabs.iter().chain(right.iter()) {
            pane.validate()?;
        }
        let _lock = self.lock.lock().map_err(fail)?;
        let salt = salt()?;
        let root = catalog.resume_root(&salt).map_err(fail)?;
        let mut captured = HashMap::<Option<EntryRef>, usize>::new();
        let mut locations = Vec::<Vec<Fingerprint>>::new();
        let mut digests = 0;
        let mut capture = |entry: &Option<EntryRef>| -> Result<usize, String> {
            if let Some(index) = captured.get(entry) {
                return Ok(*index);
            }
            if locations.len() >= MAX_LOCATIONS {
                return Err(RESUME_ERR.into());
            }
            let chain = catalog
                .capture_resume_location(&salt, &root, entry.as_ref())
                .map_err(fail)?;
            digests += chain.len();
            if digests > MAX_DIGESTS {
                return Err(RESUME_ERR.into());
            }
            let index = locations.len();
            locations.push(chain);
            captured.insert(entry.clone(), index);
            Ok(index)
        };
        let tab_chains = tabs
            .iter()
            .map(|pane| store_pane(pane, &mut capture))
            .collect::<Result<Vec<_>, _>>()?;
        let right_chain = right
            .as_ref()
            .map(|pane| store_pane(pane, &mut capture))
            .transpose()?;
        for (reference, index) in &captured {
            if catalog
                .capture_resume_location(&salt, &root, reference.as_ref())
                .map_err(fail)?
                != locations[*index]
            {
                return Err(RESUME_ERR.into());
            }
        }
        let doc = Document {
            version: DOCUMENT_VERSION,
            salt,
            root,
            layout,
            locations,
            tabs: tab_chains,
            right: right_chain,
        };
        doc.validate()?;
        let payload = serde_json::to_string(&doc).map_err(fail)?;
        if payload.len() > RESUME_PAYLOAD {
            return Err(RESUME_ERR.into());
        }
        let (mut conn, _guard) = open(app_dir, true, true, RESUME_SPEC)?.ok_or(ERR)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(fail)?;
        read(&tx)?; // No overwrite on corruption or unsupported document version.
        tx.execute("INSERT INTO layout VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",params![payload]).map_err(fail)?;
        tx.commit().map_err(fail)
    }
    /// A preview comparison witness and freshly selected catalog are both
    /// mandatory. No old catalogue or partially reconciled result survives a
    /// stale/corrupt/missing document or any invalid directory observation.
    pub fn restore_workspace(
        &self,
        app_dir: &Path,
        catalog: NativeCatalog,
        expected: &SessionRevision,
    ) -> Result<Option<RestoredSession>, String> {
        catalog.require_fresh_resume_scope().map_err(fail)?;
        let _lock = self.lock.lock().map_err(fail)?;
        let Some((conn, _guard)) = open(app_dir, false, false, RESUME_SPEC)? else {
            return Err(RESUME_ERR.into());
        };
        let doc = read(&conn)?.ok_or(RESUME_ERR)?;
        if doc.revision()? != *expected || catalog.resume_root(&doc.salt).map_err(fail)? != doc.root
        {
            return Err(RESUME_ERR.into());
        }
        drop(conn); // No SQLite connection held during bounded reconciliation.
        let references = doc
            .locations
            .iter()
            .map(|chain| {
                catalog
                    .resolve_resume_location(&doc.salt, &doc.root, chain)
                    .map_err(fail)
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (chain, reference) in doc.locations.iter().zip(&references) {
            if catalog
                .capture_resume_location(&doc.salt, &doc.root, reference.as_ref())
                .map_err(fail)?
                != *chain
            {
                return Err(RESUME_ERR.into());
            }
        }
        // Compare persisted state again after directory reconciliation. The
        // lock protects this store's clones; another process may still write.
        let Some((conn, _guard)) = open(app_dir, false, false, RESUME_SPEC)? else {
            return Err(RESUME_ERR.into());
        };
        if read(&conn)?.ok_or(RESUME_ERR)?.revision()? != *expected {
            return Err(RESUME_ERR.into());
        }
        let tab_sessions = doc
            .tabs
            .iter()
            .map(|pane| restore_pane(pane, &references))
            .collect::<Result<Vec<_>, _>>()?;
        let right_session = doc
            .right
            .as_ref()
            .map(|pane| restore_pane(pane, &references))
            .transpose()?;
        let tabs = tab_sessions
            .iter()
            .map(|pane| pane.current().cloned())
            .collect();
        let right = right_session
            .as_ref()
            .and_then(|pane| pane.current().cloned());
        Ok(Some(RestoredSession {
            catalog,
            layout: doc.layout,
            tabs,
            right,
            tab_sessions,
            right_session,
        }))
    }
    // Older native fixtures still exercise the same strict new contract; no
    // production method may bypass the comparison witness.
    #[cfg(test)]
    fn restore_selected(
        &self,
        app_dir: &Path,
        catalog: NativeCatalog,
    ) -> Result<Option<RestoredSession>, String> {
        let Some(preview) = self.preview_workspace(app_dir)? else {
            return Ok(None);
        };
        self.restore_workspace(app_dir, catalog, &preview.revision)
    }
    /// Clear only the separate valid resume row, not the layout, not files.
    /// A missing document creates nothing; unreadable/corrupt stays unchanged.
    pub fn clear(&self, app_dir: &Path) -> Result<(), String> {
        let _lock = self.lock.lock().map_err(fail)?;
        let Some((mut conn, _guard)) = open(app_dir, true, false, RESUME_SPEC)? else {
            return Ok(());
        };
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(fail)?;
        read(&tx)?;
        tx.execute("DELETE FROM layout WHERE id=1", [])
            .map_err(fail)?;
        tx.commit().map_err(fail)
    }
}

#[cfg(test)]
mod tests;
