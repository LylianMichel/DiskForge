//! Narrow native operations. A name is a single validated component, never a path.
//! Only the native dialog in Rust may confirm an exact prepared operation.
use crate::fileforge_live::EntryReference;
use diskforge_domain::fileforge::{ChildName, Identifier};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NativeEditRequest {
    CreateDirectory {
        root_id: String,
        parent: Option<EntryReference>,
        name: String,
    },
    Rename {
        root_id: String,
        entry: EntryReference,
        name: String,
    },
    MoveFile {
        root_id: String,
        entry: EntryReference,
        destination_parent: Option<EntryReference>,
        name: String,
    },
}
impl NativeEditRequest {
    pub(crate) fn root_id(&self) -> &str {
        match self {
            Self::CreateDirectory { root_id, .. }
            | Self::Rename { root_id, .. }
            | Self::MoveFile { root_id, .. } => root_id,
        }
    }
    pub(crate) fn validated_name(&self) -> Result<ChildName, String> {
        let id = self.root_id();
        Identifier::new(id).map_err(|_| "Racine invalide.")?;
        let (reference, destination, name) = match self {
            Self::CreateDirectory { parent, name, .. } => (parent.as_ref(), None, name),
            Self::Rename { entry, name, .. } => (Some(entry), None, name),
            Self::MoveFile {
                entry,
                destination_parent,
                name,
                ..
            } => (Some(entry), destination_parent.as_ref(), name),
        };
        for r in [reference, destination].into_iter().flatten() {
            if r.root_id != id || Identifier::new(&r.id).is_err() {
                return Err("Référence hors de la racine sélectionnée.".into());
            }
        }
        ChildName::new(name).map_err(|_| "Nom de fichier ou dossier non autorisé.".into())
    }
}
#[derive(Debug)]
pub struct EditPreview {
    pub(crate) source: Option<String>,
    pub(crate) destination: String,
    pub(crate) moving: bool,
}
impl EditPreview {
    pub fn text(&self) -> String {
        match &self.source {
            Some(source) if self.moving => format!(
                "Déplacer exactement ce fichier :\n{source}\n\nVers :\n{}\n\nLe fichier quittera son dossier actuel ; même volume NTFS, aucun écrasement ni copie suivie de suppression.",
                self.destination
            ),
            Some(source) => format!(
                "Renommer exactement :\n{source}\n\nVers :\n{}\n\nAucun écrasement ni suppression ; même dossier.",
                self.destination
            ),
            None => format!(
                "Créer un nouveau dossier vide :\n{}\n\nAucun écrasement ni suppression.",
                self.destination
            ),
        }
    }
}
#[derive(Debug, Serialize)]
pub struct NativeEditResult {
    pub root_id: String,
    pub status: &'static str,
    pub selection_revoked: bool,
    pub message: &'static str,
}
