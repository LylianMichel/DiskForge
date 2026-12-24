# HomeCloud — changelog préparatoire

Aucune release publiée. Version Cargo interne 0.1.0, ne signifie pas
que le jalon V0.1 est accepté ni qu'une V1.0 est disponible.

## Unreleased — préparation V0.9 à V1.0 (NO-GO)

- Socle P29-001–009 : module, contrats, CLI et tests, intégrations.
- V0.1 local : comptes Argon2id, sessions, SQLite et ACL owner.
- V0.2 local Linux : blobs, quota atomique, staging/pause/reprise,
  hash de contenu et lecture autorisée.
- V0.3 local : dossiers, recherche paginée, versions/corbeille,
  restauration avec collision explicite et preuve SHA.
- V0.4 local : partage en lecture seule par jeton hashé, révocation,
  expiration, audit minimal, refus IDOR et absence liste globale.
- V0.5 local : snapshot DB+blobs, manifeste, reprise instance mémoire
  neuve et ACL, capacité et contrôle espace.
- V0.9 recette : contrat TLS dormant, rate limiting indépendant,
  E2E métier direct, guide, build lib propre et confidentialité fixture.
  46/46 Rust et script restauration 1/1 vérifiés sur branche préparatoire.

Blocages : intégration des autres branches et CI finale, persistance
base/identités, serveur/TLS/rate-limit réellement branchés, tests
Windows/UI/LAN/VM, archive privée et reçus authentifiés, packaging,
signature, licences et GO DEV. Aucun artifact diffusé.
