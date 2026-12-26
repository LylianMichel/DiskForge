# DFU-011 (#86) — Cahier de recette V1.1

**Brouillon — décision NON PRISE.** Aucun déploiement, tag, publication ni clôture de sprint. FileForge et SyncForge ne sont pas livrés à ce jalon : seul le socle commun Ultimate doit être validé. La revue et le go/no-go appartiennent au développeur. Dépend directement de #84 et #85, et transitivement de #76–83.

## Référence avant intégration

La PR brouillon [#212](https://github.com/LylianMichel/DiskForge/pull/212) au commit [0a12c73106d57e2f24c681d149afa36fe0db3a27](https://github.com/LylianMichel/DiskForge/commit/0a12c73106d57e2f24c681d149afa36fe0db3a27) a 2 workflows cloud en succès (8 jobs au total) : [CI native](https://github.com/LylianMichel/DiskForge/actions/runs/51473779891) et [packaging/installation/benchmark](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895). Cela constitue une référence **S5–S7**, pas une preuve d'intégration S8 ni une décision V1.0/V1.1. Les limites des preuves GUI, matériel, support et signatures demeurent. La recette Windows réelle P07 et la décision #44 restent à relever sur le commit livré.

DFU-009 (#84) : 99/99 natifs (dont 8/8 tests de migration **synthétique**) et 22/22 scanner Linux sur [8e36f434](https://github.com/LylianMichel/DiskForge/commit/8e36f43494587cc564958964781f87f3298ceca8). DFU-010 (#85) : 13/13 frontend, build TypeScript/Vite sur [cd0e7273](https://github.com/LylianMichel/DiskForge/commit/cd0e7273b3d35fd9378a4e275e91a4c45ff77c22). Ce sont des preuves de préparations techniques et non de validation développeur. Les deux parents sont conservés dans le candidat #86.

## Préconditions indispensables

- [ ] #76 : inventaire 44 P07 vérifié, statuts et preuves exacts.
- [ ] #77 : trois roadmaps d'origine conservées, 132 IDs uniques, aucune suppression/renumérotation.
- [ ] #78 : périmètre et maquettes Stitch validés par DEV.
- [ ] #79 : P07 validé sur cible, référence versionnée ou bêta explicitement décidée.
- [ ] #80 : contrats Rust/TS et commandes IPC compatibles.
- [ ] #81 : frontières de chemins et accès natives, scénarios adverses vérifiés.
- [ ] #82 : index commun, comportement existant conservé.
- [ ] #83 : opérations communes, annulation et copie vérifiée.
- [ ] #84 : migration finale, sauvegarde récupérable et autorisation DEV sur copie réelle.
- [ ] #85 : navigation modulaire et flags, thème actuel intact.

Toute condition inconnue reste en attente. Aucun statut n'est déduit des tests d'un commit plus ancien.

## Matrice de recette (à exécuter sur un unique SHA intégré)

| ID / ticket | Parcours ou test | Résultat requis | Preuve |
|---|---|---|---|
| Q01 #76/77 | Comparer mapping P07/P11/P13, références d'origine et GitHub | 132 références sans doublon ni perte ; inventaire P07 44/44 | Rapport diff + SHA |
| Q02 #78/85 | Shell, navigation ancienne, flags off, état vide, contraste, focus au clavier | Design existant conservé, aucun module non prêt ne se présente comme opérationnel | UI tests + captures x64/ARM64 + revue DEV |
| Q03 #80 | Contrats versionnés Root/Entry/Job/erreurs/événements et adaptateurs historiques | Rust et TS concordants, anciens payloads supportés, rejet types/versions invalides | Tests de contrats + snapshot |
| Q04 #81 | Racines choisies par dialogue natif, hors racine, chemin relatif, .., jonction/reparse, refus ACL, course et volume absent | Erreur explicite, aucun accès hors autorisation ; aucun scan implicite | Tests de frontières + NTFS/USB de fixture |
| Q05 #82 | Scanner ancien vs commun sur même arborescence fictive ; agrégats, pagination, annulation et cache invalidable | Comptes, octets logiques et résultat concordants ; absence d'autorisation relue d'un cache | Hash du manifeste, rapport, tests natifs |
| Q06 #83 | Copie vérifiée, collision, chemin changeant, espace insuffisant, interruption, reprise explicite | Original intact ; pas d'écrasement/de reprise automatique ; tâche récupérable et journal cohérent | Hash avant/après, tests et journal expurgé |
| Q07 #84 | Sauvegarde des DB héritées, SHA256, import, comparaison comptages/valeurs/NULL/ID/sequence, contrôle intégrité et FK | Même données, version explicite, aucune activation implicite ni source supprimée | Hash fichier et logique, rapport migration |
| Q08 #84 | Échec injecté, DB future/corrompue, cible existante, WAL ou verrou | Transaction annulée, refus explicite, sauvegarde restaurée dans nouveau dossier, pas de réécriture source | Rapport tests de rollback et restauration |
| Q09 #79 | Rejouer P07 scan → doublons → copie vérifiée → rapport/restauration → refus collision | Anciennes fonctionnalités intactes, pas de perte, mode web clairement démo | Cas #35/37/40/41, captures GUI |
| Q10 #79/85 | Build natif et installateur x64/ARM64, SHA du payload, PE, installation currentUser, lancement et désinstallation/reinstallation | Architecture correcte, payload exact, sentinelle applicative conservée, aucun changement association OS | Jobs Windows et preuves manuelles |
| Q11 #81/84 | Confidentialité DB, journal, export et logs, aucune donnée réelle dans les preuves | Chemins expurgés avant partage, aucun secret exposé, DB de test uniquement | Audit manuel et test statique |
| Q12 #86 | Décision DEV, version, changelog, statut bêta/stable et limites | Tous P0 passés, aucun risque de perte ouvert, décision datée explicite | Approbation et rapport final |

## Exécution cloud proposée

Après intégration et revue S8, lancer sur le même SHA les commandes existantes. Aucun pipeline supplémentaire obligatoire ; éviter de lancer les benchmarks sur les mêmes jobs que l'installation.

```text
npm ci
npm run build
npm run test:frontend
npm run check:rust
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test dfu_009_migration
python tests/e2e/p07_041_static_checks.py
```

La commande migration est applicable seulement quand le test final est intégré. Les noms des suites contrats/index/opérations/shell sont à relever dans les PR #80–85 réellement intégrées ; aucune suite imaginaire n'est déclarée réussie. Sur runner Windows correspondant à chaque architecture, réutiliser le workflow d'installateur, le SHA de l'installateur **et du payload NSIS**, et les preuves de smoke existantes. Si leurs gardes sont réservées à la branche S5–S7, le coordinateur doit les adapter à une nouvelle PR explicitement autorisée avant d'exécuter l'installation éphémère. Aucun contournement des gardes. Un état GUI partiel ne vaut pas validation interactive.

## Recette DEV sur machine autorisée (aucune exécution ici)

1. Créer uniquement des dossiers de test neufs et fictifs ; noter architecture, OS, espace et support. Ne sélectionner aucun dossier système, personnel ou disque racine.
2. Préparer deux dossiers source/destination avec fichiers texte fictifs identiques et différents, sous-dossier et chemin long ; consigner taille/empreintes avant. Utiliser un volume amovible de test uniquement si DEV en dispose et confirme.
3. Vérifier choix des racines, refus de traversal/lien, annulation sans perte, collision sur fichier synthétique, scan normal et comparaison des résultats. Simuler espace insuffisant via fixture/moteur de test plutôt que remplir un vrai disque.
4. Si #84 approuvé : travailler sur copie de DB et sauvegardes validées en isolant l'application. Comparer compte/valeurs/hash, tester restauration dans un répertoire neuf et redémarrage. Pas de migration automatique ni suppression des DB héritées. Ne pas utiliser les données personnelles dans une capture.
5. Contrôler UI avec flags désactivés et thème Stitch ; ouvrir uniquement la fenêtre du programme ; aucun accès à la bibliothèque privée.
6. Installer le candidat correspondant à l'architecture dans un environnement de test, vérifier SHA et identité, fonctionnement, désinstallation normale et sentinelle. Si non signé, ne pas forcer de contournement de SmartScreen ; noter la limite et différer la décision.

## Rapport à remplir et gate

| Champ | Valeur |
|---|---|
| SHA intégré et base | EN ATTENTE |
| Workflow CI x64 / ARM64 | EN ATTENTE |
| SHA setup / payload x64, ARM64 | EN ATTENTE |
| Résultat migration/rollback/restauration | EN ATTENTE |
| Résultat scan/USB/NTFS/ACL et parcours visuel DEV | EN ATTENTE |
| Tests échoués / non exécutés / anomalies | EN ATTENTE |
| Version cible et statut bêta/stable | EN ATTENTE |
| Décision, nom du DEV et date | NON PRIS |

**Gate : NO-GO tant qu'une preuve P0 manque ou qu'un risque de perte demeure.** Une bêta peut être décidée par DEV avec limites écrites et périmètre désactivé ; ce n'est pas une validation fictive de tous les P0. La porte transversale #86 demeure fermée pour les intégrations Sprint 9 jusqu'à décision explicite. Les préparations documentaires et exercices isolés restent sans impact sur l'application.

## Résultat de la répétition intégrée cloud Linux

Agrégation sans conflit des deux parents exacts #84 et #85, base commune #80 `961a9a48f07dad1cdbf901ca7081ae2971ae25f8`. Comparaison Git : crates/src-tauri/migrations identiques au parent #84, src/tests frontend/package-lock au parent #85. Lockfiles inchangés.

Rejoué sur l'arbre intégré, Rust stable 1.100.1 et Node 24.24.0 : **149/149 tests réussis, 0 échec, 0 ignoré** (99 natifs dont 8 migration, 22 scanner, 13 domaine, 2 exercice et 13 frontend). Build TypeScript/Vite réussi (2269 modules), garde statique P07-041 réussie (heuristique et non audit complet). Aucune migration réelle, accès au PC utilisateur, compilation native Tauri Windows ni installation du candidat S8 ne sont revendiqués ici. La CI #212 couvre seulement la baseline S5–S7 et doit être complétée par les vérifications Windows intégrées. Les preuves DEV #78/#79/#84/85 et la décision #86 restent en attente. Aucun GO, publication release ou clôture.


## Complément Q08 — corruption et journaux SQLite réels (26/12/2026)

La suite `crates/diskforge-native/tests/dfu_009_migration.rs` ajoute quatre
tests de régression du runner **test-only** DFU-009 existant. Aucun helper,
schéma, code de migration en production, IPC, droit, package ou logique de
runtime n'est modifié. Chaque essai emploie la paire de bases synthétiques
créées exclusivement dans un dossier de fixture neuf. Aucun chemin contenu
dans les bases n'est ouvert.

| Scénario complémentaire | Résultat exigé |
|---|---|
| Entête SQLite réellement corrompu, cache puis journal | Base non lisible par `integrity_check`, sauvegarde refusée, les deux originaux inchangés octet pour octet ; les copies produites avant refus restent des copies non validées, aucun staging ni restauration. |
| Journal legacy version 0, intégrité SQLite valide | Refus de version sans réécriture du marqueur, copies et originaux intacts, aucun staging/restauration. |
| Vrai WAL commis et connexion encore ouverte, cache/journal × préparation sauvegarde/migration | Sidecars physiques WAL/SHM observés, hash de fichier refusé, sauvegarde ou migration refusée, originaux, sidecars et sauvegarde déjà validée (si présente) inchangés ; transaction commise toujours lisible sur sa connexion. |
| Vrai journal rollback et transaction d'écriture encore ouverte, cache/journal × préparation sauvegarde/migration | Sidecar rollback physique observé, refus ; originaux, journal et sauvegarde préexistante inchangés pendant transaction, modification pendante toujours lisible ; rollback explicite de la seule connexion synthétique restaure les octets originaux. |

Les neuf tests historiques restent inchangés (notamment collision/staging
déjà présent, sauvegarde SHA modifiée, restauration dans dossier neuf, version
future et colonne inconnue, rollback injecté, cache vide et sidecar simulé).
Ces essais ajoutent une preuve de cas réalistes SQLite sur fixtures, pas une
nouvelle sémantique de migration. Sur le clone exact de dev `55613903a27c2bb2c56a1832827d1be79d757fd3`, avec ce fichier de test formaté, Rust/Cargo verrouillés et SQLite bundled réel : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test dfu_009_migration -- --nocapture` réussit **13/13**, zéro échec/ignoré (Linux cloud, 0,33 s d'exécution des tests). La CI du commit exact de la branche et le résultat Windows ARM64 restent à vérifier ; aucune donnée
personnelle, aucune coupure électrique/matérielle, aucun débranchement ni
migration sur un PC n'est revendiqué. Le refus d'un verrou sans sidecar et la
synchronisation complète de toutes les opérations concurrentes restent non
prouvés, de même que la conservation/activation des DB utilisateur.

**NO-GO #86** : ce complément Q08 ne valide ni la stabilité V1.0 (#79),
ni toutes les portes P0 Q01–Q12 ; notamment déplacement #39, sécurité #41,
installation propre #42 et décision de livraison restent indépendants.
Aucune clôture de #86, publication, tag ni autorisation de fusion n'en découle.
