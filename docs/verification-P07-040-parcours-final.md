# P07-040 — Parcours final utilisateur (préparation)

**Statut :** scénario élaboré sur le socle V0.4 ; ne vaut pas validation V1.0.
Rejouer au SHA exact de la release candidate après clôture du jalon #39.

## Test automatisé des services

`cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p07_040_journey -- --nocapture`

Ce test crée exclusivement un répertoire temporaire inédit, trois fichiers inventés
(deux identiques, le troisième de même taille et de contenu différent), et une cible vide.
Le scanner réel produit un groupe SHA-256, vérifie les chemins Unicode et refuse une
décision sans confirmation. Le choix du groupe n'est pas une autorisation de copier.
Sous Windows NTFS local il prépare séparément une copie, vérifie l'annulation avant
publication, lance le worker natif, vérifie journal/empreinte/conservation, puis refuse
la collision. Sous Linux il vérifie uniquement le partiel et son empreinte réelle ;
la publication native reste indisponible. Le test ne pilote pas le dialogue Tauri.

## Parcours du renderer avec adaptateur injecté

`npm ci` puis `node --test tests/frontend/p07_040_journey.test.mjs`

Ce test traverse les écrans React réels et injecte des réponses IPC fictives : il vérifie
que la décision de doublon ne déclenche pas de copie, que la sélection est séparée,
que l’annulation ne publie rien et que la collision affiche un refus. Le moteur, les
dialogues Windows et la persistance réelle ne sont pas prouvés par cette simulation.

## Démonstration manuelle finale — Windows NTFS, machine autorisée

Créer deux dossiers neufs (source et destination) et les trois fichiers fictifs
suivants avec PowerShell (aucune donnée existante modifiée) :

```powershell
$fixture = Join-Path $env:USERPROFILE ("DiskForge-P07-040-" + [guid]::NewGuid().ToString("N"))
$source = Join-Path $fixture "source"
$destination = Join-Path $fixture "destination"
New-Item -ItemType Directory -Path $fixture -ErrorAction Stop | Out-Null
New-Item -ItemType Directory -Path $source,$destination -ErrorAction Stop | Out-Null
[IO.File]::WriteAllText((Join-Path $source "preuve-a.txt"), "diskforge-fixture-A", [Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $source "preuve-b.txt"), "diskforge-fixture-A", [Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $source "different.txt"), "diskforge-fixture-B", [Text.UTF8Encoding]::new($false))
$source
$destination
Get-FileHash -LiteralPath (Join-Path $source "preuve-a.txt"),(Join-Path $source "preuve-b.txt"),(Join-Path $source "different.txt") -Algorithm SHA256
```

Démarrer la **version installée** de la RC (pas la démo web).
1. Choisir le dossier source dans le dialogue système et attendre un scan complet.
2. Ouvrir Doublons, vérifier : un groupe de deux fichiers, troisième exclu.
   Valider une décision de conservation. Aucune suppression, aucun transfert automatique.
3. Dans Assistant de transfert, choisir preuve-a.txt puis **le dossier destination**.
   Annuler la première confirmation ; aucun fichier final n'apparaît. Refaire et confirmer.
4. Attendre « copie vérifiée et publiée », comparer SHA-256 des deux chemins
   (`Get-FileHash -LiteralPath (Join-Path $source "preuve-a.txt"),(Join-Path $destination "preuve-a.txt")`).
   Vérifier que les trois originaux restent présents.
5. Réessayer la même opération : collision refusée, empreintes inchangées.
6. Redémarrer l'application et vérifier le journal persistant, sans nouvelle copie.

Ne pas tester une déconnexion réelle, supprimer des fichiers ou écrire dans un dossier
système. Les fixtures peuvent rester jusqu'à revue.

## Rapport à renseigner après intégration

| Champ | Attendu | Observé sur RC |
|---|---|---|
| Version / SHA / architecture / OS | exacts | À exécuter |
| Groupe / décision | 1 groupe / 2 fichiers, 1 exclu, aucune suppression | À exécuter |
| Annulation avant confirmation | aucune cible | À exécuter |
| Copie / vérification | taille et SHA-256 égaux / origine intacte | À exécuter |
| Collision | refus / cible intacte | À exécuter |
| Redémarrage | journal disponible | À exécuter |

En cas de blocage, noter le message, la version et la procédure fictive ; aucune
capture de fichiers personnels. Un test de services ou DOM simulé n'est pas une preuve
d'installation ni de fonctionnement du dialogue système.
