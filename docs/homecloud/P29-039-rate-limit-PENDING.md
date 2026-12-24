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
La frontière HTTPS locale appelle ce même moteur avant validation du Host,
extraction du corps et accès au stockage, y compris les routes inconnues :
l'adresse de l'accept TCP est la seule identité. Les requêtes limitées
reçoivent 429, Retry-After: 60 et Cache-Control: no-store ; absence de peer,
verrou empoisonné ou horloge incohérente refusent l'accès (503).
Le compteur en mémoire est réinitialisé au redémarrage du serveur ;
aucune persistance ni portée multi-instance. Le prototype reste TLS 1.3
sur 127.0.0.1 uniquement, sans activation automatique.
Les tests du moteur couvrent alias, global, classes, expiration,
saturation et horloge monotone ; la recette HTTPS locale teste les
plafonds, les corps invalides/surdimensionnés et les en-têtes falsifiés.

Mises à jour : réutiliser mécanisme signé DiskForge/Forge Store et
politique du serveur (manifest version/architecture/digest, signature
vérifiée par clé de confiance provisionnée séparément, revue DEV).
Sauvegarde vérifiée avant migration, rollback uniquement sur cible
séparée, aucune installation/téléchargement/auto-update ici.
Transport distant, patching du serveur, signature et recette de mise à jour
restent DEV PENDING. La recette locale ne valide pas un transport distant.
#160/#170/#171/#176.
