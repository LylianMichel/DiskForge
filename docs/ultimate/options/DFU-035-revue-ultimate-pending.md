# DFU-035 — Revue finale Ultimate (préparation, NO-GO)

**Ticket #198, sprint 26**, dépendances #186 et P0 des versions choisies. Ce candidat rassemble uniquement les préparations des sprints 22–26 ; aucun nouveau parcours n'est accessible en production. La branche est destinée à la revue, pas à une version stable. Le code de base #186 est conservé. Aucune PR, fusion vers dev/main ou clôture de tickets n'est effectuée par cette préparation.

## Matrice des options

| Ticket | Branche | Apport vérifié sur fixtures | Bloquant réel avant activation |
|---|---|---|---|
| #187 | `feat/DFU-024-sante-lecture-seule` | normalisation prudente SMART, 8 tests | lecture du fournisseur Windows, permissions et disques réels |
| #188 | `feat/DFU-025-sante-volumes` | association exacte, historique borné et carte isolée ; 8 Rust + 1 DOM | identification disque-volume et mesure physique ; aucune surveillance active |
| #189 | `feat/DFU-026-inventaire-applications` | inventaire de données sources autorisées, estimations, inconnues, doublons ; 11 Rust | sources Windows x64/ARM64 et exactitude locale |
| #190 | `feat/DFU-027-confirmation-parametres-apps` | confirmation/annulation, contrat lancement des paramètres désactivé ; 2 DOM | consentement, application factice, ouverture native réelle |
| #191 | `feat/DFU-028-inventaire-jeux-option` | réutilisation P07 et provenance ; 5 nouveaux Rust | #34 et clients réellement supportés |
| #192 | `feat/DFU-029-gameforge-handoff-option` | projection v1, refus, aperçu désactivé ; 5 nouveaux Rust + 1 DOM | contrat GameForge validé, migration client + vérification réelle |
| #193 | `docs/DFU-030-homecloud-contrat-pending` | menace et contrat WebDAV proposé ; 5 Rust | fournisseur, coûts, secrets et autorisation DEV |
| #194 | `test/DFU-031-homecloud-lecture-fixture` | transport mémoire lecture seule, scopes, quotas et révocation ; 8 Rust | authentification/TLS et stockage de test autorisés |
| #195 | `test/DFU-032-homecloud-restauration-pending` | restauration synthétique SHA-256, collisions refusées ; 5 Rust | sauvegarde/récupération distante réelle, confidentialité/rétention |
| #196 | `feat/DFU-033-conseils-locaux` | projection datée, explicable, jamais autorisation ; 5 tests Node | connexion au moteur et jugement humain, DA Stitch |
| #197 | `feat/DFU-034-integrations-consentement` | consentement lié au résumé, expiration, budget, réponse non exécutable ; 6 Node | tarifs/conditions, contrats tiers, autorité native et consentement |
| #198 | `docs/DFU-035-revue-ultimate-pending` | revue intégrée et preuves de non-activation | tous P0 choisis + GO DEV et publication |

## Ordre de validation conseillé

1. DiskForge classique : tests physiques #34–44, compte standard, x64/ARM64 et supports représentatifs, puis décision de publication et licence explicite. L'installateur candidat n'est pas une release signée.
2. S8–21 : validation incrémentale des contrats, ouverture de fichier, opérations, file index, sync, identité, TLS, journal, reprise et sauvegarde. Ces modules restent OFF. Aucun test de fixture ne prouve de vraie synchronisation ou migration.
3. Choisir les options individuellement. Les moins intrusives sont l'inventaire des jeux, la santé lecture seule, l'inventaire des applications et les conseils locaux. Le lancement natif, les connecteurs HomeCloud et IA distante demandent des autorisations, des contrats et des essais indépendants.
4. Refaire le build verrouillé, installer sur environnement Windows réellement propre standard x64/ARM64, vérifier tous les parcours activés, absence de permissions ou données inattendues, licences de redistribution (LICENSE encore à définir), documentation, désinstallation et rollback. Aucun GO automatique.

## Règles de release

- Aucune permission Tauri/OS, aucun handler IPC, aucun écran actif ni activation FileForge/SyncForge/intégrations optionnelles n'a été ajouté dans ce lot. `src-tauri/`, les manifestes, dépendances/locks et le registre des flags sont inchangés.
- Aucun compte, secret, accès réseau ou dépense; aucun paquet réellement transmis. Pas de modification d'application installée, de disque ou de vrai jeu.
- Maintenir les tickets ouverts jusqu'à une preuve et un périmètre DEV explicites. Une branche publiée est une préparation, pas une fonctionnalité livrée.
- Toute option refusée reste désactivée; les tickets historiques et roadmaps ne sont jamais supprimés.

## Preuves intégrées (24 décembre 2026, Linux cloud)

Le candidat intégré avant ajout de ce bilan, arbre `9d012618e14dc4a78d5b6d8d12b5ef083dd7e546`, a passé les suites complètes verrouillées : **377 Rust** (140 domaine, 213 moteur natif, 22 scanner, 2 exercice), **38 frontend Node/DOM**, soit **415 passages réussis** (dont 70 nouveaux par rapport à #186). Aucun échec. `npm ci --offline` (137 paquets), TypeScript/Vite (2 274 modules), formatage des quatre crates, `git diff --check`, garde statique P07-041 et fixture Python 1/1 réussis. Cela ne constitue pas un audit de vulnérabilités exhaustif. Les modifications de cette section sont documentaires uniquement. Les tests Windows réels des options et les validations DEV restent PENDING ; aucune CI GitHub spécifique aux branches optionnelles n'a été exécutée à ce stade.
