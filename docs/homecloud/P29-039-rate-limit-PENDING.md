# P29-039 (#352) — rate limiting et mises à jour

Moteur indépendant RateLimiter::admit(peer, class), à appeler avant
Argon2/lecture/transfer à la frontière de transport. Fenêtre fixe
monotone 60 s : Authentication 6/peer, 30 global ; Content 120/peer,
1024 global. 256 buckets maximum, dont au plus 196 pour Content. La réserve
de 60 entrées Authentication couvre le chevauchement des fenêtres de pairs
avec deux fenêtres globales de 30 requêtes chacune. Cette réserve ne relève
aucun quota. Aucune éviction active pour accepter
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

## Tranche vérification offline des mises à jour signées (#352)

L'audit du dépôt ne trouve pas de vérificateur de manifeste de release ou
Forge Store actif ; les notes de distribution laissent la signature en
attente. Aucun updater en ligne n'est donc introduit. Le module Rust
`update_validation` est un contrat local, uniquement compilé avec les
features HomeCloud TLS opt-in existantes (OFF par défaut). Il réutilise
Ed25519 de `ring = 0.17.14`, version déjà verrouillée transitivement par
rustls ; seuls les liens directs du paquet et les deux lockfiles sont
modifiés, aucune nouvelle version ni transitivité de distribution.

La clé publique Ed25519 de 32 octets doit être provisionnée et vérifiée
**séparément** par l'opérateur de confiance ; le contrat ne contient ni clé
ni magasin de secrets ni accès à un fichier de clé. Le manifeste binaire
canonique, signé octet pour octet par signature détachée de 64 octets,
a exactement les champs dans cet ordre :

| Champ | Encodage exact |
| --- | --- |
| Domaine | octets ASCII `DiskForge/UpdateManifest/v1` suivis d'un NUL |
| Cible | u8 : 1 desktop Windows x64, 2 desktop Windows ARM64, 3 HomeCloud Linux x64, 4 HomeCloud Linux ARM64 |
| Canal | u8 : 1 stable, 2 preview |
| Version | quatre u32 big-endian : majeur, mineur, patch, révision (0 stable ; >0 preview) |
| Taille | u64 big-endian, strictement positive et ≤256 Mio |
| Empreinte | 32 octets SHA-256 du paquet entier |

Aucune autre longueur, magic, valeur ou champ accepté. Ni chemin, URL,
commande, certificat ni clé déclarés par le manifeste. La signature ne
suffit pas : même cible/produit, architecture, canal explicite, version
strictement supérieure au maximum de la version installée et de la plus
haute version déjà acceptée (les deux valeurs doivent être provisionnées
indépendamment et la seconde ne peut être plus basse). Aucun changement de
canal implicite, version symbolique, écrasement ou rollback automatique.
Le contrat ne gère pas la persistance transactionnelle du plafond, la
rotation/révocation des clés ou l'anti-rollback après perte de cet état.

Après authenticité et périmètre, un lecteur local fourni par l'appelant
natif vérifié est consommé : blocs de 64 Kio maximum, taille exacte,
lecture d'un octet supplémentaire pour EOF, puis SHA-256 signé. Erreurs
sources réduites à des catégories statiques ; aucun chemin ou contenu
journalisé. Le lecteur doit être local et borné dans le temps par son
appelant. Le descripteur résultat ne contient ni chemin, handle ou paquet,
ni autorisation d'installation. Le futur opérateur doit conserver et
revalider le handle réel avant toute mutation. Ce module n'ouvre aucun
fichier, n'installe rien et ne télécharge rien ; aucune route, IPC, service,
feature runtime, release ou configuration de transport n'est activée.

Tests synthétiques avec des clés Ed25519 éphémères, non stockées dans le
dépôt : vérification réelle de signature (pas de chiffrement), manifeste altéré,
clé/signature incorrecte, magic/longueur incongrus, mauvaise cible/canal,
rollback/rejeu/version ambiguë, taille nulle/excessive, lecteur court/long,
SHA faux, lecture défaillante et succès multi-fragments. Canal preview et
cible Windows ARM64 vérifiés comme contrat sur données fictives, pas comme
installation Windows physique. Vérifier la CI des cibles et les preuves
réelles avant clôture. Rotation/révocation de clés, source native attestée,
paquet de production signé, sauvegarde vérifiée et plan de migration,
recette de mise à jour/rollback séparée, GO release restent distincts et
PENDING ; les critères #351 et #352 de transport et diffusion ne sont pas
validés par une fixture offline.

## Complément de recette locale ciblée

La recette de capacité globale Content vérifie 8 pairs à 120 requêtes
chacun, puis 64 pour un neuvième (1024 au total), les refus individuels
sans consommation supplémentaire, le refus d'une nouvelle adresse IP malgré son
quota individuel disponible, l'indépendance du quota Authentication,
l'expiration de la fenêtre et le recul horloge. Les instants sont des
fixtures déterministes du moteur, pas des observations de LAN.

La recette TLS loopback existante ajoute une requête de connexion
sur un quota épuisé dont seuls les en-têtes sont transmis : Content-Length
128 octets, aucun octet du corps et socket TLS en écriture toujours ouverte.
La réponse 429 vide, privée et Retry-After 60 doit arriver avant le timeout
applicatif, malgré deux en-têtes de forwarding falsifiés. Cela distingue une
frontière avant l'extracteur Bytes d'un limiteur tardif, sans ouvrir de port
public ni simuler un transport distant. Aucun comportement de production
n'est changé. Les signatures de mise à jour restent une validation offline,
pas une installation, et la dépendance #351 LAN/distant et le GO de diffusion
restent ouverts.
