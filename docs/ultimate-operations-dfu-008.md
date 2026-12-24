# DFU-008 — Opérations fichier unifiées (préparation S8)

Patch local préparé sur le candidat DiskForge classique `1dcdf5b7`. Il ne change ni les commandes IPC, ni les écrans, ni le schéma SQLite, ni les capacités Tauri existantes. Dépendances DFU-005/006 et validation du candidat restent obligatoires avant intégration.

## Périmètre et branchements

`transfer::operations` est une façade native additive. Une intégration future doit utiliser cet ordre, côté Rust de confiance :

1. `FileOperationSelection::begin(&native_transfer_state, FileAction::Copy)` réserve **exactement le même verrou** que les sélections/transferts/rapports actuels. Aucune opération destructive n'est disponible.
2. Les dialogues natifs existants choisissent les deux objets puis `prepare_transfer` produit le plan opaque validé (source ouverte sans écriture, dossier destination local autorisé, nom admis, collision, taille/espace). Le nouveau module n'accepte **aucun chemin source/destination transmis directement**, ni ID de fichier du renderer.
3. `selection.prepare(prepared)` conserve ce plan et le permis RAII. Afficher `preview()` dans le dialogue de confirmation natif existant. Un refus ferme le plan et libère le permis, sans écriture. Un accord est la seule raison d'appeler `start_after_native_confirmation` côté Rust avec le chemin du journal fixé par l'application.
4. Le permis délègue au worker historique : revalidation identité, taille/espace/collision, persistance du plan et du nom partiel, copie par blocs (64 Kio), vérification SHA-256 des deux handles, journalisation durable avant publication et rename **sans remplacement** par handle natif Windows. Ne jamais supposer que l'espace estimé est réservé.
5. `active_operation` projette l'état du dernier job en mémoire ; `cancel_operation` utilise le token/ID de job partagé. Annulation coopérative, pas une suppression ni un rollback après publication. `recent_operation_observations` projette les 100 derniers enregistrements persistants sans ouvrir les chemins historiques ni se fier à eux comme autorité.

Le module expose une politique explicite : copie vérifiée seule ; déplacement/renommage/suppression/corbeille refusés (mutation de la source). Une restauration garde la procédure native existante P07-037, qui vérifie la sauvegarde et demande une destination séparée. Ne pas traiter une restauration comme une copie ordinaire non validée. Les éventuels futurs types d'opérations nécessiteront contrats, preuves, consentements et politiques propres.

## États et reprises

| Journal / observation | État façade | Action |
|---|---|---|
| planned/copying en mémoire | running | suivre, annuler par ID/token |
| published + preuve complète + aucun partiel/erreur | copy_published | publication enregistrée ; pas une preuve du contenu actuel |
| interrupted | interrupted | inspection manuelle si partiel enregistré |
| failed | failed | inspection manuelle si partiel enregistré |
| verified_unpublished + SHA valide + partiel | verified_unpublished | inspection manuelle ; aucune relance automatique |
| journal planned/copying/verified après réouverture, ou incohérence | needs_review | résultat incertain ; préserver tout, vérifier manuellement |
| mesures non représentables/incohérentes | erreur explicite | aucune action |

Un crash peut intervenir avant ou après le rename, mais avant la dernière écriture du journal. Un état `verified` ne doit donc jamais être présenté comme publication réussie. Aucun nettoyage de fichiers, nouvelle tentative, reprise automatique, écrasement ou suppression ne se produit lors de la lecture du journal. Le champ `partial_recorded` atteste seulement une information du journal, pas l'existence d'un fichier. Le schéma actuel ne distingue pas une copie ordinaire d'une restauration ; cette façade n'invente aucune information historique. La projection ne contient ni chemin, ni nom de fichier, ni hash, ni erreur brute. Les tailles/ID restent limités aux entiers représentables par JS. Un journal actif lu via l'historique reste une observation persistante et ne prouve pas l'état en mémoire.

## Validation et limites

Tests unitaires sur fixtures locales exclusivement créées pour le test : refus des actions et double selection, espace insuffisant, collision initiale et tardive, annulation et conservation du partiel/original, panne simulée avant et après publication, réouverture en mode incertain, état incohérent et minimisation de données. Le publisher synthétique est utilisé uniquement dans ces tests, pas en runtime. Simulations de panic/erreur ≠ test réel de perte d'alimentation. Le publisher exclusif Windows existant et ses tests natifs restent la référence.

Ce patch ne livre aucune nouvelle commande opérationnelle à l'interface et n'active pas FileForge ou SyncForge. Il ne valide pas les futures opérations multi-fichiers, les ACL/ADS, les systèmes distants, une réservation d'espace, une atomicité inter-volume, la reprise automatique, ni la migration DB. La correspondance avec les DTO DFU-005 doit être revue après intégration du contrat versionné et du périmètre des chemins DFU-006. Toute publication nécessite le candidat S5–S7 et les prérequis verts, puis les tests Windows x64/ARM64 sur fixtures.
