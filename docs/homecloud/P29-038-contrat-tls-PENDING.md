# P29-038 (#351) — contrat de transport TLS

Contrat de revue sans listener : Disabled par défaut, LoopbackFixtureOnly
ou LanReviewRequired après sélection explicite. Candidat LAN limité à
adresse privée RFC1918/ULA et port exact non nul ; wildcard, public,
multicast, link-local, IPv4 mapped IPv6 et clair/skip verify refusés.
Un candidat n'est ni autorisation ni preuve d'identité ; le code
n'ouvre aucun port ni ne crée de certificat. Aucun booléen transmis
par le client ne prouve une authentification TLS.

Choix proposé : TLS 1.3, validation chaîne, SAN correspondant au
référent IP/DNS préconfiguré hors canal non authentifié, pas
de 0-RTT pour API mutante, pas de fallback clair, rotation/expiration
et refus certificats invalides. Admin choisit explicitement CA locale
ou solution sécurisée revue ; pas de secret dans config publique,
journal ou URL, pas de forwarding/UPnP automatique. ACL/session
restent obligatoires après handshake ; TLS seul n'autorise aucun objet.
Sources officielles : https://www.rfc-editor.org/rfc/rfc9846.html
(TLS 1.3 remplaçant RFC8446), https://www.rfc-editor.org/rfc/rfc9852.html
(nouveaux protocoles TLS 1.3), https://www.rfc-editor.org/rfc/rfc9525.html
(identité du service), https://www.rfc-editor.org/rfc/rfc9325.html.

41/41 tests Rust locaux : matrice sélection/scopes/protocole, aucun
socket ni handshake réellement exécuté par ce ticket. Adaptateur TLS
réel, trust provisioning, LAN cible et intégration serveur : PENDING,
travail séparé et autorisation DEV. #158/#176/#177/#178/#193.
