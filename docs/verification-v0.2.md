# P07-019 — Rapport de validation V0.2 (Visualisation)

## Périmètre vérifié

| Ticket | Fonction | Preuve |
|---|---|---|
| P07-015 | Agrégats dossier/type sur tout le rapport | PR #63 ; tests domaine et scanner, fixture de 113 fichiers / 235 octets |
| P07-016 | Treemap native et tableau triable | PR #64 ; test de proportions 75/25, tri, pagination, seuil > 1 Go |
| P07-017 | Recherche extension, chemin et période UTC | PR #65 ; filtres combinés, dates inconnues, erreurs et annulation d'une réponse obsolète |
| P07-018 | Cache SQLite, datation et rafraîchissement | PR #66 ; réouverture, validation du cache, restauration et nouveau scan |

Les maquettes navigateur restent explicitement fictives. Les fonctionnalités de doublons, transfert, santé SMART et gestion de jeux ne sont pas incluses dans V0.2.

## Rejeu automatisé observé (Linux, Rust 1.100.1, Node 24.24.0)

| Contrôle | Résultat |
|---|---|
| Mini-exercice | 2/2 |
| Domaine | 10/10 |
| Scanner | 16/16 |
| Natif et cache SQLite | 12/12 |
| Fixtures intégrations | 1/1 |
| Frontend DOM | 4/4 |
| TypeScript / Vite | compilation réussie |
| Rustfmt | contrôle réussi |

**45 tests automatisés réussis.** Les tests Rust du scanner utilisent de vrais fichiers fictifs. Les tests DOM injectent des réponses IPC synthétiques et ne prouvent pas l'exécution de WebView2 sur Windows. Les pipelines #63 (dev) et #64 ont passé Linux et Windows ARM64 ; les pipelines suivants doivent être confirmés sur le dernier commit de dev. Aucun tag n'a été publié.

## Validation interactive Windows ARM64 (à effectuer)

Utiliser le binaire ARM64 de test publié par une CI verte du dernier commit ou, dans le terminal développeur ARM64, lancer `npm run tauri dev`. Ne pas désactiver les protections Windows. Vérifier le fichier SHA-256 fourni avec l'exécutable. L'écran d'application doit indiquer « Données natives », et non « Données fictives ».

Préparer un dossier synthétique dans le répertoire temporaire (aucune donnée existante modifiée) :

```powershell
$fixture = Join-Path $env:TEMP ("DiskForge-V02-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $fixture | Out-Null
New-Item -ItemType Directory -Path (Join-Path $fixture "docs") | Out-Null
[IO.File]::WriteAllBytes((Join-Path $fixture "a.txt"), [byte[]](1,2,3))
[IO.File]::WriteAllBytes((Join-Path $fixture "docs/b.bin"), [byte[]](1,2,3,4,5))
[IO.File]::WriteAllBytes((Join-Path $fixture "docs/c.txt"), [byte[]](1,2,3,4,5,6,7))
[IO.File]::SetLastWriteTimeUtc((Join-Path $fixture "a.txt"), [datetime]::SpecifyKind([datetime]"2026-01-02", [DateTimeKind]::Utc))
Write-Host $fixture
```

| Action dans DiskForge | Attendu | Observé sur PC |
|---|---|---|
| Annuler la boîte de sélection | Aucun nouveau scan | À renseigner |
| Choisir le dossier fictif | 3 fichiers, 15 octets logiques ; taille allouée Windows inconnue | À renseigner |
| Treemap « Dossiers » | docs 12 o (80 %), fichiers à la racine 3 o (20 %) | À renseigner |
| Treemap « Types » | .txt 10 o, .bin 5 o | À renseigner |
| Explorateur, tri décroissant Taille | c.txt 7 o, b.bin 5 o, a.txt 3 o | À renseigner |
| Filtre `.txt` | 2 fichiers ; .bin exclu | À renseigner |
| Filtre date 02/01/2026, extension txt | a.txt 3 o seulement | À renseigner |
| Fichiers volumineux (> 1 Go) | Aucun dans cette petite fixture ; seuil strict testé en Rust | À renseigner |
| Enregistrer, fermer et relancer, charger le cache | 15 o, date d'origine, mention cache local non actualisé | À renseigner |
| Modifier uniquement la fixture, puis actualiser le scan | Taille actualisée 21 o si a.txt passe à 9 o ; nouvelle date | À renseigner |
| Effacer le cache et recharger | Cache absent, fichiers sources inchangés | À renseigner |
| Lancer puis annuler une analyse suffisamment longue | Rapport partiel indiqué, pas de fausse réussite | À renseigner |

Pour modifier exclusivement le fichier de test après avoir vérifié le chemin affiché :

```powershell
[IO.File]::WriteAllBytes((Join-Path $fixture "a.txt"), [byte[]](1,2,3,4,5,6,7,8,9))
```

Le test du seuil >1 Go utilise des tailles de métadonnées synthétiques plutôt que d'allouer des gigaoctets sur le PC. Si un dossier non sensible déjà connu contient un gros fichier, une vérification complémentaire peut être effectuée en mode lecture seule après sélection explicite.

## Décision de jalon

**En attente de validation de la cible.** Ne pas déclarer la V0.2 livrée ni créer de tag tant que le dernier build ARM64, le parcours natif et la fusion dev → main n'ont pas été approuvés. Limites : scan partiel signalé, Windows ne fournit pas encore la taille allouée, cache volontaire et limité, résultat potentiellement ancien, protection et permission normales maintenues.
