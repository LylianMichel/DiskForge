# P29-042 (#355) — gate V0.9 à V1.0

| Critère | Preuve / état |
|---|---|
| Installation locale reproductible | #350 script fmt/build lib/test réellement exécuté |
| Transport TLS LAN | #351 contrat fail closed ; handshake et LAN réels séparés PENDING |
| Rate limiting | #352 moteur borné testé ; intégration middleware PENDING |
| Tests de permissions | #353 droits croisés, tokens anciens refusés ; 44/44 Rust |
| Restauration documentée | #354 guide et scénario 1/1 ; DB mémoire, tests cible PENDING |
| Cloud LAN utilisable | NON DÉMONTRÉ sur cette branche |

Rejeu complet **bash scripts/homecloud-reproduce-fixtures.sh** : Rust/Cargo
1.100.1, format et build release lib réussis, **44/44 tests Rust**.
Tests synthétiques appel direct, aucun socket ouvert. Les résultats
de l'adaptateur réseau/persistance ou Windows travaillés séparément
ne sont pas attribués à ce SHA sans intégration et rejeu.

Décision préliminaire : **NO-GO stable, laboratoire uniquement** tant
que stockage persistant, identities/admin, TLS authentifié, LAN,
permissions physiques, migration et reprise crash ne sont pas
démontrés sur cible DEV. Aucun tag, port public, clôture ni diffusion.
#180/#186. Le DEV décide après intégration et recette cible.
