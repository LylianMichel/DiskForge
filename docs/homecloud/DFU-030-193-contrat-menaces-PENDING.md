# DFU-030 (#193) — HomeCloud facultatif : contrat et menace distante

**PENDING / préparation de la V7.0.** Base : DFU-023 (#186), candidat
`6d14c0ff6287fefa9f5dcd72c477b7116c6a2e2b`. Ni choix de fournisseur
définitif ni consentement de connexion. Aucune connexion, aucun compte, aucun
port public, aucun transfert ou coût. Pas de nouvelle permission Tauri.

## Choix proposé (à valider par le développeur)

| Protocole | Atouts | Limites et contraintes |
|---|---|---|
| WebDAV sur HTTPS, instance privée (par exemple Nextcloud dédiée) | Ressources et collections ; lecture GET / PROPFIND Depth 0 ou 1 ; hébergement administré par l'utilisateur possible | Authentification par compte/app-password dédiée ; autorisation de lecture sur le serveur indispensable ; ETag et quota peuvent ne pas être fournis ; versions non standard ; XML non fiable |
| S3 / compatible S3 | Objets, API signée, préfixes et versions si configurées ; autorisations séparables | Coût et permissions du compte/bucket à vérifier ; ETag non assimilable à SHA-256, sémantique de dossiers simulée ; pas de fournisseur ni bucket choisi |
| SyncForge direct existant (hors HomeCloud) | Contrats de chemins, grants, quota et journaux réutilisables | Transport réel et appairage pas encore validés ; ne pas inventer un second protocole distant |

Préférence : **WebDAV HTTPS en lecture seule**, sur partage de test privé
confiné et compte dédié à privilèges minimaux. Ne pas traiter une app-password
comme une ACL : le serveur doit réellement interdire les écritures et les
autres chemins. S3 reste un futur adaptateur indépendant. Comparaison issue
des docs officielles consultées le 24/12/2026 :

- [RFC 4918, §§9.1 et 20](https://www.rfc-editor.org/rfc/rfc4918.html)
- [Nextcloud WebDAV : Basic File & Folder Operations](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/WebDAV/basic.html)
- [RFC 6578 : Collection Synchronization](https://www.rfc-editor.org/info/rfc6578/)
- [Amazon S3 GetObject et versions](https://docs.aws.amazon.com/AmazonS3/latest/API/API_GetObject.html)
- [Amazon S3 autorisations/prefixes](https://docs.aws.amazon.com/AmazonS3/latest/userguide/amazon-s3-policy-keys.html)

## Frontière proposée

Le Rust natif reste l'autorité ; React reçoit un statut minimal, jamais un
secret ou URL avec identifiants. Le futur adaptateur peut lire une collection
autorisée, ses métadonnées et une version exacte d'un objet. La maquette
applique la politique aux chemins segmentés avec `RelativeName` de
SyncForge, refuse les alias/encodages ambigus et vérifie le préfixe par segment.
Restriction volontaire ASCII dans la fixture, sans revendiquer Unicode ou
identité NTFS réelle. Le contrat ne contient qu'un identifiant fictif de
racine/sujet, révision, expiration, scopes lecture, quota et limites.
Une réponse de la fixture n'accorde aucun droit réel.

Le futur adaptateur doit utiliser une origine et un préfixe explicitement
autorisés, HTTPS vérifié, aucune redirection vers une origine non approuvée,
ni URL fournie par le serveur interprétée sans validation canonique. Pas
de discovery automatique, aucun port entrant, aucun fallback HTTP. Seulement
GET et PROPFIND borné ; PUT, DELETE, MOVE, COPY, MKCOL, LOCK et écriture locale
automatique interdits. Les href/URLs échappées, XML avec entités externes,
réponses inattendues, liens et chemins parents sont des entrées hostiles.
La reprise requiert identité de version stable et revalidation du grant ; un
ETag opaque ou une date seule ne prouve ni contenu ni version stable.

## Menaces et contrôles (preuves réelles encore nécessaires)

| Menace | Contrôle obligatoire |
|---|---|
| Fuite de jeton/origine ou SSRF | secret via coffre local et référence opaque ; pas de journal/debug/IPC contenant secret ; origine fixée, pas de redirections automatiques, TLS validé ; jamais de contournement |
| Extension de scope ou réponse hostile | préfixe serveur et client, décodage unique, alias/collisions refusés, pas de symlink/reparse, parsing XML sans DTD ni entités externes, allocation/temps bornés |
| Expiration / révocation / offline | vérification avant chaque tranche ; stop, confirmation et reconnexion explicite ; pas de données obsolètes présentées comme fraîches |
| Quota / extraction massive | limite requêtes, taille objet, octets session et entrées ; pas de collecte ou réessai non bornés ; consommation/facturation inconnue = refus par défaut |
| Ransomware / remplacement / corruption | aucun delete distant, versions/garde de rétention côté fournisseur à confirmer ; aucun ETag pris pour SHA-256 ; vérification d'intégrité via manifest indépendant authentifié, restauration vers cible distincte sans écrasement |
| MITM / archive lisible | TLS avec identité réelle ; chiffrement côté client authentifié et clés/récupération à définir selon menace (TLS protège transit seulement) |

## Gate développeur à venir

1. Choisir et approuver instance/protocole, conditions/coûts, périmètre,
   propriétaire, compte dédié, conservation, quota et mécanisme de révocation.
2. Vérifier privilèges côté serveur, politique de chiffrement/authentification,
   expiration, certificat, refus d'origine et comportement hors ligne.
3. Valider Windows ARM64/x64 et Linux selon plateformes revendiquées ; les
   tests Rust ici sont exclusivement synthétiques hors réseau.
4. Ne jamais activer HomeCloud sans GO de #186 et des tickets #193–195.

Ce fichier constitue la proposition pour décision, et non une validation de
fournisseur. La fixture de #193 teste uniquement les règles de lecture et
de confinement lexical ; #194 et #195 ajoutent les preuves hors réseau.
