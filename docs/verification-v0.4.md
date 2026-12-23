# P07-029 — Validation du jalon V0.4 (transfert)

## Périmètre et état

Sprint 4 : plan et précontrôles (#25), copie par blocs (#26), vérification taille/SHA-256 (#27), conservation de la source, journal et intégration Windows (#28), validation (#29). La version est **une copie vérifiée**, pas une migration destructive : aucun fichier source n'est effacé, aucun espace libre n'est promis sur le volume source. Le mode natif concerne un fichier ordinaire sur volumes locaux NTFS ; les autres systèmes, ACL/flux supplémentaires et répertoires complexes ne sont pas pris en charge.

## Critère du jalon

« Débrancher destination simulée conserve source ; reprise ou annulation documentée ». Les tests injectent une erreur `NotConnected` sur un writer après un bloc, ainsi qu'une erreur à la publication après vérification. Ils utilisent exclusivement des fichiers artificiels : source inchangée, pas de nom final annoncé, partiel conservé, journal de refus de publication. Après interruption, une nouvelle sélection/confirmation et un nouvel identifiant sont requis. Une nouvelle copie repart de zéro ; l'ancien partiel n'est ni concaténé, ni supprimé, ni réutilisé. Ne pas débrancher volontairement un disque contenant des données personnelles pour reproduire ce test.

## Reproduction locale sûre pour le développeur

Dans PowerShell, créer deux dossiers de test neufs sur un volume NTFS local. Les commandes ci-dessous ne modifient aucun fichier préexistant ; le SHA-256 est affiché avant et après.

```powershell
$root = Join-Path $env:USERPROFILE ("DiskForge-test-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path "$root\source", "$root\destination" | Out-Null
$src = Join-Path "$root\source" "demo.txt"
"Ceci est une fixture DiskForge, pas un document personnel." | Set-Content -LiteralPath $src -Encoding UTF8
Get-FileHash -LiteralPath $src -Algorithm SHA256
Write-Host "Source : $src"
Write-Host "Destination : $root\destination"
```

1. Dans l'application native (`npm run tauri dev` ou l'exécutable ARM64 de la CI), ouvrir Transfert. Sélectionner le fichier `demo.txt` et le dossier indiqué. Annuler la boîte de confirmation : aucun fichier cible ne doit apparaître. Recommencer et confirmer.
2. Attendre « Copie vérifiée et publiée », consulter Historique. Si la publication est refusée, ne pas annoncer un succès. Noter le message exact, laisser le partiel et conserver l'original.
3. Vérifier :

```powershell
$dst = Join-Path "$root\destination" "demo.txt"
Test-Path -LiteralPath $src
(Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash -eq (Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash
```

4. Refaire la sélection avec la même cible : la collision doit être refusée. Vérifier que les deux empreintes et le contenu initial restent inchangés. Pour tester une interruption, utiliser un autre fichier fictif suffisamment grand et annuler depuis Transfert ; une lecture bloquante ou une petite copie peut finir avant l'annulation. Le test automatisé injecté est la preuve reproductible d'interruption, sans déconnecter physiquement un support.
5. Redémarrer l'application et vérifier que l'historique reste disponible. Un état non terminal signifie résultat incertain ; aucune reprise automatique. Ne pas supprimer le partiel tant que le développeur n'a pas vérifié l'identité et les chemins.

## Preuves et décisions

- Tests locaux du 23 décembre 2026 sur Linux avec correctif #202 et les deux nouveaux cas : **66 tests Rust** (31 natifs, 20 scanner, 13 domaine, 2 exercice), 6 tests frontend DOM et 1 fixture Python réussis, build React/TypeScript et formatage/diff OK. Cross-check Rust ARM64 `cargo check --tests` réussi (sans exécution Windows).
- CI #201 : test de publication Windows échoué (WinError 17, résolution du nom relatif au mauvais dossier). Correctif #202 : les deux jobs de la [CI #202](https://github.com/LylianMichel/DiskForge/actions/runs/51441407458) ont réussi (Linux et compilation Tauri Windows ARM64), y compris le test de publication par handle. Correctif fusionné dans dev le 23 décembre 2026 (`bd6f4541`). CI Windows de #29 à obtenir ; ne pas assimiler compilation à validation manuelle du parcours utilisateur.
- Validation manuelle : en attente du développeur. La décision go/no-go, la fusion dev → main et le tag éventuel restent explicites. Ne pas déclarer la V0.4 validée avant ces preuves.

Sources : `docs/transfert-v0.4-decision.md`, `docs/transfert-v0.4-copie.md`, `docs/transfert-v0.4-verification.md`, `docs/transfert-v0.4-integration.md`.
