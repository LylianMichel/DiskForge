# P29-028 (#341) — révocation explicite

Implémentation locale : session propriétaire, identifiant opaque de
grant distinct du secret, confirmation, révocation d'un seul grant.
Autre compte, token de partage utilisé comme session, confirmation
absente, répétition et grant inconnu refusés sans distinction. Aucune
suppression de fichier ni modification de quota. Le prochain appel
partagé doit revalider le grant ; aucune révocation rétroactive
d'octets déjà délivrés. #176/#159.
Test ajouté : refus étrangers, révocation réelle et autre grant
indépendant encore valide. Exécution de cette branche PENDING :
le cloud a redémarré et perdu Argon2 du cache ; cargo offline refuse,
le premier téléchargement officiel a expiré. Ne pas traiter comme
validation. Dernière base prouvée #340 (31/31 tests).
Production, TLS, Windows et persistance non validés.
