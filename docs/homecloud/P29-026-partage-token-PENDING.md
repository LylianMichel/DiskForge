# P29-026 (#339) — partage expirant par capacité

Moteur Linux local et isolé, sans URL ni HTTP. Autorité : session du
propriétaire, fichier actif et version/révision exacte, métadonnées
committed, confirmation explicite. Jeton 256 bits OS CSPRNG, retourné
une fois en Zeroizing, aucun Debug/Clone/serde ; le serveur ne stocke
que SHA-256, identité de grant distincte aléatoire, 128 grants maximum,
TTL strict >0 et <=24 h, Instant monotone, restart invalide tout.
Un jeton ne donne pour l'instant aucun accès au contenu : lecture
bornée au ticket suivant. Tests autorisés/refusés, expiration exacte,
clock backward, hash seul, compte étranger, confirmation et stale.
30/30 tests Rust Linux réellement exécutés. #158/#159/#193.
Gate DEV PENDING : persistance sûre, transport/TLS, Windows,
limitation des requêtes, UI et production non activés.
