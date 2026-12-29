# P11-004 (#90) — Mini-exercice FileForge

**Brouillon pédagogique** : aucun nouveau dépôt, paquet npm, crate ou runtime. Référence [P07-004](https://github.com/LylianMichel/DiskForge/issues/4) et exercice [size-demo](../size-demo/README.md). Les tickets #87 et #89 sont clôturés ; #88 et la porte #86 restent ouverts. Le ticket #90 reste ouvert. Ce fichier Rust est autonome, il ne réalise aucune véritable opération sur le système de fichiers.

## Comprendre l'architecture

| Brique existante | Rôle dans FileForge |
|---|---|
| Rust / domaine | Métadonnées typées, agrégats, erreurs et règles. |
| Rust / scanner et native | Accès seulement à racine sélectionnée, index partagé et opérations sécurisées. |
| Tauri | Dialogue natif et commandes IPC typées ; le renderer ne doit jamais pouvoir inventer un chemin autorisé. |
| React + TypeScript | Affichage, liste/grille, filtre et état d'erreur ; aucun accès direct au disque. |
| SQLite | Persistance locale du cache/journal, pas une autorisation d'accès. |

Exemple de futur flux : l'utilisateur choisit une racine via Tauri → validation native → métadonnées → filtre du domaine → liste React. Les contrats du Sprint 8 seront utilisés pour les vraies intégrations.

## Exercice guidé

Dans `main.rs`, une structure `Entry` représente nom, taille logique et extension. Les entrées sont 3 objets fictifs, définis en mémoire (aucun fichier image ou texte réel).

1. Comprendre `&[Entry]` : une tranche empruntée, pas de copie des fichiers.
2. Filtrer par extension insensible à la casse, sans interpréter de glob ni de chemin. Utiliser un `Result` pour une entrée invalide.
3. Trier les résultats par nom, compter et additionner avec `checked_add` (évite un entier qui déborde).
4. Changer la requête fictive en `png`, puis en `md` et en `../txt`. Prévoir les résultats avant de compiler. Revenir à la version originale avant commit si modification expérimentale.
5. Pour approfondir : proposer un test d'accès refusé simulé dans une fonction pure. Ne pas réaliser de vraie copie, de vrai scan, de suppression, d'IPC ou d'intégration au projet ensuite sans ticket autorisé.

## Exécution reproductible depuis le dépôt existant

PowerShell, avec Rust installé et dossier de sortie neuf dédié dans le répertoire temporaire (pas de deuxième projet) :

```powershell
$out = Join-Path $env:TEMP ("diskforge-fileforge-demo-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out -ErrorAction Stop
rustc --edition 2021 exercises/fileforge-fixture-demo/main.rs -o "$out\demo.exe"
& "$out\demo.exe"
rustc --edition 2021 --test exercises/fileforge-fixture-demo/main.rs -o "$out\tests.exe"
& "$out\tests.exe"
```

Linux :

```sh
out="$(mktemp -d)"
rustc --edition 2021 exercises/fileforge-fixture-demo/main.rs -o "$out/demo"
"$out/demo"
rustc --edition 2021 --test exercises/fileforge-fixture-demo/main.rs -o "$out/tests"
"$out/tests"
```

Sortie attendue :

```text
2 résultat(s), 30 octets
cours.txt : 12 octets
notes.txt : 18 octets
```

Le test `overflow_refused` vérifie le refus de taille dépassant u64 ; `invalid_extension_refused` explique l'erreur. Aucun dossier réel n'est visité ni modifié par le programme, en dehors des fichiers de compilation placés dans le répertoire temporaire.

## Validation du développeur

- [ ] Exécuter le mini-exercice localement (suite de tests attestée ; exécution distincte de la démonstration non attestée).
- [ ] Expliquer la différence entre taille et contenu ; entre `Result` et valeur directe.
- [ ] Expliquer l'erreur et prédire les trois requêtes proposées.
- [ ] Confirmer que le programme n'accède à aucun fichier réel.
- [ ] Relier les concepts au socle commun, sans commencer d'intégration réelle.

DEV doit faire l'exercice et l'expliquer. La preuve cloud ne vaut pas accomplissement de cet apprentissage.

## Preuve cloud de l'exemple

Compilation et exécution effectives sous Linux x86_64 avec rustc stable 1.100.1 : sortie exacte ci-dessus ; `rustc --test` puis exécution : **5 tests réussis, 0 échec, 0 ignoré** (0,01 s). Testés : filtre/total, casse et tri, résultat vide, entrée invalide, dépassement numérique. Les binaires temporaires ne font pas partie des fichiers du ticket. Cette preuve est historique et ne constitue pas un nouveau test sur Windows.

## Preuve DEV partielle — 26 décembre 2026

Le [commentaire de preuve du ticket #90](https://github.com/LylianMichel/DiskForge/issues/90#issuecomment-8103814234) consigne l'exécution par le développeur sous Windows ARM64 dans la copie QA de `c58e95892660a4cbad037032872aa85d609ad185` : **5 tests réussis, 0 échec, 0 ignoré**. Le développeur a expliqué le refus d'une extension invalide et le contrôle de dépassement numérique ; les entrées sont des métadonnées fictives, les sorties un filtre et un total. Aucun scan ni copie réel. Le blob de `main.rs` (`d71cf0e6ccfb9df673241fef6bd0c92a133f213d`) est identique sur ce candidat et sur `dev` au commit `efbb54c58db14fdeeeb12aa4018ff9defa57f6b1` (vérification documentaire du 29/12/2026, sans réexécution). L'exécution distincte de la démonstration Windows et le reste de la compréhension DEV ne sont pas attestés par ce relevé ; #86 reste ouvert. Aucune clôture.
