# Scanner natif (P07-011)

Ce crate Rust collecte uniquement des métadonnées de fichiers sous un dossier choisi. Aucun contenu n'est ouvert, écrit ou supprimé. Il reste inaccessible au renderer : le futur point d'entrée Tauri devra utiliser une boîte de sélection native et l'autorisation explicite du dossier, pas une chaîne arbitraire reçue du frontend.

- `start_scan(PathBuf, ScanLimits, CancellationToken)` lance un worker indépendant ; annuler via un clone du token, puis récupérer le rapport en rejoignant le worker. `scan_selected_directory` est sa variante synchrone.
- Les limites bornent le nombre d'entrées, la profondeur et le temps écoulé ; défauts 100 000 entrées, 64 niveaux, 120 s. Les appels OS bloquants ne peuvent être interrompus immédiatement : annulation et délai sont coopératifs.
- Le rapport contient un état, un drapeau `complete`, des entrées et les causes d'incomplétude. Ne pas traiter une somme partielle comme un total du disque.
- Les chemins relatifs, racines entières et principaux dossiers système sont refusés ; la traversée s'effectue à partir de handles avec ouverture des composants sans suivi de liens via `cap-std` / `cap-fs-ext`. Windows : les attributs système et points de réanalyse de chaque fichier ou dossier sont refusés à partir des métadonnées sans suivi, avant enregistrement. La vérification est répétée sur le handle des répertoires avant énumération. Les entrées non UTF-8 sont explicitement omises. Cette politique constitue une base conservatrice, pas une frontière d'autorisation complète ; aucune élévation de privilèges.
- Les tailles logiques des fichiers ordinaires sont en octets ; les tailles des répertoires ne sont pas inventées.

```sh
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml
cargo fmt --manifest-path crates/diskforge-scanner/Cargo.toml -- --check
```

Dépendances verrouillées (cap-std et cap-fs-ext 4.0.3). Sources officielles : [API Dir](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html), [DirExt](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/trait.DirExt.html), [Rust Windows MetadataExt](https://doc.rust-lang.org/stable/std/os/windows/fs/trait.MetadataExt.html). Les tests utilisent uniquement des répertoires temporaires synthétiques.

## P07-012 — Accès, liens et boucles

Un accès refusé ou une entrée disparue est distingué d'une erreur de lecture générique. Une branche inaccessible ne bloque pas ses voisines ; un échec d'énumération de la racine fait échouer le scan. Les chemins liés ne sont jamais résolus vers leur cible : les métadonnées sont lues sans suivi, l'ouverture de répertoire est faite sans suivi et les points de réanalyse répertoire sont vérifiés sur le handle Windows avant énumération. Sur Unix, les couples périphérique/inode des répertoires évitent de revisiter un répertoire et les changements de périphérique sous la racine choisie sont exclus. Un lien ou un autre élément omis rend le rapport incomplet.

Tests : chemin parent symbolique, boucle, lien vers un dossier extérieur, lien de fichier et lien cassé ; mode 000 sur dossier et lecture des voisins (Unix sans privilège) ; jonction cyclique dans un dossier temporaire sous Windows (test prévu pour le runner Windows, non exécuté dans le cloud Linux). Aucune garantie de capture cohérente en cas de modification concurrente du contenu du dossier : le rapport décrit les métadonnées observées et signale les erreurs rencontrées.

## P07-013 — Taille logique et allocation

`Entry.size` reste la longueur logique en octets pour chaque fichier ordinaire. `ScanReport.allocations` associe à ces entrées les tailles allouées et le nombre de liens physiques si disponibles. Sur Unix, les blocs occupés viennent de `MetadataExt::blocks() * 512` (multiplication contrôlée), et les blocs d'un même couple périphérique/inode ne sont comptés qu'une fois même si plusieurs liens physiques existent. Une observation incohérente du même inode ou un dépassement produit une valeur inconnue.

`report.sizes()` distingue les valeurs observées (éventuellement partielles) des totaux du dossier (uniquement si le parcours a réussi et est complet). Les sommes sont vérifiées ; une valeur inconnue reste `None`. Le nombre de chemins partageant des liens physiques est un avertissement, jamais une estimation de l'espace récupérable.

Sur Windows ARM64 la taille logique est calculée, mais l'allocation et le nombre de liens physiques restent inconnus : une API de métadonnées Windows dédiée, avec garantie de non-suivi et vérification sur NTFS, sera nécessaire pour gérer les fichiers compressés et creux. Pas de substitution taille logique = taille réelle. Même sous Unix, les blocs observés ne comprennent pas les métadonnées globales du volume ; des instantanés, reflinks, autres liens ou compression peuvent modifier l'espace réellement libérable. Aucune suppression, même pour les tests de l'application.

Source : [Rust Unix MetadataExt](https://doc.rust-lang.org/stable/std/os/unix/fs/trait.MetadataExt.html) / [cap_std Metadata](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Metadata.html). Tests Linux : fichier creux synthétique de 8 388 608 octets logiques, 0 octet alloué observé ; un fichier de 3 octets avec deux chemins physiques a 6 octets logiques, mais une seule allocation observée ; rapport partiel sans total.
