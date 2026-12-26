# DFU-006 — preuve ciblée de frontière du catalogue natif

Base analysée : `bc94e2bb20dcf269d2f704c6f92db2bda45fcfbf`. Ce document et le test sont un complément préparatoire ; aucune fonctionnalité ni permission nouvelle. #81 reste ouvert : centralisation des politiques par objectif et couverture native globale incomplètes.

## État des preuves existantes

- `path_policy.rs`: tests purement lexicaux Windows/Unix, masque et observation synthétique. Le masque ne remplace ni les handles ni l'autorisation.
- `diskforge-scanner/tests/scan.rs::junction_cycle_not_followed`: vraie jonction Windows vers sa propre racine, scanner, refus du lien comme racine, somme préservée. Ce n'est pas le catalogue FileForge.
- `fileforge.rs::moved_directory_id_is_not_permission_to_enter_replacement`: remplacement de dossier ordinaire, test non limité à Unix.
- `fileforge.rs::links_never_navigated_and_ambiguous_names_rejected`, `fileforge_live_navigation.rs::replacement_of_selected_root_or_observed_child_never_follows_new_binding`: Unix uniquement.
- `fileforge.rs::volume_scope_still_excludes_hidden_and_system_descendants`: vrais attributs Windows et périmètre synthétique ; pas une jonction sortante.

## Nouvelle recette, opt-in

`dfu_006_path_boundary_fixture.rs` sélectionne seulement un dossier synthétique dans une nouvelle racine dédiée. La cible de la jonction est un second dossier synthétique *hors du dossier sélectionné mais dans la même fixture*. Tests: lien réel non navigable, sélection de lien refusée, tentative littérale `..` confinée à la fixture, racine absente, référence d'un autre catalogue, remplacement d'un enfant observé par jonction, enfant supprimé puis recréé, racine sélectionnée renommée puis remplacée. Le témoin doit rester intact. Les changements sont entre observation et réutilisation, pas une preuve de concurrence adversariale.

Le test ne se lance pas par défaut. Sur Windows, il doit être exécuté dans un clone QA autorisé sur NTFS local, sans droits élevés, sans autre processus dans cette fixture. Créer une racine vide nouvelle, limiter `TEMP` et `TMP` au processus PowerShell courant. Le test refuse un nom de fixture incorrect, une racine non absolue, une racine différente du temp explicite, un lien/reparse, ou un échec du preflight natif. Aucun formatage de disque, changement d'ACL, service, SMB, USB ou données personnelles. Le test échoue si création de jonction ou renommage échoue, sauf le cas précis Windows ci-dessous ; ne pas déduire une preuve de remplacement d'une erreur. Les marqueurs restent les seuls sous-cas observés.

**Verrou de partage Windows :** la recette réelle ARM64 sur le candidat précédent de la PR #554 (5f3a717dcad2c61a8c454dff43a16da46016911b) a réussi les trois premiers sous-cas, puis le renommage de la racine ouverte a échoué avec le code système 32 (sharing violation). C'est une protection du handle, pas une preuve de disparition de la racine. Le test exige maintenant exactement ce code si le renommage est refusé sous Windows, vérifie que le dossier sélectionné reste ordinaire, que la destination de renommage est absente, que le catalogue actif revalide la même page et le même enfant. Après fermeture du handle, le vrai renommage puis la création d'un dossier vide à l'ancien nom doivent réussir. Une nouvelle sélection native doit refuser les anciennes références. Si le premier renommage réussit en revanche, les assertions initiales de refus de la racine disparue et remplacée pendant que le handle est actif demeurent obligatoires. Aucun code autre que 32 n'est accepté, aucun cas n'est simulé.

```powershell
$fixture = Join-Path (Get-Location).Path ('diskforge-boundary-' + [guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $fixture) { throw 'Fixture déjà présente' }
[System.IO.Directory]::CreateDirectory($fixture) | Out-Null # chemin littéral, pas de joker PowerShell
$env:TEMP = $fixture
$env:TMP = $fixture
$env:DISKFORGE_BOUNDARY_FIXTURE = $fixture
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test dfu_006_path_boundary_fixture selected_folder_reparse_and_stale_binding -- --ignored --nocapture
if ($LASTEXITCODE -ne 0) { throw 'Recette en échec : conserver la fixture pour inspection' }
if (@(Get-ChildItem -LiteralPath $fixture -Force).Count -ne 0) { throw 'Résidu inattendu : ne pas effacer automatiquement' }
[System.IO.Directory]::Delete($fixture, $false)
```

Les liens sont supprimés sans récursion, après vérification de leur nature (symlink Unix ou attributs dossier/reparse Windows), puis uniquement les fichiers et dossiers synthétiques connus. Le nettoyage n'est exécuté qu'après les assertions ; aucune suppression récursive, même sur échec. La recette Unix analogue via `TMPDIR` utilise un lien symbolique et ne prouve pas une jonction NTFS. Les symptômes d'un USB débranché ne sont pas reproduits par le renommage d'une racine locale.

Marqueurs : `FIXTURE_BOUNDARY_LINK_AND_ESCAPE_PASS`, `FIXTURE_BOUNDARY_REPARSE_REPLACEMENT_PASS`, `FIXTURE_BOUNDARY_CHILD_MISSING_AND_REPLACED_PASS`, puis l'un des deux : `FIXTURE_BOUNDARY_ROOT_MISSING_AND_REPLACED_PASS` (disparition/remplacement avec handle actif) **ou** `WINDOWS_ROOT_RENAME_BLOCKED_SHARE32` (verrou et remplacement réel seulement après fermeture). Dans les deux cas, `FIXTURE_BOUNDARY_FRESH_ROOT_REJECTS_OLD_REFERENCE_PASS`, `FIXTURE_BOUNDARY_EMPTY_AFTER_TEST`, puis 1/1 test. Ne pas clôturer #81 sur la seule base de ce test ; toute preuve doit mentionner l'OS, le commit et les résultats effectivement obtenus.
