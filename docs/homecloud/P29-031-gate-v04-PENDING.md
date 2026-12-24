# P29-031 (#344) — gate V0.4 partage sécurisé

| Ticket | Preuve locale Linux |
|---|---|
| #339 | jeton aléatoire 256 bits hash seul, expiry monotone, confirmation + owner |
| #340 | lecture exacte, revalidation ACL/révision puis preuve SHA, Write refusé |
| #341 | révocation explicite propriétaire/id du grant, autre grant indépendant |
| #342 | audit minimal isolé, aucun secret ni liste globale |
| #343 | IDOR frère/étranger/inexistant, traversées, jeton non-session |
| #344 | jetons réellement expiré et révoqué refusés, zéro output/liste ; owner lit toujours |

Commande exécutée : cargo test --release --offline --locked
--manifest-path crates/diskforge-homecloud/Cargo.toml : 35/35.
Cloud reset pendant #341 : dépendances officielles verrouillées récupérées,
tests repris avec succès. Cas d'expiration exacte via horloge monotone
testée et expiration réelle intégrée ; restart invalide tous les grants.
Les données sont synthétiques, aucune URL, aucun serveur ni accès réseau
public activé. Aucun jeton en log, fichier ou PR.

Gate DEV PENDING : Windows, PostgreSQL, transport TLS LAN, authentification
d'endpoint, protections anti-abus, audit durable, concurrence réelle de
transport et DA/accessibilité. Pas de garantie de révocation rétroactive
d'octets déjà délivrés. Pas de GO/tag/clôture. #168/#176/#186 restent
références historiques. Préparer la cible de test uniquement après
autorisation explicite.
