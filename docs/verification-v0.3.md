# P07-024 — Rapport de validation V0.3 (Doublons)

## Périmètre

| Ticket | Fonction | Preuve |
|---|---|---|
| P07-020 | Préfiltrage par taille, fichiers ordinaires uniques | PR #69 ; tests domaine, chemins invalides et tailles inconnues/extrêmes |
| P07-021 | SHA-256 en streaming, candidats uniquement | PR #70 ; empreinte connue, différence au-delà du premier bloc, modification, annulation et refus de lien |
| P07-022 | Écran natif et IPC paginé, affichage des chemins | PR #71 ; tests Natifs et DOM, erreurs, états vides et partiels |
| P07-023 | Validation explicite par groupe, préférer une copie ou tout conserver | Branche `feat/P07-023-validation-groupes` ; tests natifs et DOM, choix invalides refusés, fichiers sources inchangés |

Le calcul est en lecture seule. La décision mémorisée dans la session ne supprime, ne déplace et ne planifie aucune action sur un fichier. Elle expire avec une nouvelle vérification ou un nouveau scan. Les empreintes identiques d'une même taille sont des résultats au moment de la lecture, non une garantie ultérieure ; aucun gain de stockage n'est déduit (liens physiques, tailles allouées inconnues). Les rapports incomplets sont signalés et ne peuvent pas faire l'objet d'une validation de groupe. Les contenus ne sont pas lus lors d'un chargement du cache. Les limites de lecture de la vérification sont 16 Gio et 120 secondes par défaut, et une lecture système bloquante peut retarder l'arrêt.

## Rejeu automatisé observé (Linux, Rust 1.100.1, Node 24.24.0)

| Contrôle | Résultat |
|---|---|
| Mini-exercice | 2/2 |
| Domaine | 13/13 |
| Scanner et SHA-256 | 20/20 |
| Natif, cache et validation des groupes | 14/14 |
| Fixtures d'intégration Python | 1/1 |
| Frontend DOM | 5/5 |
| TypeScript / Vite | compilation réussie |
| Rustfmt et git diff --check | réussis |

**55 tests automatisés réussis.** La vérification native Linux ouvre des fichiers fictifs réels ; les tests DOM utilisent des réponses IPC synthétiques. Le build Tauri ARM64 du dernier commit intégré à `dev` et le parcours WebView2 réel restent à confirmer. Aucun tag n'a été publié.

## Validation interactive Windows ARM64

Utiliser le binaire ARM64 de test d'une CI verte du dernier commit de `dev`, ou `npm run tauri dev` dans le terminal développeur ARM64. Vérifier la somme SHA-256 du binaire téléchargé et ne pas désactiver les protections Windows. L'application doit afficher « Données natives ».

Créer uniquement des fichiers fictifs dans un sous-dossier temporaire propre :

```powershell
$fixture = Join-Path $env:TEMP ("DiskForge-V03-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $fixture | Out-Null
New-Item -ItemType Directory -Path (Join-Path $fixture "sub") | Out-Null
[IO.File]::WriteAllBytes((Join-Path $fixture "a.txt"), [byte[]](97,98,99))
[IO.File]::WriteAllBytes((Join-Path $fixture "sub/b.txt"), [byte[]](97,98,99))
[IO.File]::WriteAllBytes((Join-Path $fixture "c.txt"), [byte[]](120,121,122))
[IO.File]::WriteAllBytes((Join-Path $fixture "unique.txt"), [byte[]](1,2,3,4,5))
$before = Get-ChildItem -LiteralPath $fixture -File -Recurse | Get-FileHash -Algorithm SHA256
Write-Host $fixture
```

| Action | Attendu | Observé sur PC |
|---|---|---|
| Choisir ce dossier dans l'explorateur | 4 fichiers, 14 octets logiques ; scan complet | À renseigner |
| Ouvrir Doublons | Bouton Vérifier les doublons actif | À renseigner |
| Vérifier les doublons | 3 candidats, 3 vérifiés, 1 groupe de 2 fichiers de 3 octets | À renseigner |
| Déplier le groupe | `a.txt` et `sub/b.txt` ; `c.txt` et `unique.txt` absents du groupe | À renseigner |
| Choisir une copie puis tenter validation sans cocher la confirmation | Bouton désactivé | À renseigner |
| Confirmer puis valider | Copie préférée affichée, aucune suppression | À renseigner |
| Valider « Tout conserver » | Groupe validé, aucun fichier modifié | À renseigner |
| Vérifier à nouveau | Nouvelle vérification, anciennes décisions effacées | À renseigner |
| Enregistrer scan et charger cache | Bouton de vérification indisponible jusqu'à un nouveau scan natif | À renseigner |
| Comparer les hashes avant/après | Identiques, 4 fichiers préservés | À renseigner |

Vérifier sans modifier les fichiers de test :

```powershell
$after = Get-ChildItem -LiteralPath $fixture -File -Recurse | Get-FileHash -Algorithm SHA256
Compare-Object $before $after -Property Path,Hash
$after.Count
```

Attendu : aucune différence, compteur 4. Le SHA-256 de `abc` doit être `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`, différent de celui de `xyz`. Une taille égale seule ne permet donc pas de déclarer deux fichiers identiques.

## Décision de jalon

**En attente de CI finale et de validation interactive de Lylian.** Ne pas déclarer la V0.3 publiée ni créer un tag avant approbation et fusion de `dev` vers `main`. Les tests ci-dessus ne concernent que les fichiers synthétiques ; aucune donnée personnelle ne doit être partagée comme preuve.
