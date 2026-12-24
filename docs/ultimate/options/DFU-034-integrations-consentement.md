# DFU-034 — Intégrations IA et extensions (préparation OFF)

Ticket #197, sprint 26, dépendance #196. Le contrat proposé v1 est purement local et n'est appelé par aucune vue active. `OPTIONAL_HANDOFF_ENABLED=false` : le point d'entrée de production refuse systématiquement. `evaluateHandoffFixture` est réservé aux tests et ne peut ni envoyer ni écrire.

## Contrat et minimisation

`{version:1,target,summary:{large_folder_count,duplicate_group_count,migration_candidate}}`. La projection construit les champs un à un : aucun chemin, titre, hash, nom de fichier/volume, identifiant machine, identifiant de requête ou secret. La cible est limitée à MediaForge, WinRestore et AIHub ; les trois applications ont encore à accepter ce contrat. Les deux premières sont des handoffs locaux futurs, pas une autorisation de lancer un exécutable. AIHub est le seul candidat pour une IA distante : aucun fournisseur, URL, compte ou abonnement choisi ; aucune requête envoyée.

## Autorisation future obligatoire

- Opt-in par proposition, cible + identifiant + résumé exact, durée maximale cinq minutes, jamais via préférence du renderer. Refus par défaut et à expiration. Aucun secret ni jeton dans le paquet.
- Pour AIHub, estimation maximale en centimes EUR issue d'un prix officiel vérifié, plafond par demande, plafond accepté et budget disponible ; inconnu ou dépassement = refus. La fixture est sans effet financier. Une vraie autorité native doit vérifier prix, consentement frais et réserver/débiter atomiquement dans son registre ; cette projection n'autorise AUCUNE dépense.
- Toute réponse externe est non fiable. Le contrat la classe non exécutable, sans effet disque, commande ou lancement ; aucun outil ou agent n'y accède.
- Les extensions restent désactivables, sans IPC ajouté. Les applications tierces, confidentialité, modèle de menace, conditions de traitement des données et prix réels doivent être validés séparément avant choix et activation.

Tests : `node --test tests/frontend/dfu-034-integration.test.mjs` (six scénarios). Aucune requête, authentification, opération réseau, clé ou modification disque. Validation réelle DEV/P0 ultérieure.
