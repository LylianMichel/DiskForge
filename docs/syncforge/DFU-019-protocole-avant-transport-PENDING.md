# #157 — DFU-019 valider protocole avant transport — **PENDING**

Responsabilité PARTAGÉE. Dépend de #151 et de la recette DEV #156, non validées. Préparation additive S17 uniquement ; aucune porte ouverte, aucun transport, socket/TLS, daemon, IPC, permission, réseau, stockage réel, scan/hash utilisateur ou action système. Aucun module activé. Les flags SyncForge restent OFF.

## Chaîne de preuve

`WireEnvelope` (version v1, données fictives) → parse strict borné → conversion par les constructeurs #141 → validation contexte #145/consentement simulé/nonce/générations (#153) → contrôle partagé des chemins/prefixes (#155) → diff et estimation hypothétique (#154). Aucun type de message ne représente confirmation d'opération ni autorité de lecture/écriture. Résultat `can_apply=false`, `no_effect=true`.

Le test final `protocol_gate.rs` exerce cette chaîne complète en mémoire :
- deux index artificiels complets identiques : zéro candidat et zéro octet estimé ; aucune modification d'entrée ;
- version protocole incompatible et chemin hostile : rejet explicite ; un refus typé et l'autre côté reçu ne créent pas un manifeste vide ni un plan ;
- mêmes IDs de version avec contenus synthétiques divergents : conflit, aucun transfert proposé.

Ajouter à cela les tests adversariaux de #152–155 (scope/nonce/replay/partial/fingerprint synthétiques, blocs/géométrie/quotas/direction, alias/hierarchie). Le harness utilise source exacte préparatoire #141/#145, pas un artefact intégré sur le dépôt final. Voir logs et recette #156. Les labels de hash sont fictifs, aucune cryptographie implémentée.

## Points de contrôle avant transport (bloquants)

- [ ] Intégrer le socle #151 exact puis #152–156 dans l'ordre autorisé, revue écart entre contrat fixture et modèle opérationnel.
- [ ] Développeur valide la recette #156 et les frontières (roots, droits, direction, quota, Unicode, chemins, scope/générations) puis décide Go/No-go #157 ; aucun tag ni clôture préparatoire.
- [ ] Réexaminer le modèle test-only après validation du socle ; aucune déclaration de production, IPC ou route. Vérifier DTO versionnés, tests Linux/Windows et refus.
- [ ] S18 : bibliothèque TLS reconnue, vérification identité/clé/révocation/session/nonce, consentement distinct, quotas/blocs et revalidation locale par handle ; aucune confiance implicite dans les labels, IDs ou manifestes S17. Aucune reprise d'une permission expirée, et pas de fallback non chiffré. Ne jamais utiliser un chemin wire pour ouvrir un chemin OS ; mapping local autorisé/revalidé nécessaire au service destinataire.

**PENDING**, aucune preuve réelle de deux appareils, accès, transport, authentification ou récupération native. Ne pas annoncer SyncForge fonctionnel ni autoriser #158 sur la seule foi de la fixture.

## Périmètre de branche préparatoire

La copie de projet est exclusivement test-only sous `crates/diskforge-native/tests/support/syncforge_protocol/`, via `tests/syncforge_protocol_preparation.rs`. Les preuves historiques du harness privé sont distinctes de la validation de cette branche. Rejeu ciblé : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Aucun module runtime, nouveau crate, transport, TLS, IPC, consentement ou autorité. Les gates restent PENDING.

### Rejeu préparatoire sur la chaîne exacte

Runner test-only `syncforge_protocol_preparation` : 18/18 tests cumulés réussis, Linux x86_64 Cargo verrouillé/hors ligne. Contrats S15 exacts réutilisés ; aucun module runtime ajouté. Aucun test transport, socket/TLS, réseau, accès fichier utilisateur, synchronisation ou Windows/LAN. Gate PENDING ; pas de GO ni activation.
