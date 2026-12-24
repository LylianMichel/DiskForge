# P29-028 (#341) — révocation explicite

Implémentation locale : session propriétaire, identifiant opaque de
grant distinct du secret, confirmation, révocation d'un seul grant.
Autre compte, token de partage utilisé comme session, confirmation
absente, répétition et grant inconnu refusés sans distinction. Aucune
suppression de fichier ni modification de quota. Le prochain appel
partagé doit revalider le grant ; aucune révocation rétroactive
d'octets déjà délivrés. #176/#159.
Test ajouté : refus étrangers, révocation réelle et autre grant
indépendant encore valide. 32/32 tests Rust réellement exécutés et réussis après récupération
des dépendances verrouillées. Cloud rétabli après redémarrage.
Production, TLS, Windows et persistance non validés.
