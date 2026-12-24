// Exercice pédagogique P14-004 (#139) : comparaison pure de données artificielles.
// Aucun fichier, socket, hash réel, IPC, écriture, plan d'opération ni autorisation.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Version {
    // Stamp pédagogique fictif, ni hash réel ni identité/autorisation de fichier.
    stamp: u32,
    bytes: u64,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    id: u32, // Identifiant numérique abstrait, jamais un chemin.
    version: Version,
}

#[derive(Debug)]
struct Manifest {
    complete: bool,
    entries: Vec<Entry>,
}

// Ici, seulement des étiquettes d'explication. Aucune opération n'est produite.
#[derive(Debug, PartialEq, Eq)]
enum Finding {
    Identical,
    ConcurrentChange,
    ReviewOneChange,
    ReviewUnknown,
    ReviewMissing,
}

fn index(manifest: &Manifest) -> Result<BTreeMap<u32, Version>, &'static str> {
    if !manifest.complete {
        return Err("manifeste incomplet : aucune conclusion");
    }
    let mut result = BTreeMap::new();
    for entry in &manifest.entries {
        if entry.id == 0 || entry.version.stamp == 0 {
            return Err("identifiant ou version invalide");
        }
        if result.insert(entry.id, entry.version).is_some() {
            return Err("identifiant dupliqué");
        }
    }
    Ok(result)
}

fn classify(
    base: Option<Version>,
    a: Option<Version>,
    b: Option<Version>,
) -> Result<Finding, &'static str> {
    // For one abstract ID, a same stamp with different sizes is contradictory.
    // Versions are simulated tokens and never treated as proof of real content.
    let known = [base, a, b];
    for x in known.iter().flatten() {
        for y in known.iter().flatten() {
            if x.stamp == y.stamp && x.bytes != y.bytes {
                return Err("version contradictoire");
            }
        }
    }
    match (base, a, b) {
        (_, Some(left), Some(right)) if left == right => Ok(Finding::Identical),
        (_, None, _) | (_, _, None) => Ok(Finding::ReviewMissing),
        (None, Some(_), Some(_)) => Ok(Finding::ReviewUnknown),
        (Some(previous), Some(left), Some(right)) => {
            if left == previous || right == previous {
                Ok(Finding::ReviewOneChange)
            } else {
                Ok(Finding::ConcurrentChange)
            }
        }
    }
}

fn compare(
    base: &Manifest,
    a: &Manifest,
    b: &Manifest,
) -> Result<Vec<(u32, Finding)>, &'static str> {
    let base = index(base)?;
    let a = index(a)?;
    let b = index(b)?;
    let ids: BTreeSet<_> = base
        .keys()
        .chain(a.keys())
        .chain(b.keys())
        .copied()
        .collect();
    ids.into_iter()
        .map(|id| {
            classify(
                base.get(&id).copied(),
                a.get(&id).copied(),
                b.get(&id).copied(),
            )
            .map(|finding| (id, finding))
        })
        .collect()
}

fn entry(id: u32, stamp: u32, bytes: u64) -> Entry {
    Entry {
        id,
        version: Version { stamp, bytes },
    }
}

fn complete(entries: Vec<Entry>) -> Manifest {
    Manifest {
        complete: true,
        entries,
    }
}

fn fixture() -> (Manifest, Manifest, Manifest) {
    (
        complete(vec![entry(1, 1, 12), entry(2, 1, 18), entry(3, 1, 30)]),
        complete(vec![entry(1, 1, 12), entry(2, 2, 20), entry(3, 2, 31)]),
        complete(vec![entry(1, 1, 12), entry(2, 3, 21), entry(3, 1, 30)]),
    )
}

fn main() -> Result<(), &'static str> {
    let (base, a, b) = fixture();
    for (id, finding) in compare(&base, &a, &b)? {
        let label = match finding {
            Finding::Identical => "identique, rien à proposer",
            Finding::ConcurrentChange => "conflit, conserver les deux",
            Finding::ReviewOneChange => "changement unilatéral à examiner",
            Finding::ReviewUnknown => "base inconnue, examen nécessaire",
            Finding::ReviewMissing => "entrée manquante, aucune suppression",
        };
        println!("ID {id} : {label}");
    }
    println!("Dry-run pédagogique : 0 opération exécutée.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_matches_the_objective() {
        let (base, a, b) = fixture();
        assert_eq!(
            compare(&base, &a, &b),
            Ok(vec![
                (1, Finding::Identical),
                (2, Finding::ConcurrentChange),
                (3, Finding::ReviewOneChange)
            ])
        );
    }

    #[test]
    fn identical_manifests_only_identical_findings() {
        let (_, a, _) = fixture();
        assert!(compare(&a, &a, &a)
            .unwrap()
            .iter()
            .all(|(_, v)| *v == Finding::Identical));
    }

    #[test]
    fn complete_missing_never_proposes_a_delete() {
        let base = complete(vec![entry(1, 1, 12)]);
        let left = complete(vec![]);
        let right = complete(vec![entry(1, 2, 13)]);
        assert_eq!(
            compare(&base, &left, &right),
            Ok(vec![(1, Finding::ReviewMissing)])
        );
    }

    #[test]
    fn different_versions_without_base_are_unknown() {
        let base = complete(vec![]);
        let left = complete(vec![entry(1, 2, 12)]);
        let right = complete(vec![entry(1, 3, 12)]);
        assert_eq!(
            compare(&base, &left, &right),
            Ok(vec![(1, Finding::ReviewUnknown)])
        );
    }

    #[test]
    fn incomplete_manifest_refused() {
        let (base, mut a, b) = fixture();
        a.complete = false;
        assert_eq!(
            compare(&base, &a, &b),
            Err("manifeste incomplet : aucune conclusion")
        );
    }

    #[test]
    fn duplicate_id_refused() {
        let (base, mut a, b) = fixture();
        a.entries.push(entry(1, 2, 14));
        assert_eq!(compare(&base, &a, &b), Err("identifiant dupliqué"));
    }

    #[test]
    fn contradictory_stamp_refused_even_for_base() {
        let base = complete(vec![entry(1, 1, 12)]);
        let left = complete(vec![entry(1, 1, 13)]);
        let right = complete(vec![entry(1, 2, 14)]);
        assert_eq!(compare(&base, &left, &right), Err("version contradictoire"));
    }

    #[test]
    fn stable_order_independent_of_entry_order() {
        let (base, mut a, b) = fixture();
        let initial = compare(&base, &a, &b);
        a.entries.reverse();
        assert_eq!(compare(&base, &a, &b), initial);
    }
}
