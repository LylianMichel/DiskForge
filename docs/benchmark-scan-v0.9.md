# P07-036 — Mesurer le scanner sur un gros arbre

## Enjeu

Mesurer le temps du scanner réel (lecture de métadonnées via
`scan_selected_directory`) et des agrégats, ainsi que le pic de mémoire
résidente du processus. Ne pas confondre temps de création de données,
compilation, index SQLite, rendu React/Tauri, ou vitesse de copie de fichiers
avec la mesure du scanner. Le benchmark ne lit aucun document personnel.

L'exemple `crates/diskforge-scanner/examples/s6_scan_benchmark.rs` ne requiert
aucune nouvelle dépendance. Chaque fixture possède un marqueur contrôlé,
extérieur à l'arbre scanné, et un nom neuf fondé sur horodatage/PID ;
la génération refuse les collisions et ne supprime aucun fichier. Le
marqueur est ouvert via le mécanisme confiné du scanner. Il n'est pas
possible de soumettre un dossier ordinaire à l'exemple sans ce marqueur
de test ; la lecture réelle suit les garde-fous du scanner.

| Cas | Fichiers 256 octets | Sous-dossiers | Entrées attendues | Octets logiques |
|---|---:|---:|---:|---:|
| Petit | 1 000 | 10 | 1 010 | 256 000 |
| Grand | 25 000 | 250 | 25 250 | 6 400 000 |

Les contenus sont artificiels ; taille logique et stockage réellement alloué
diffèrent. La limite hardcodée de préparation est 90 000 fichiers. Relancer
en restant sous les limites par défaut du scanner (100 000 entrées et
120 s) ; pas d'élévation de privilèges ni de désactivation des protections.

## Reproduction

Depuis la racine du dépôt, sur Linux ou Windows avec le toolchain Rust
déjà installé, construire **une fois** l'exemple en mode optimisé :

```text
cargo build --release --locked --manifest-path crates/diskforge-scanner/Cargo.toml --example s6_scan_benchmark
```

Sous Linux (chemin par défaut, adapter si `CARGO_TARGET_DIR` est configuré) :

```bash
bench=./crates/diskforge-scanner/target/release/examples/s6_scan_benchmark
small="$("$bench" prepare 1000)"
large="$("$bench" prepare 25000)"
for run in 1 2 3; do "$bench" scan "$small"; done
for run in 1 2 3; do "$bench" scan "$large"; done
"$bench" scan "$large" --limit 100
```

Sous Windows PowerShell, sans élévation :

```powershell
$bench = Resolve-Path -LiteralPath '.\crates\diskforge-scanner\target\release\examples\s6_scan_benchmark.exe'
$small = & $bench prepare 1000
if ($LASTEXITCODE -ne 0) { throw 'Fixture petite non créée' }
$large = & $bench prepare 25000
if ($LASTEXITCODE -ne 0) { throw 'Fixture grande non créée' }
1..3 | ForEach-Object { & $bench scan $small; if ($LASTEXITCODE -ne 0) { throw 'Petit scan échoué' } }
1..3 | ForEach-Object { & $bench scan $large; if ($LASTEXITCODE -ne 0) { throw 'Grand scan échoué' } }
& $bench scan $large --limit 100
```

L'exemple prépare les fichiers dans le dossier temporaire du compte ; ne
pas écrire dans un répertoire utilisateur arbitraire. Chaque scan est un
nouveau processus ; la mémoire ne comprend pas la préparation ou la
compilation. Conserver les lignes JSON et noter date et commit, plateforme,
architecture, stockage si réellement connu, nombre d'entrées, valeurs
observées et erreurs. Ne pas vider les caches du système : le premier
passage peut déjà profiter de la préparation, les suivants sont des
répétitions cache potentiellement chaud. Aucun résultat de performance
généralisé n'en est déduit.

## Contrats de mesure

- `scan_ms` : durée monotone de l'appel au scanner réel.
- `aggregate_ms` : durée supplémentaire de l'agrégation du rapport.
- `peak_resident_bytes` : pic résident du **processus benchmark** (y
  compris chargement et agrégats, hors compilation et création). Sous Linux,
  le champ kernel `VmHWM` est lu et converti de KiB en octets. Sous Windows,
  `K32GetProcessMemoryInfo` est interrogé pour le processus courant :
  `PeakWorkingSetSize` (octets). La valeur `null` signifie indisponible, pas
  zéro. Aucun accès à d'autres processus.
- Tous les cas réussis contrôlent le nombre exact de fichiers et
  répertoires, le total logique attendu et l'agrégat racine. Le cas négatif
  `--limit 100` exige une indication `EntryLimit`, au plus 100 entrées,
  `complete=false` et `total_logical_bytes=null`. L'exemple sort non-zéro
  si ces contrats ne sont pas respectés.
- Les limites de durée/entrées sont des garde-fous, pas des objectifs de
  performance. Aucun seuil arbitraire de temps ou RAM n'est imposé sans
  mesure et décision de cible. Cette procédure ne prouve pas l'empreinte
  mémoire de Tauri ni les performances du disque du développeur.

Sources techniques : [Linux procfs](https://docs.kernel.org/filesystems/proc.html),
[Microsoft PROCESS_MEMORY_COUNTERS](https://learn.microsoft.com/windows/win32/api/psapi/ns-psapi-process_memory_counters)
et [GetProcessMemoryInfo](https://learn.microsoft.com/windows/win32/api/psapi/nf-psapi-getprocessmemoryinfo).

## Preuves

Les résultats réels, ci-dessous, doivent correspondre à l'environnement
et au commit indiqués. Pas de mesure Windows ni matérielle présumée à partir
d'un résultat Linux.

| Environnement | Résultat |
|---|---|
| Cloud Linux x86_64, fixture artificielle | 6/6 scans complets réussis ; cas partiel et deux refus réussis |
| Cible Windows ARM64 | Cross-check de compilation réussi ; édition de liens, exécution et mesure Windows à faire |
| Poste Windows cible | À exécuter sur fixture, jamais sur documents personnels |

### Exécution mesurée — 24/12/2026, 00 h 13 (heure de Paris)

Cloud Linux x86_64, 9 CPU logiques visibles, système de fichiers signalé par
`stat -f` comme `ext2/ext3` (type physique du support non établi), Rust/Cargo
1.100.1, base `ec1bdfe` + exemple de cette branche. Mode release verrouillé ;
`cargo fmt --check` et compilation réussis. Charges concurrentes de
développement dans l'environnement : la dispersion est réelle, il ne
s'agit pas d'une machine de benchmark dédiée. Les valeurs sont des mesures
du seul processus scanner/agrégats sur ces fixtures, pas une promesse de
performance Windows/Tauri ni un objectif produit.

| Fichiers | Répétition | Temps scan (ms) | Agrégats (ms) | Pic résident (octets) | Statut |
|---:|---:|---:|---:|---:|---|
| 1 000 | 1 | 10.367 | 62.277 | 1 728 512 | Complet, 0 erreur |
| 1 000 | 2 | 88.336 | 19.332 | 1 683 456 | Complet, 0 erreur |
| 1 000 | 3 | 113.104 | 293.296 | 1 708 032 | Complet, 0 erreur |
| 1 000 | Médiane | 88.336 | 62.277 | 1 708 032 | 3/3 conformes |
| 25 000 | 1 | 2363.248 | 3773.598 | 9 342 976 | Complet, 0 erreur |
| 25 000 | 2 | 731.909 | 1111.927 | 9 338 880 | Complet, 0 erreur |
| 25 000 | 3 | 1214.950 | 1497.508 | 9 535 488 | Complet, 0 erreur |
| 25 000 | Médiane | 1214.950 | 1497.508 | 9 342 976 | 3/3 conformes |

Cas limité à 100 entrées sur les 25 000 fichiers : 99 fichiers,
1 répertoire, 25 344 octets observés,
`complete=false`, 1 issue EntryLimit, total logique **inconnu** (null).
Temps scan 0.538 ms, agrégats 0.208 ms, pic
résident 1 347 584 octets. Les contrats du cas partiel
sont satisfaits. `prepare 0` et la sélection du dossier parent non-fixture
sont refusés avec code non-zéro. Aucun résultat Windows n'est déduit.

### Cross-check ARM64

`cargo check --locked --manifest-path crates/diskforge-scanner/Cargo.toml --target aarch64-pc-windows-msvc --example s6_scan_benchmark`
réussi depuis Linux avec le même compilateur Rust 1.100.1 et la cible
officielle ARM64. Ce contrôle type-vérifie notamment l'implémentation mémoire
Windows ; il ne construit pas un exécutable PE lié et ne prouve aucun
résultat de performance Windows. Mesures Windows/SSD/HDD/USB à faire sur
environnement autorisé.
