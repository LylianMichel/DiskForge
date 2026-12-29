# P14-004 (#139) — Apprentissage SyncForge : comparaison fictive

**Exercice pur et isolé, preuve DEV partielle.** Référence [P07-004](https://github.com/LylianMichel/DiskForge/issues/4) et objectif #136. Aucun nouveau dépôt, paquet, crate, runtime ou réseau. #138 et #145 sont clôturés ; la porte #135 et le ticket #139 restent ouverts. L'exercice ne constitue pas un moteur de synchronisation, un contrat IPC, un partage de fichiers ou une preuve de version/hash réelle.

## Concepts à comprendre

- Rust : structs Manifest, Entry, Version ; enums Finding ; `Option` pour inconnu/manquant, `Result` pour erreur ; collections ordonnées pour résultat reproductible.
- Trois états artificiels : dernier état commun, version A, version B. Une version différente sur les deux appareils depuis la base est un conflit, non un écrasement par date.
- La règle de comparaison est **pure** : données mémoire → étiquette pédagogique ou refus, aucun effet.
- Tauri servira plus tard de frontière IPC typée ; le domaine ne doit pas interpréter un chemin distant ni inventer d'autorisation. React/TypeScript affichera les constats et les états de refus. SQLite pourra conserver les métadonnées/journal communs, mais ne confère aucun droit. TLS ne sera étudié qu'aux étapes #143/#158 et sera séparé des autorisations de dossier.

## Entrées et sorties

Les trois identifiants abstraits de #136 sont codés uniquement en constantes. Les stamps numériques sont des **faux numéros de version**, pas de vrais hash de fichier. Aucun chemin, fichier, certificat, IP, compte ou socket.

```text
ID 1 : identique, rien à proposer
ID 2 : conflit, conserver les deux
ID 3 : changement unilatéral à examiner
Dry-run pédagogique : 0 opération exécutée.
```

Si le manifeste est incomplet, une erreur est renvoyée avant toute conclusion. Une entrée manquante produit seulement une demande d'examen et jamais une suppression. Le programme ne produit ni intention d'opération, ni décision de partage, ni autorisation.

## Exercice guidé

1. Tracer les trois identifiants dans la fonction `fixture()` et les résultats de `classify()`.
2. Imaginons deux manifestes complètement identiques : expliquer pourquoi aucun transfert ne serait nécessaire.
3. Proposer une entrée supplémentaire de même ID, une taille contradictoire pour un même stamp et un manifeste incomplet, puis prévoir la réponse. Ne rien écrire sur disque, excepté la compilation du binaire de test dans un dossier temporaire.
4. Expliquer pourquoi une absence de base commune, une absence d'entrée ou un stamp ne permet pas de décider quelle version écraser. Rétablir les constantes originales après réflexion.
5. Les contrats réels #141 et le gate #145 restent distincts : l'exercice n'est pas leur implémentation.

## Reproduction (Rust déjà installé, dossier de test)

PowerShell depuis le dépôt existant après autorisation DEV :

```powershell
$out = Join-Path $env:TEMP ("diskforge-syncforge-demo-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out -ErrorAction Stop
rustc --edition 2021 exercises/syncforge-fixture-demo/main.rs -o "$out\demo.exe"
& "$out\demo.exe"
rustc --edition 2021 --test exercises/syncforge-fixture-demo/main.rs -o "$out\tests.exe"
& "$out\tests.exe"
```

Linux :

```sh
out="$(mktemp -d)"
rustc --edition 2021 exercises/syncforge-fixture-demo/main.rs -o "$out/demo"
"$out/demo"
rustc --edition 2021 --test exercises/syncforge-fixture-demo/main.rs -o "$out/tests"
"$out/tests"
```

## Validation DEV (partielle, à compléter)

- [ ] Réaliser le mini-exercice ; expliquer entrées, sorties et une erreur (suite de tests attestée ; validation pédagogique complète non attestée).
- [ ] Comprendre que le résultat ne permet jamais de lancer une sync ou un accès au fichier.
- [ ] Confirmer que seuls des jeux de données fictifs sont utilisés.
- [ ] Comprendre conflits/unknown/absence et pourquoi la future base de référence doit être corroborée.

La validation pédagogique reste DEV ; aucune intégration réelle ni accès réseau/PC.

## Preuve cloud effective

Rust stable 1.100.1, Linux x86_64 : compilation `rustc --edition 2021` et exécution ont produit exactement les quatre lignes annoncées. Compilation `rustc --test` puis exécution : **8/8 tests réussis, 0 échec, 0 ignoré** (0,01 s). Cas : fixture attendue, manifestes identiques, absence sans suppression, base inconnue, incomplet, doublon d'identifiant, stamp contradictoire et ordre stable. Aucun accès aux données, réseau, synchronisation, IPC ou opération réelle. Les binaires temporaires ne sont pas inclus dans le ticket ni dans sa sauvegarde.

## Preuve DEV partielle — 26 décembre 2026

Le [commentaire de preuve du ticket #139](https://github.com/LylianMichel/DiskForge/issues/139#issuecomment-8103814933) consigne l'exécution par le développeur sous Windows ARM64 dans la copie QA de `c58e95892660a4cbad037032872aa85d609ad185` : **8 tests réussis, 0 échec, 0 ignoré**. Le développeur a expliqué pourquoi conserver les deux versions en cas de modifications des deux côtés depuis la base commune évite la perte de données. Les métadonnées sont fictives ; aucune décision réelle d'accès, de transfert ou de synchronisation. Le blob de `main.rs` (`b7b12c61250e25d406ff1d5384f7193c843a3857`) est identique sur ce candidat et sur `dev` au commit `efbb54c58db14fdeeeb12aa4018ff9defa57f6b1` (vérification documentaire du 29/12/2026, sans réexécution). La validation DEV complète, notamment l'explication d'une erreur et la porte #135, restent en attente. Aucune clôture.
