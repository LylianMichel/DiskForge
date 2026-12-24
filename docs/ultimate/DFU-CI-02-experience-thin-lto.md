# EXPÉRIENCE — NE PAS FUSIONNER

Cette branche `test/DFU-CI-02-thin-lto-benchmark` est une expérience isolée du ticket #369, basée sur le candidat conservateur `1b9777d5a679120421d83c4c661b2d61cfd751b8`. Elle ne doit pas être fusionnée dans dev/main. Le profil de production reste inchangé.

## Comparaison contrôlée

Deux jobs Windows ARM64 du même workflow exécutent le même arbre Git, les mêmes commandes/tests/contrôles et la même compilation Tauri réelle. Linux reste identique.

| Paramètre | Témoin | Expérimental |
|---|---|---|
| LTO | fat (true) | thin |
| Codegen units | 1 | 8 |
| Optimisation | 3 | 3 |
| Panic | abort | abort |
| Strip | true | true |
| Dépendances / lockfiles | identiques | identiques |
| Cache Rust | clé réservée fat-1 | clé réservée thin-8 |
| Exécutable | benchmark-fat-1 | benchmark-thin-8-experimental |

Les seules substitutions du profil passent par les variables Cargo pendant l'étape release expérimentale : `CARGO_PROFILE_RELEASE_LTO=thin` et `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=8`. Aucun manifest Cargo changé. Le job expérimental est limité à la PR de cette branche. Les caches des PR restent en lecture seule et les caches Rust des deux variantes sont isolés des caches de production. Les deux jobs devraient ainsi partir de caches Rust froids sur la première comparaison ; vérifier les journaux, sans affirmer un résultat avant leur lecture.

## Mesures

Comparer les deux jobs d'une même tentative : checkout (même commit et même arbre), image runner, version Rust, nombre de processeurs, état de cache ; durée du seul step « Compilation Tauri release » et durée du job, en excluant l'attente de runner. Le manifeste de chaque artefact contient l'identité de la variante, le SHA-256, la taille et la provenance. Les deux binaires seront validés PE ARM64 ; chaque étape doit réussir et les contrôles lockfiles demeurent actifs.

Répéter idéalement trois tentatives comparables (les machines hébergées peuvent varier), rapporter médiane et dispersion. Le benchmark no-bundle mesure la compilation réelle de l'exécutable, pas l'intégralité d'un installateur. Avant de proposer le profil expérimental en production, mesurer aussi les installateurs NSIS/MSI requis, leurs checks de provenance/architecture, la taille, le démarrage, les performances scanner et copie sur fixtures et les tests physiques déjà requis. Tout gain annoncé doit être observé.

Aucune modification de sécurité, protection de branches, permissions, triggers ou contrôles de validation. Les artefacts sont strictement des produits de benchmark, pas des versions distribuables.

Objectif 2–3 minutes pour le job complet : hypothèse à vérifier. La compilation seule occupait déjà ~2 min 40 s dans les runs historiques ; 30 secondes pour toutes les vérifications, tests, installation des dépendances et vraie compilation nécessiterait de nouvelles mesures et n'est pas garanti. Pas de suppression de contrôles ni de réutilisation de preuve obsolète pour atteindre un objectif de temps.

Source officielle : [profils Cargo et LTO](https://doc.rust-lang.org/cargo/reference/profiles.html), [variables d'environnement Cargo](https://doc.rust-lang.org/cargo/reference/environment-variables.html).
