//! Dormant native session persistence, separate from the existing layout DB.
//! No Tauri/renderer IPC, auto restore, plaintext paths, old EntryRefs, token,
//! permission, file content, operation intention or external service.
use super::{open, read_payload, SessionLayout, StoreSpec, ERR, VERSION};
use crate::fileforge::{
    resume::{Fingerprint, MAX_RESUME_DEPTH},
    NativeCatalog,
};
use diskforge_domain::fileforge::EntryRef;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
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
const RESUME_ERR: &str =
    "Session FileForge indisponible, modifiée ou hors de la racine fraîchement sélectionnée.";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    salt: Fingerprint,
    root: Fingerprint,
    layout: SessionLayout,
    tabs: Vec<Vec<Fingerprint>>,
    #[serde(deserialize_with = "required_optional_chain")]
    right: Option<Vec<Fingerprint>>,
}
fn required_optional_chain<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<Fingerprint>>, D::Error> {
    Option::<Vec<Fingerprint>>::deserialize(deserializer)
}
fn fail<T>(_: T) -> String {
    RESUME_ERR.into()
}
impl Document {
    fn validate(&self) -> Result<(), String> {
        self.layout.validate()?;
        if self.version != VERSION
            || self.salt == [0; 32]
            || self.root == [0; 32]
            || self.tabs.len() != self.layout.tabs.len()
            || self.right.is_some() != self.layout.right_mode.is_some()
            || self.tabs.iter().chain(self.right.iter()).any(|chain| {
                chain.len() > MAX_RESUME_DEPTH || chain.iter().any(|digest| *digest == [0; 32])
            })
        {
            return Err(RESUME_ERR.into());
        }
        Ok(())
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

/// The returned catalog is the independently selected *new* one. Old native
/// IDs were never serialized and no paths/fingerprints leave the native layer.
/// If any tab cannot be reconfirmed the entire new catalog is dropped, rather
/// than leaving a partial apparently restored selection.
pub struct RestoredSession {
    pub(crate) catalog: NativeCatalog,
    pub layout: SessionLayout,
    pub tabs: Vec<Option<EntryRef>>,
    pub right: Option<EntryRef>,
}

/// Native service only, deliberately not registered with Tauri. App directory
/// must be fixed by its future trusted native caller, never renderer input.
#[derive(Clone, Default)]
pub struct ResumeStore {
    lock: Arc<Mutex<()>>,
}
impl ResumeStore {
    /// A closed-root preview reports only presentation metadata. Reading a
    /// missing document makes no DB or directory and opens no catalog.
    pub fn preview(&self, app_dir: &Path) -> Result<Option<SessionLayout>, String> {
        let _lock = self.lock.lock().map_err(fail)?;
        let Some((conn, _guard)) = open(app_dir, false, false, RESUME_SPEC)? else {
            return Ok(None);
        };
        Ok(read(&conn)?.map(|doc| doc.layout))
    }
    pub fn save_selected(
        &self,
        app_dir: &Path,
        catalog: &NativeCatalog,
        layout: SessionLayout,
        tabs: &[Option<EntryRef>],
        right: Option<EntryRef>,
    ) -> Result<(), String> {
        layout.validate()?;
        if tabs.len() != layout.tabs.len() || (layout.right_mode.is_none() && right.is_some()) {
            return Err(RESUME_ERR.into());
        }
        let _lock = self.lock.lock().map_err(fail)?;
        let salt = salt()?;
        let root = catalog.resume_root(&salt).map_err(fail)?;
        // Deduplicate repeated tab locations, then independently reconfirm
        // every distinct location before writing. No broad volume scope.
        let mut captured = HashMap::<Option<EntryRef>, Vec<Fingerprint>>::new();
        let mut capture = |entry: &Option<EntryRef>| -> Result<Vec<Fingerprint>, String> {
            if let Some(chain) = captured.get(entry) {
                return Ok(chain.clone());
            }
            let chain = catalog
                .capture_resume_location(&salt, &root, entry.as_ref())
                .map_err(fail)?;
            captured.insert(entry.clone(), chain.clone());
            Ok(chain)
        };
        let tab_chains = tabs
            .iter()
            .map(&mut capture)
            .collect::<Result<Vec<_>, _>>()?;
        let right_chain = if layout.right_mode.is_some() {
            Some(capture(&right)?)
        } else {
            None
        };
        for (reference, expected) in &captured {
            if catalog
                .capture_resume_location(&salt, &root, reference.as_ref())
                .map_err(fail)?
                != *expected
            {
                return Err(RESUME_ERR.into());
            }
        }
        let doc = Document {
            version: VERSION,
            salt,
            root,
            layout,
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
        // Same no-overwrite-on-corruption contract as existing layout store.
        read(&tx)?;
        tx.execute("INSERT INTO layout VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",params![payload]).map_err(fail)?;
        tx.commit().map_err(fail)
    }
    /// Consume a freshly created catalog (trusted native chooser only). A
    /// stale root, partial or ambiguous location refuses the whole session.
    pub fn restore_selected(
        &self,
        app_dir: &Path,
        catalog: NativeCatalog,
    ) -> Result<Option<RestoredSession>, String> {
        catalog.require_fresh_resume_scope().map_err(fail)?;
        let _lock = self.lock.lock().map_err(fail)?;
        let Some((conn, _guard)) = open(app_dir, false, false, RESUME_SPEC)? else {
            return Ok(None);
        };
        let Some(doc) = read(&conn)? else {
            return Ok(None);
        };
        drop(conn); // No DB held while performing the bounded metadata reconciliation.
        if catalog.resume_root(&doc.salt).map_err(fail)? != doc.root {
            return Err(RESUME_ERR.into());
        }
        let mut reconciled = HashMap::<Vec<Fingerprint>, Option<EntryRef>>::new();
        let mut resolve = |chain: &Vec<Fingerprint>| -> Result<Option<EntryRef>, String> {
            if let Some(found) = reconciled.get(chain) {
                return Ok(found.clone());
            }
            let fresh = catalog
                .resolve_resume_location(&doc.salt, &doc.root, chain)
                .map_err(fail)?;
            reconciled.insert(chain.clone(), fresh.clone());
            Ok(fresh)
        };
        let tabs = doc
            .tabs
            .iter()
            .map(&mut resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let right = doc.right.as_ref().map(&mut resolve).transpose()?.flatten();
        for (chain, reference) in &reconciled {
            if catalog
                .capture_resume_location(&doc.salt, &doc.root, reference.as_ref())
                .map_err(fail)?
                != *chain
            {
                return Err(RESUME_ERR.into());
            }
        }
        Ok(Some(RestoredSession {
            catalog,
            layout: doc.layout,
            tabs,
            right,
        }))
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
