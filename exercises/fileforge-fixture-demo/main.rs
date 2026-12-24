// Exercice pédagogique P11-004. Métadonnées entièrement fictives en mémoire.
// Aucune lecture/écriture de fichiers, aucune commande Tauri ou opération disque.

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: &'static str,
    bytes: u64,
    extension: &'static str,
}

fn filter_extension<'a>(
    entries: &'a [Entry],
    extension: &str,
) -> Result<Vec<&'a Entry>, &'static str> {
    if extension.is_empty() || !extension.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("extension invalide");
    }
    let mut results: Vec<_> = entries
        .iter()
        .filter(|entry| entry.extension.eq_ignore_ascii_case(extension))
        .collect();
    results.sort_by_key(|entry| entry.name);
    Ok(results)
}

fn total_bytes(entries: &[&Entry]) -> Result<u64, &'static str> {
    entries.iter().try_fold(0u64, |sum, entry| {
        sum.checked_add(entry.bytes)
            .ok_or("taille totale trop grande")
    })
}

fn fixture() -> [Entry; 3] {
    [
        Entry {
            name: "cours.txt",
            bytes: 12,
            extension: "txt",
        },
        Entry {
            name: "image.png",
            bytes: 30,
            extension: "png",
        },
        Entry {
            name: "notes.txt",
            bytes: 18,
            extension: "txt",
        },
    ]
}

fn main() -> Result<(), &'static str> {
    let entries = fixture();
    let results = filter_extension(&entries, "txt")?;
    println!(
        "{} résultat(s), {} octets",
        results.len(),
        total_bytes(&results)?
    );
    for entry in results {
        println!("{} : {} octets", entry.name, entry.bytes);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_filters_and_totals_fixture() {
        let entries = fixture();
        let results = filter_extension(&entries, "txt").unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name, "cours.txt");
        assert_eq!(results[1].name, "notes.txt");
        assert_eq!(total_bytes(&results), Ok(30));
    }

    #[test]
    fn extension_case_insensitive_and_ordered() {
        let mut entries = fixture();
        entries.reverse();
        assert_eq!(
            filter_extension(&entries, "TXT").unwrap()[0].name,
            "cours.txt"
        );
    }

    #[test]
    fn unknown_extension_returns_empty() {
        let entries = fixture();
        let results = filter_extension(&entries, "md").unwrap();
        assert!(results.is_empty());
        assert_eq!(total_bytes(&results), Ok(0));
    }

    #[test]
    fn invalid_extension_refused() {
        let entries = fixture();
        for invalid in ["", "../txt", "*.txt", "txt\n", "txt "] {
            assert_eq!(
                filter_extension(&entries, invalid),
                Err("extension invalide")
            );
        }
    }

    #[test]
    fn overflow_refused() {
        let big = Entry {
            name: "big",
            bytes: u64::MAX,
            extension: "txt",
        };
        let one = Entry {
            name: "one",
            bytes: 1,
            extension: "txt",
        };
        assert_eq!(total_bytes(&[&big, &one]), Err("taille totale trop grande"));
    }
}
