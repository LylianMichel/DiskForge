# P29-039 (#352) — rate limiting et mises à jour

Moteur indépendant RateLimiter::admit(peer, class), à appeler avant
Argon2/lecture/transfer à la frontière de transport. Fenêtre fixe
monotone 60 s : Authentication 6/peer, 30 global ; Content 120/peer,
1024 global. 256 buckets maximum, aucune éviction active pour accepter
un nouvel alias, IPv4 mapped normalisé, IPv6 agrégé /64, expiration
et rollback horloge refusé. Peer dérivé du socket de confiance,
jamais X-Forwarded-For fourni par un client. Refus génériques et
pas d'identité/IP/token dans les sorties. Fenêtres fixes permettent
un burst autour de la frontière, NAT/IPv6 peuvent partager le quota ;
choix conservateur à calibrer sur la vraie cible. Pas de garantie
distribuée ni protection complète DoS : transport doit ajouter
concurrence bornée, délais, taille requête et upload, métriques privées.
43/43 tests Rust locaux : alias, global, classes, expiration, saturation,
horloge monotone. Pas d'activation du middleware par ce ticket.

Mises à jour : réutiliser mécanisme signé DiskForge/Forge Store et
politique du serveur (manifest version/architecture/digest, signature
vérifiée par clé de confiance provisionnée séparément, revue DEV).
Sauvegarde vérifiée avant migration, rollback uniquement sur cible
séparée, aucune installation/téléchargement/auto-update ici.
Transport, rate limiter réellement branché, patching du serveur,
signature et recette de mise à jour restent DEV PENDING.
#160/#170/#171/#176.
