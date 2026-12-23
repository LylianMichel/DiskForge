//! Préfiltrage de doublons sur métadonnées uniquement.
use crate::{DomainError, Entry, EntryKind};
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path};

/// Des candidats de taille identique, pas encore des doublons confirmés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateGroup {
    pub size: u64,
    pub files: Vec<Entry>,
}

/// Ne lit aucun fichier et ne déduit aucun espace récupérable.
/// Les chemins uniques doivent appartenir à la racine du scan ; le futur
/// lecteur devra en plus revalider la sécurité et les métadonnées sur disque.
/// Les tailles inconnues et les entrées non ordinaires sont écartées.
/// Les groupes sont ordonnés par taille décroissante puis chemins croissants.
/// Les fichiers vides restent des candidats (0 octet récupérable).
pub fn group_duplicate_candidates(
    root: &Path,
    entries: &[Entry],
) -> Result<Vec<CandidateGroup>, DomainError> {
    if root.as_os_str().is_empty()
        || root
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(DomainError::InvalidPath);
    }
    let mut groups = BTreeMap::<u64, Vec<&Entry>>::new();
    let mut seen = HashSet::<&Path>::new();
    for entry in entries {
        let path = Path::new(&entry.path);
        let relative = path
            .strip_prefix(root)
            .map_err(|_| DomainError::InvalidPath)?;
        if entry.path.trim().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || (relative.as_os_str().is_empty() && entry.kind != EntryKind::Directory)
            || !seen.insert(path)
        {
            return Err(DomainError::InvalidPath);
        }
        if entry.kind == EntryKind::File {
            if let Some(size) = entry.size {
                groups.entry(size).or_default().push(entry);
            }
        }
    }
    Ok(groups
        .into_iter()
        .rev()
        .filter_map(|(size, mut files)| {
            if files.len() < 2 {
                return None;
            }
            files.sort_by(|a, b| a.path.cmp(&b.path));
            Some(CandidateGroup {
                size,
                files: files.into_iter().cloned().collect(),
            })
        })
        .collect())
}
