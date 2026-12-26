# P11-035 / #125 et P11-037 / #127 — recette catalogue NTFS synthétique (opt-in)

**Protocole candidat, pas résultat Windows.** Ce test complète le
[benchmark Linux historique](bench-cloud-native-2026-12-24.md) sans modifier
le moteur, les limites, le frontend ou les tests Linux historiques.

Dans un clone QA autorisé, choisir un volume de test **local NTFS** et un
répertoire parent isolé dédié à ce clone. Créer sous ce parent une **nouvelle
racine vide**, dont le nom contient uniquement le préfixe et un GUID aléatoire.
Ne jamais utiliser un dossier utilisateur, un dossier système, un partage SMB,
le dépôt de production ni un point de jonction. Aucun montage, changement ACL,
formatage, débranchement ni élévation. Aucun autre processus ne doit utiliser
cette racine pendant le test. Le résultat est celui de la fixture utilisée, pas
de tous les volumes de la machine.

Exemple PowerShell (depuis la racine du **clone QA**, avec le Developer
PowerShell MSVC déjà disponible et les dépendances verrouillées) :

```powershell
$fixture = Join-Path (Get-Location).Path ('diskforge-ntfs-bench-' + [guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $fixture) { throw 'Fixture déjà présente' }
New-Item -ItemType Directory -Path $fixture -ErrorAction Stop | Out-Null
$env:TMP = $fixture
$env:TEMP = $fixture
$env:DISKFORGE_NTFS_BENCH_ROOT = $fixture
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_037_ntfs_bench_observation windows_ntfs_filecatalog_benchmark -- --ignored --nocapture
if ($LASTEXITCODE -ne 0) { throw 'Benchmark en échec ; conserver la fixture pour inspection' }
if (@(Get-ChildItem -LiteralPath $fixture -Force).Count -ne 0) { throw 'Résidu inattendu : ne pas effacer automatiquement' }
# Ne supprimer que la racine de fixture créée ci-dessus, si vide.
[System.IO.Directory]::Delete($fixture, $false)
```

Utiliser un processus PowerShell temporaire, ou restaurer les variables
d'environnement de ce processus après la recette. Ne pas les modifier
durablement. En cas d'échec, ne pas effacer récursivement la fixture :
consigner les écarts et conserver ce seul dossier synthétique pour examen.

Le test est ignoré par défaut. Il exige explicitement
`DISKFORGE_NTFS_BENCH_ROOT` égal au répertoire temporaire du processus et
`TEMP`/`TMP`, un suffixe de 32 hexadécimaux, le préflight local NTFS du
catalogue natif et une ouverture sans suivre les liens. Il refuse une racine
non vide. Les seuls dossiers enfants sont créés de façon exclusive et
contenus par des handles ; les noms de fichiers suivent une liste de créations
exclusives réussies. Le nettoyage ne descend pas récursivement, ne supprime
pas la racine fournie et refuse un résidu inattendu. La suppression d'un
dossier enfant **vide** passe par son nom relatif et son parent détenu, après
fermeture du handle enfant, jamais par un chemin d'affichage. Cette recette
isolée ne prétend pas tester une concurrence malveillante ni une substitution
durant cette fermeture.

## Mesures et assertions

- 10, 200 et 4 096 fichiers synthétiques de 1 octet, 5 répétitions par taille ;
  pagination de 200 entrées, catalogue neuf à chaque répétition mais cache
  OS non vidé. Comparaison exacte de l'ordre des noms, du type, de la taille,
  du total et de la position de **chaque** page. Ouverture, première liste,
  toutes pages avec assertions et reliste de la première page sont chronométrées.
  p95 sur cinq observations est le maximum ; aucun seuil de performance.
- 4 097 fichiers : deux tentatives à la première page et une demande de la
  deuxième page doivent renvoyer `Err(FileError::Unavailable)`. Le test
  retire ensuite uniquement le dernier fichier synthétique qu'il a créé ;
  le **même** catalogue doit alors donner les 4 096 entrées complètes.
  Cela vérifie l'absence de page partielle persistée après refus.
- Trois sous-dossiers Unicode et un nom de fichier Unicode constituent un
  chemin d'affichage de plus de 260 unités UTF-16 (chaque composant ≤255).
  Navigation par les références observées, revalidation des métadonnées,
  taille et contenu synthétique inchangés à travers le handle original.
  Cette recette n'ouvre pas une association OS et ne démontre ni l'acceptation
  de tous chemins longs, ni l'ergonomie WebView.
- Contrôle final : racine dédiée vide, marqueur
  `P11_037_WINDOWS_NTFS_BENCH_PASS` uniquement après réussite intégrale.
  Noter échec, refus ou indisponibilité sans les convertir en résultat vert.

Linux peut rejouer **le protocole portable seulement** avec une racine de
même format, `TMPDIR` et `DISKFORGE_NTFS_BENCH_ROOT` égaux, et le filtre
`portable_linux_filecatalog_recipe`. Son marqueur
`P11_037_LINUX_PORTABLE_CHECK_PASS` n'est pas une preuve NTFS/Windows.

Pas de mesure RSS, ni 50 000 entrées supportées, ni SMB, ni déconnexion
physique, ni cache froid, ni test WebView/UX ni décision de release. #125/#127
restent distincts des gates #124/#119, #129 et de la validation développeur.
