# DFU-020 — coordinateur de réception privé, candidat dormant

Réf. #163, #158–162, #577 et #578. Préparation de code de bibliothèque,
pas un transport activé. Les fonctions publiques de pairage continuent
à rendre seulement le reçu ; le flux TLS est conservé exclusivement par
un type privé après le même handshake mTLS WebPKI/TLS1.3, ALPN, empreintes,
challenge exporter et approbation consommée. Un second exporter distinct
lie le protocole privé au **même** canal/challenge ; ni reprise de reçu
historique ni combinaison d'un reçu et d'un flux arbitraire.

Le plan local est borné : objet/version opaques, génération et droits de
dossier, compte exact et SHA-256 indépendante attendue, hash par bloc.
Les blocs mesurent au plus 64 Kio, au maximum 127 blocs/8 323 072 octets
(256 observations de droit maximum = 1 avant réception, 2 par bloc, 1
avant scellement). Quota indépendant local et capacité mémoire réservée
au plus à cette borne. Un contrôle de droit/epoch/annulation précède
chaque bloc et un second sous mutex protège son ajout au buffer.
Pas d'attente réseau sous verrou. Refus avant scellement si révocation,
scope changé, mauvais tag, mauvais hash, troncature ou suffixe.
Le buffer et le bloc temporaire sont zeroizing ; pas de logs ni secrets
persistés. La garde de grant révoque à la fin, erreur, délai ou abandon
et garde la tombstone de non-rejeu. Le type scellé est privé, non
sérialisable et ne donne aucune autorité de publier. Les tests TLS utilisent
duplex mémoire et certificats synthétiques éphémères Linux.

## Limites / NO-GO

Le module n'a aucun appelant de production, aucun changement de manifestes,
lockfiles, feature par défaut, configuration Tauri, runtime, IPC, socket,
LAN, serveur, droits ni écriture de fichier utilisateur. Pas d'API
publique de construction ou publication. La portée opaque du dossier et
l'identité opaque source ne sont pas un handle NTFS ni une preuve de
sélection native. Les tests ne sont pas une preuve d'authentification
de deux PCs réels et révocation réseau distribué. Quota de **cette**
réception mémoire, pas une réservation de disque ni un budget global
persisté. Annulation/révocation observées aux frontières de bloc, pas
une promesse d'arrêt instantané d'une lecture TLS déjà en cours.

Un futur bridge doit obtenir son autorité de la sélection native et
consentement distincts, capturer handle stable, identité volume/fichier,
génération, réserver quota, revalider droit avant écriture et publication
et synchroniser la révocation locale avec le point de commit. Ne pas
rendre publiques les primitives privées `PreparedRemoteRestore::publish`
ou `RemoteRestoreJournal` ni s'appuyer sur un booléen renderer. La preuve
#83 de panne/journal et #161 de publication ne doit pas être dupliquée.
La reprise durable #162 nécessite un checkpoint privé par identité/
plan/offset/empreinte préfixe, fsync data puis checkpoint monotone,
nouveau consentement/mTLS, rehash préfixe et nouvelle validation de
l'identité ; la preuve #578 en mémoire n'est pas cette persistance.
Le résultat #163 reste NO-GO jusqu'à la recette native, réseau réel et
révocation avec les deux appareils approuvés.
