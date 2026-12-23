# P07-014 — Prévalidation du scanner V0.1

**État : prévalidation backend uniquement, jalon non clôturé.** Le développeur doit reproduire les tests sur sa machine Windows ARM64 et valider le parcours via l'application. L'écran des volumes et le branchement du scanner par une sélection native explicite restent des points distincts (frontend P07-010). Aucun tag V0.1 n'est créé ici.

Environnement de vérification : Linux x86_64, utilisateur non privilégié (UID 1000), Git 2.56.1, Rust stable 1.100.1, Cargo 1.100.1. Compilation croisée avec la cible Rust aarch64-pc-windows-msvc (pas d'exécution Windows).

| Vérification | Résultat observé |
|---|---|
| Tests mini-exercice | 2/2 réussis |
| Tests domaine | 6/6 réussis |
| Tests scanner unitaires | 4/4 réussis |
| Tests scanner d'intégration Linux | 11/11 réussis |
| Contrats fixtures Python | 1/1 réussi |
| Formatage Rust (4 manifests) | réussi |
| Compilation croisée des tests scanner Windows ARM64 | réussie, exécution non vérifiée |
| Lecture du manifeste Tauri verrouillé | réussie, ne constitue pas un build desktop |

**Total : 23 tests Rust et 1 test de contrat Python réussis**, aucun échec. La CI a été complétée pour exécuter le scanner sur Linux et Windows ARM64 ; le résultat du pipeline distant reste à vérifier après publication.

## Cas du scanner

| Entrée et action | Attendu | Observé |
|---|---|---|
| Trois fichiers de 3, 5 et 7 octets, sous-dossier et nom Unicode | 15 octets et éléments lisibles | 15 octets ; contenu témoin préservé |
| Token annulé avant démarrage | Aucun fichier parcouru | état Cancelled, liste vide |
| Annulation après une unité de travail simulée | Arrêt coopératif et conservation des résultats précédents | état Cancelled, rapport partiel |
| Limite d'entrées, profondeur ou durée | Arrêt borné, aucune fausse déclaration de total | Rapport incomplet ; totaux complets absents |
| Chemin relatif, fichier comme racine, dossier système | Refus explicite | Trois refus |
| Dossier de test en mode 000 sous utilisateur standard | Signaler accès refusé et conserver les voisins | Refus réellement observé ; autres fichiers totalisant 15 octets |
| Lien circulaire, dossier extérieur, lien de fichier et lien cassé | Ne pas suivre les quatre liens | Quatre omissions signalées ; total observé 15 octets, sans boucle |
| Racine ou composant parent symbolique | Refus | Aucun fichier parcouru |
| Fichier creux synthétique de 8 MiB | Distinguer longueur et allocation | 8 388 608 octets logiques, 0 octet alloué observé sous Linux |
| Deux liens physiques d'un fichier de 3 octets | 6 octets logiques et allocation comptée une seule fois | Confirmé ; deux chemins signalés |
| Dépassement ou incohérence d'identité simulés | Taille inconnue | None |
| Jonction Windows cyclique, tailles allouées inconnues Windows | Ne pas suivre ; ne pas inventer d'allocation | Tests compilés, non exécutés |
| Masques Windows SYSTEM et REPARSE_POINT, fichier système/lien de fichier synthétiques | Exclure avant ajout des entrées ou allocations | Test unitaire des masques réussi ; intégrations Windows compilées, non exécutées |

Les tests Unix de liens et de permissions sont de vrais accès à des répertoires temporaires **fictifs**, pas des scans de fichiers personnels. Les tests de cancellation/dépassement du domaine incluent des états simulés explicitement signalés. Aucun accès privilégié ni opération de transfert/destruction n'a été exécuté.

## Commandes de reproduction

```sh
cargo test --locked --manifest-path exercises/size-demo/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml -- --nocapture
cargo fmt --manifest-path crates/diskforge-scanner/Cargo.toml -- --check
cargo check --locked --tests --target aarch64-pc-windows-msvc --manifest-path crates/diskforge-scanner/Cargo.toml
python tests/fixtures/integrations/check_fixtures.py
```

Sous Windows, le test local du scanner doit inclure la jonction temporaire et confirmer que la taille logique est exacte. L'allocation NTFS reste explicitement inconnue à ce stade. Une fois les prérequis Tauri installés, le build natif et la visite de l'interface restent à valider séparément. N'ouvrez pas le scan à un chemin arbitraire depuis le renderer : une future commande devra gérer une sélection native explicite.

## Décision de jalon (développeur)

- [ ] Rejouer les tests Windows ARM64 sur des données de test.
- [ ] Vérifier le pipeline distant et le build de l'application.
- [ ] Valider l'écran volumes et la sélection explicite du dossier.
- [ ] Constater le total attendu et l'absence de boucle depuis le parcours utilisateur.
- [ ] Décider du Go/No-go, de la clôture du sprint et du tag V0.1.

Ne pas publier le tag V0.1 tant que ces validations restent ouvertes.

## Correctif suite à la revue P07-011

Le filtre initial Windows ne contrôlait les attributs natifs SYSTEM et REPARSE_POINT que sur les handles de répertoires. Le correctif les consulte désormais directement via les métadonnées no-follow de **chaque** entrée, avant son ajout à l'inventaire et au calcul des tailles. Une entrée système est exclue ; un point de réanalyse est signalé comme lien ignoré. Le contrôle complémentaire du handle de répertoire après ouverture est conservé. Aucune ouverture du contenu de fichiers n'est nécessaire. L'intégration Windows crée un fichier SYSTEM synthétique, et un lien de fichier si les droits de création le permettent ; ces tests sont compilés pour ARM64 mais doivent encore être exécutés sur Windows. Source : cap-fs-ext 4.0.3, trait [OsMetadataExt](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/), ainsi que [File Attribute Constants (Microsoft)](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants).

La CI Linux appelle aussi `npm run test:frontend --if-present` pour les futurs tests du frontend P07-010 ; la copie backend ne contient pas encore ce script et n'annonce donc aucun résultat de ces tests.
