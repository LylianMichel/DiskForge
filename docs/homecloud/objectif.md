# HomeCloud — objectif P29-001 (#314)

HomeCloud est le quatrième module de DiskForge Ultimate, aux côtés de DiskForge,
FileForge et SyncForge. Il n'est pas un autre desktop. Le propriétaire d'un
stockage personnel souhaite parcourir son volume distant depuis FileForge,
télécharger/envoyer des fichiers sans exposer de dossiers non consentis,
retrouver des versions et restaurer ses sauvegardes. Une connexion absente
ne doit jamais devenir un volume local fictivement disponible.

## V1.0 visée (proposition, gate DEV PENDING)

- Serveur personnel optionnel sur LAN explicitement activé et authentifié,
  stockage dédié et métadonnées/ACL persistées ; interface commune DiskForge.
- Identifiants opaques, approbation par propriétaire, scope par bibliothèque,
  révocation, quota, partages et versionnement.
- Parcours FileForge du volume distant en lecture seule initialement,
  puis upload/download par flux, vérification d'intégrité et restauration
  distincte après consentement et tests spécifiques. Réutiliser le moteur
  de transfert et les frontières communes, jamais prendre un ID pour un droit.
- Journal minimal sans secret ni chemin absolu ; aucune connexion silencieuse.

Exclusions : pas de projet desktop indépendant, pas de compte public, Internet,
NAT/port public, authentification improvisée, clé réelle, service démarré
automatiquement, accès au système de fichiers du propriétaire, suppression
distante automatique, synchronisation ou restauration destructive.
PCForge reste indépendant. Les modèles et tests de ce socle n'accordent aucun
droit réel, ne lancent aucun serveur et ne transmettent aucune donnée.

## Exemple fictif et critères

Dans la fixture, un propriétaire `fixture-owner` et un lecteur
`fixture-reader` voient une bibliothèque `fixture-library` de 2 objets
artificiels de 3 et 5 octets. L'identifiant de volume `fixture-volume` ne
contient aucune adresse ou chemin. Le lecteur ne voit que la bibliothèque
attribuée et la copie vérifiée se fait vers une cible nouvelle. Un objet
étranger, un droit périmé/révoqué, une connexion absente ou un quota dépassé
génère un refus explicite. Une version différente ou un hash incorrect ne
produit pas de publication ; l'original reste identique. Ce scénario ne
prouve pas une connexion LAN réelle.

DEV doit confirmer les besoins, le scénario, la bibliothèque test et
l'exclusion de toute ressource non autorisée ; l'option réseau reste OFF.
Traçabilité : #78 #86 #87 #136 #193–195 historiques, P07 transferts/scan,
P11 navigateur/volumes, P14 partage/quotas/versions, P29-002..009.
