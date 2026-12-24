# DFU-007 — Scanner et index partagés

## Contrat natif

Le socle Ultimate conserve un seul `NativeScanState` géré par Tauri, le worker
de `diskforge-scanner` et le cache SQLite historique. `ScanIndexData` rassemble
les lignes de fichiers et dossiers dérivées d'un rapport. Les agrégats, limites
et projection JSON préexistants sont conservés sans second scan ni second
index. L'état remplace index et snapshot sous le même mutex.
Les doublons continuent de consommer les lignes du même index, avec leurs
contrôles historiques de scan frais.

```text
Dialogue natif → SelectionPermit → worker scanner
       ↓                           ↓
  contrôle des chemins     NativeScanState (mutex)
                             snapshot + index
                               ↓            ↓
                    ScanIndexReader     cache SQLite
                     agrégats / pages   save/load/clear
                          ↑
                  DiskForge + futurs modules
                  (métadonnées uniquement)
```

- `state.index_reader()` fournit une vue Rust en lecture seule sur le même état.
  `snapshot(scan_id)` et `files(scan_id, sort, page, large_only, filters)` n'ouvrent
  aucun fichier, ne commencent aucun scan et ne découvrent aucun dossier.
- Les commandes historiques appellent les mêmes projections; pas d'IPC, sérialisation,
  schéma SQL, dépendance ni format de rapport nouveau.
- Un identifiant de scan obsolète ou inconnu est refusé. Un scan en cours renvoie
  son snapshot en cours, pas les pages d'un scan précédent.
- Le lecteur ne représente pas une autorisation d'ouvrir, hacher ou déplacer un
  fichier. Les consommateurs doivent examiner le statut, `complete` et `cached`.
  Un rapport partiel ou ancien reste indicatif; aucun module ne peut en déduire
  un consentement pour relire ou modifier les chemins.
- Les contrôles historiques de sélection par dialogue natif et de validation du
  dossier restent inchangés. DFU-006 (#81) centralise les chemins séparément;
  ce ticket ne remplace ni n'affaiblit aucune validation.
- L'annulation garde le token et le worker existants. Un rapport annulé ne peut
  pas être enregistré en cache ni utilisé pour lancer la vérification des doublons.
- Le cache appartient au dossier de données de l'application. L'effacement
  transactionnel invalide les données persistées, sans retirer le rapport affiché
  de la mémoire, comme l'indique UI DiskForge aujourd'hui. Le rapport chargé du
  cache reste marqué `cached`; une nouvelle sélection invalide l'ancienne génération.
  Une erreur de validation du cache ne doit jamais remplacer l'état courant.

## Validation

Tests Rust sur fixtures synthétiques seulement; aucun disque utilisateur.
Le test `dfu_007_baseline` utilise exclusivement l'API historique afin d'être
exécutable avant et après extraction. Sur l'arbre de trois fichiers (3, 5 et
2 octets), vérifier quatre entrées, trois fichiers, 10 octets, agrégats
par dossiers/extension, tri décroissant, filtre TXT, cache et rescan explicite.
`dfu_007_reader` vérifie la même projection via les deux points d'entrée,
l'invalidation des générations, le refus de cache malformé sans destruction
des octets, cache effacé et impossibilité de lancer des doublons depuis un
cache. Un test unitaire injecte un worker déterministe sans I/O pour vérifier
le chemin d'annulation et le maintien du statut partiel.

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml
cargo fmt --manifest-path crates/diskforge-native/Cargo.toml -- --check
```

Le test du worker simulé ne constitue pas une preuve de latence d'annulation
sur un disque physique. Intégration de #81, CI Windows x64/ARM64 et validation
développeur des mesures restent nécessaires avant clôture. Les nouveaux écrans
FileForge et SyncForge ne sont pas activés par cette interface.

### Résultats cloud observés

Référence candidate `1dcdf5b7bd3a72a7a83fcfa0ee23ffb7da3e4a26`,
Linux x86_64, Rust stable 1.100.1, Cargo verrouillé et hors ligne :

| Contrôle | Avant extraction | Après extraction |
| --- | --- | --- |
| Suite native historique | 74/74 | 74/74 (inclus ci-dessous) |
| Fixture historique additionnelle | 1/1 | 1/1 |
| Tests supplémentaires lecteur et annulation | non applicable | 2/2 |
| Total tests natifs après | 75/75 | 77/77 |
| Suite scanner historique | non rejouée ici avant | 22/22 |
| Format Rust natif | non rejoué ici avant | réussi |

Aucun échec; 23 avertissements de compilation Linux déjà présents avant et
après. Pas d'exécution Windows ni de mesure matérielle dans ce relevé.

### Revalidation sur le socle S8 (#81)

Le patch est également intégré sur le parent exact
`98c32c8510491cefffdab62de4e0a464f6c60568` (DFU-006). Les modules
`path_policy` et `scan_index` coexistent ; les prédicats et contrôles
introduits par DFU-006 restent inchangés. Le même environnement cloud
Linux x86_64 et les commandes Cargo verrouillées/hors ligne ont confirmé :

- natif : 84/84 (78 unitaires, 2 fixtures DFU-007, 1 parcours, 3 frontières) ;
- scanner : 22/22 ;
- formatage Rust natif et contrôle diff : réussis.

La comparaison avant/après au-dessus reste celle du candidat S5–S7
identifié ; cette revalidation concerne le parent S8 avec les contrats et
contrôles de chemin ajoutés. Aucun test matériel ou Windows n'a été exécuté
ici ; la revue et la validation développeur demeurent nécessaires.
