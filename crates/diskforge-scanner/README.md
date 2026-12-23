# Scanner natif (P07-011)

Ce crate Rust collecte uniquement des métadonnées de fichiers sous un dossier choisi. Aucun contenu n'est ouvert, écrit ou supprimé. Il reste inaccessible au renderer : le futur point d'entrée Tauri devra utiliser une boîte de sélection native et l'autorisation explicite du dossier, pas une chaîne arbitraire reçue du frontend.

- `start_scan(PathBuf, ScanLimits, CancellationToken)` lance un worker indépendant ; annuler via un clone du token, puis récupérer le rapport en rejoignant le worker. `scan_selected_directory` est sa variante synchrone.
- Les limites bornent le nombre d'entrées, la profondeur et le temps écoulé ; défauts 100 000 entrées, 64 niveaux, 120 s. Les appels OS bloquants ne peuvent être interrompus immédiatement : annulation et délai sont coopératifs.
- Le rapport contient un état, un drapeau `complete`, des entrées et les causes d'incomplétude. Ne pas traiter une somme partielle comme un total du disque.
- Les chemins relatifs, racines entières et principaux dossiers système sont refusés ; la traversée s'effectue à partir de handles avec ouverture des composants sans suivi de liens via `cap-std` / `cap-fs-ext`. Windows : les points de réanalyse répertoire et attributs système sont vérifiés sur le handle avant énumération. Les entrées non UTF-8 sont explicitement omises. Cette politique constitue une base conservatrice, pas une frontière d'autorisation complète ; aucune élévation de privilèges.
- Les tailles logiques des fichiers ordinaires sont en octets ; les tailles des répertoires ne sont pas inventées.

```sh
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml
cargo fmt --manifest-path crates/diskforge-scanner/Cargo.toml -- --check
```

Dépendances verrouillées (cap-std et cap-fs-ext 4.0.3). Sources officielles : [API Dir](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html), [DirExt](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/trait.DirExt.html), [Rust Windows MetadataExt](https://doc.rust-lang.org/stable/std/os/windows/fs/trait.MetadataExt.html). Les tests utilisent uniquement des répertoires temporaires synthétiques.
