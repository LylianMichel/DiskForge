# DFU-CI-02 — Accélérer les vérifications sans réduire les garanties

Ticket [#369](https://github.com/LylianMichel/DiskForge/issues/369). Base de l'audit : `44f674cb022cb6012b48e589ce4237a801c5d977`.

## Mesures réelles avant optimisation

Les deux jobs Windows ARM64 ci-dessous ont réussi. Les durées sont calculées sur les horodatages des journaux, sans temps d'attente dans la file.

| Mesure | [#363 — run 51607964763](https://github.com/LylianMichel/DiskForge/actions/runs/51607964763) | [#364 — run 51609161598](https://github.com/LylianMichel/DiskForge/actions/runs/51609161598) |
|---|---:|---:|
| Job Windows complet | ~5 min 18 s | ~5 min 24 s |
| Cache Rust restauré | ~32 s, correspondance exacte | ~30 s, correspondance compatible |
| npm ci | 12,5 s | 13,3 s |
| Groupe tests Rust et exemple | 37,1 s | 41,9 s |
| Compilation du domaine | 6,79 s | 8,24 s |
| Compilation du scanner | 3,50 s | 3,91 s |
| Compilation native | 13,75 s | 16,14 s |
| cargo check Tauri | 12,68 s | 12,67 s |
| Compilation Tauri release | ~2 min 37 s | ~2 min 42 s |

Le cache précédent (#205) avait déjà réduit un job de 8 min 42 s à 4 min 34 s dans son contexte. Les mesures actuelles concernent des arbres différents et ne constituent pas une comparaison contrôlée. La compilation release représente environ la moitié du temps du job : c'est le principal levier restant.

## Modification conservatrice

- Cible Cargo debug unique pour domaine, exemple, scanner et native sur Windows ; Cargo conserve les différentes empreintes de compilation (features, profils, versions), sélectionne les objets compatibles et recompile autrement.
- Cache dédié à cette disposition, séparé par OS, architecture, toolchain, image, manifests et lockfiles ; aucune réutilisation d'anciens caches de disposition incompatible. La cible Tauri reste séparée.
- Cache de dépendances uniquement, enregistré après succès sur push de dev/main. Le nettoyage explicite des paquets locaux complète celui de rust-cache, qui peut classer les dépendances path adjacentes comme externes. Le nettoyage est postérieur au dépôt de l'artefact, ne supprime que des produits Cargo générés et ne touche ni source ni fichiers utilisateur.
- Séparation des étapes pour identifier les durées ; toute erreur Cargo/npm/lockfile provoque un échec.
- Les contrôles existants demeurent : Linux (format, fixtures, frontières IPC, confidentialité, exercice, tests) et Windows (tests du domaine, exemple, tests scanner/native, frontend, cargo check, compilation réelle release sans installateur, lockfiles, PE ARM64, SHA-256). Les deux compilations frontend existantes, dont le pré-hook Tauri, restent exécutées.
- L'exécutable et son SHA-256 accompagnent désormais un manifeste de provenance (commit effectivement checkout, arbre Git, architecture, profil, run et tentative). Aucun changement des jobs requis, des déclencheurs, des permissions, de la concurrence, des actions épinglées ou des critères de merge. La CI de packaging existante reste inchangée.

## Vérification de la modification

- YAML parsé, comparaison structurelle : job Linux identique, triggers/permissions/concurrence identiques, actions épinglées et commandes originales présentes ; quatre étapes debug utilisent la même cible, cache local non enregistré depuis une PR.
- Simulation de la cible partagée et du nettoyage avec Rust 1.100.1, Linux, dépendances locales et lockfiles verrouillés hors ligne sur la branche : 67 tests domaine, exemple exécuté, 22 tests scanner, 193 tests natifs, tous réussis (282 tests). Le nettoyage des paquets générés a réussi, sans résidu de binaires locaux détecté et sans modification de lockfile. Les empreintes de features peuvent provoquer une recompilation légitime.
- Cette simulation ne prouve ni l'exécution Windows ni un gain de durée Windows. Pour confirmer, exécuter la CI complète sur la PR, puis comparer les étapes sur deux à trois runs chauds de même arbre, runner, toolchain et profil release. Le premier run de PR avec la nouvelle clé est susceptible d'être froid ; seule une exécution réussie sur dev/main peut alimenter le cache. Ne pas annoncer de gain avant mesure.

## Train d'intégration et sécurité

1. Une branche par ticket ; préparer les dépendances dans l'ordre et les tickets indépendants en parallèle.
2. Intégrer dans une branche de validation si nécessaire, sans mélanger les tickets dans une PR sans accord.
3. Vérifier le head, la base actuelle, le commit de merge synthétique checkout par la CI et son arbre exact. Tests, revue, checks requis et protections doivent être verts pour le candidat réellement fusionné.
4. Si head/base changent ou conflit résolu, recalculer le candidat et relancer les vérifications. Aucune preuve ancienne transférée par simple correspondance de branche, de SHA ou de fichiers modifiés.
5. Le manifeste d'artefact documente l'exécution, mais n'est pas un substitut à la CI requise. Même un arbre identique ne dispense pas automatiquement des conditions GitHub et de la revue. Pas de force-push ni de contournement des protections.
6. Ticket terminé seulement après validation effective et fusion autorisée vers dev ; dev vers main après validation de fin de sprint.

## Expérience distincte éventuelle

Le profil release actuel conserve notamment `opt-level=3`, `lto=true`, `codegen-units=1`, `strip=true`, `panic=abort`. Une variante ThinLTO avec huit unités de génération pourrait paralléliser davantage la génération de code et réduire le temps de lien. Elle peut aussi modifier la taille et la performance de l'exécutable ; ce n'est pas une optimisation transparente.

Une expérience séparée doit comparer les deux profils sur le même source, les mêmes lockfiles, le même runner ARM64, les mêmes tests, la même construction complète d'installateur, les contrôles d'architecture de l'EXE et son SHA-256. Mesurer temps de compilation, tailles, démarrage et performances scanner/copie. Ne pas comparer un build froid à un build chaud ni publier le livrable expérimental comme release. Une modification du profil de production exige ensuite une décision explicite et des vérifications propres. Cette branche ne le modifie pas.

### Références techniques

- [Cache Cargo](https://doc.rust-lang.org/stable/cargo/reference/build-cache.html)
- [Profils Cargo](https://doc.rust-lang.org/cargo/reference/profiles.html)
- [Configuration rust-cache épinglée](https://github.com/Swatinem/rust-cache/blob/d1527c8f67ef9af357290475d4af4b0fab8f12e0/src/config.ts)
- [Sauvegarde rust-cache épinglée](https://github.com/Swatinem/rust-cache/blob/d1527c8f67ef9af357290475d4af4b0fab8f12e0/src/save.ts)
