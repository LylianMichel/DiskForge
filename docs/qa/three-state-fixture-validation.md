# Matrice de validation fictive en trois scénarios (HomeCloud / SyncForge)

**Recette isolée, pas une autorisation DEV, une installation, un réseau LAN,
un VHD/NTFS, ni trois machines ou trois VM.** Les tests HomeCloud utilisent des
répertoires privés de fixtures distincts sous une seule machine de test et
des comptes, fichiers, révisions et secrets éphémères synthétiques. Aucun
fichier utilisateur ni serveur réel n'est lu, modifié ou activé. Les tests
SyncForge sont exclusivement des modèles de métadonnées en mémoire et des
étiquettes de digest, pas un scan, une copie ou un transfert réel.

| Scénario | HomeCloud (service interne) | SyncForge (domaine fictif) |
| --- | --- | --- |
| 1 — preuve complète et accord explicite | Lecture du fichier exact et intégrité, refus d'écriture/énumération et du compte étranger | Observation complète, comparaison dry-run seulement, pas d'autorité d'application ou suppression |
| 2 — accord, révocation, nouvel accord explicite | Lecture initiale, révocation effective, zéro nouvel octet lu/transféré et zéro nouveau blob, révision changée puis réobservée, ancienne révision/confirmation manquante/compte étranger refusés, nouveau token distinct confirmé, ancien token définitivement refusé, audit ordonné | Changement fictif de génération et destruction de l'ancienne session, vieux snapshot/ticket refusés par la nouvelle session, nouvelle observation/ticket strictement correspondants, dry-run seul |
| 3 — preuve incomplète/refus strict | Absence de confirmation, mauvaise révision, TTL nul, absence de session ou mauvais compte, token vide/incomplet/inconnu, aucune publication ou donnée lue, inventaire et révision source inchangés | Taille/digest/lien inconnu et observation hors scope refusés ; historique vide et aucun manifeste réconcilié |

La révocation HomeCloud empêche les **demandes ultérieures** ; elle ne prétend
pas effacer des copies déjà obtenues légitimement. Les octets de fixture
antérieurs restent présents, l'audit n'inclut ni secrets ni chemins. Le
modèle SyncForge n'a pas d'API production de révocation : le remplacement de
scope simule une nouvelle génération ; il ne représente pas une autorité de
transport et ne valide pas une synchronisation inter-machine.

Tests : `storage_service::tests::three_state_fixture_*` et
`diskforge-domain/tests/three_state_syncforge_validation.rs`. Les résultats
sont à vérifier réellement (aucun accord ou ticket clos automatiquement).
Aucune modification de code de production, de réglage OS ou de droits d'accès
hors création des répertoires de test habituels. Une vraie recette multi-PC,
une cible Windows propre, un disque virtuel séparé ou une validation LAN
nécessitent un environnement et une autorisation spécifiques ; ne pas
monter/formater un disque utilisateur pour les simuler.

## Résultat de la recette cloud

Rust 1.101.0, dev de base `21c4afa6225130fa34b628a776efb0c41d436c51` :
- HomeCloud : les trois tests sélectionnés réussis, **3/3**, zéro échec,
  zéro ignoré (13,49 s ; 70 tests non sélectionnés).
- SyncForge (domaine) : **3/3**, zéro échec, zéro ignoré (0,00 s).
- Formatage Rust et contrôle du diff : réussis.

Il s'agit de six tests de scénarios de fixtures, et non de six validations
DEV, de trois VM ou d'une preuve de distribution/production.
