# Raccordement natif P07-014

Le frontend natif appelle quatre commandes Rust ; aucun chemin n’est reçu du renderer. Le chemin utilisé pour scanner vient exclusivement du dialogue de sélection de dossier natif via le plugin officiel Tauri Dialog 2.9. Le dialogue et la validation tournent hors du thread d’interface ; la collecte utilise le worker Rust existant. Les permissions de la capacité principale restent vides (aucune permission dialog/FS côté JavaScript). Les versions exactes des dépendances sont verrouillées.

## Contrat et limites

- `list_native_volumes` : métadonnées des lecteurs locaux. Windows utilise les API Win32 GetLogicalDrives, GetDriveTypeW, QueryDosDeviceW, GetVolumeInformationW et GetDiskFreeSpaceExW ; pas de SMART, d’analyse disque, ni de contenu. Seuls les lecteurs fixes/amovibles identifiés comme vrais volumes locaux sont admis. Le type SSD/HDD reste inconnu sous Windows, non déduit du type de lecteur. La taille disponible est l'espace disponible à l'utilisateur courant.
- `choose_and_start_scan` : résultat `{scan_id, root}` après sélection et validation, ou `null` après annulation. Chemin non reçu de JavaScript. Refus des racines entières et des chemins relatifs, réseau/UNC, périphériques, lecteurs mappés et alias DOS, ainsi que des dossiers système/liens refusés par le moteur. Linux refuse les racines de montage et les types inconnus/réseau via les métadonnées du noyau ; les autres systèmes ne sont pas validés pour le scan natif.
- `scan_snapshot` avec `scanId` numérique : état, compteurs, tailles observées (totaux partiels si `complete=false`), échantillons de 100 entrées et 100 erreurs au maximum. Taille non représentable en nombre sûr JavaScript = inconnue et erreur explicite. Taille réelle Windows = inconnue. Tant que le worker tourne, les compteurs restent à zéro et les tailles inconnues ; aucun faux progrès.
- `cancel_native_scan` avec `scanId` : annulation coopérative ; attente de l’état terminal via polling. Une erreur est renvoyée si l'identifiant est inconnu. Une sélection ou un worker à la fois, mutex en échec fermé. Après un nouveau départ, le dernier résultat est supprimé de l'état. Aucun log, fichier, export ou télémétrie de chemin ; l'état en mémoire disparaît à la fermeture de l'application.

Le moteur contrôle à nouveau le dossier avant de l'énumérer, sans suivre les liens à chaque composant. Aucun transfert, contenu de fichier, suppression ou accès privilégié. Les changements de montage concurrents et l'I/O OS bloquante ne sont pas une capture atomique : l'annulation est coopérative et le scan ne constitue pas un outil de confinement général.

Sources : [Tauri Dialog Rust](https://docs.rs/tauri-plugin-dialog/2.9.0/tauri_plugin_dialog/struct.FileDialogBuilder.html), [GetDriveTypeW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-getdrivetypew), [GetDiskFreeSpaceExW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw), [sysinfo](https://docs.rs/sysinfo/0.40.5/sysinfo/struct.Disks.html).

## Vérification observée dans le cloud

Linux x86_64, Rust/Cargo 1.100.1.
- `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml` : **5 tests sur 5 réussis** (scan réel d'un fichier fictif de 3 octets, sélection exclusive/annulation du dialogue, chemins refusés et IDs, nettoyage de l'ancien résultat, 100 éléments maximum et limites JS, état empoisonné).
- `cargo check --locked --tests --target aarch64-pc-windows-msvc --manifest-path crates/diskforge-native/Cargo.toml` : réussi (compilation croisée, pas d’exécution native).
- Le build et l'essai de la boîte de sélection Tauri Windows ARM64 ainsi que le parcours depuis le vrai frontend restent à vérifier dans la CI puis sur la machine cible. Aucune lecture des fichiers personnels n’a été effectuée dans les tests.

Valider sur Windows avec un dossier fictif choisi via le dialogue : ouvrir, annuler, sélectionner, vérifier 3 octets et un ID, annuler un scan puis relancer. Ne pas clôturer le jalon V0.1 ni annoncer une version opérationnelle avant vérification native.
