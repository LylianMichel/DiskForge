# #162 — vraie continuation mTLS à offset non nul (fixture uniquement)

Ce candidat complète, sans remplacer, #576 (retransmission depuis zéro) et
#577 (composition des octets complets avec le publisher Linux fixture).
Aucune de ces branches ne constitue la validation cible du jalon V0.3.

La nouvelle preuve Linux utilise le même `GrantPolicy` en mémoire et la même
identité de pair approuvée entre deux sessions TLS1.3 distinctes. Le grant
initial est issu d'un vrai PairingReceipt mTLS, suivi d'une confirmation
propriétaire séparée. Le nouvel exporter TLS lie le plan immuable, la version
source fictive, le scope et sa génération, l'epoch, les pins, le nonce de
checkpoint, le nonce de session, l'offset et le SHA du préfixe. L'ancien grant
n'est pas renouvelé ni recréé : révocation/expiry/epoch restent effectifs.

La coupure est réelle (duplex interrompu sans close_notify) après un premier
bloc complet de 128 Kio et 17 octets du deuxième bloc. Seul le préfixe complet
vérifié est retenu en mémoire zeroizing, jamais un hash state ou offset
affirmé par le pair. Avant chaque continuation, le récepteur rehash depuis
l'octet zéro et compare chaque bloc retenu à la source synthétique indépendante
et à son plan immuable. Quota total (pas seulement reste), frontière exacte,
scope et identité doivent correspondre. La nouvelle confirmation owner et
la nouvelle observation du grant précèdent les lectures de payload. Le
ledger exact est reconstruit uniquement après cette observation, et chaque
bloc restant reçoit une nouvelle décision de grant. Le sender transmet à
partir de l'offset observé non nul ; les auditeurs vérifient le nombre d'octets
réellement émis et lus. SHA par bloc, SHA indépendant final et EOF exact
conditionnent le succès. Un bloc incomplet n'est jamais retenu.

Cas négatifs : préfixe/hash/frontière invalides, quota/plan/source/scope
modifiés, absence confirmation, révocation, epoch ou pin incorrect, challenge
ancien rejoué, grant réellement expiré, suffixe corrompu et rejeu d'un
checkpoint complet. Une tentative refusée scelle le candidat. Une expiration
ou arrêt de processus perd toute confiance : nouveau plan depuis zéro.

Périmètre test-only, limite totale 3 × 128 Kio, 3 blocs ; aucune lecture
de fichier utilisateur, aucun chemin réel, écriture native de contenu,
IPC, service, LAN, dépendance ou lockfile. Les identités de source et les
confirmations owner sont synthétiques, pas une preuve native. Les résultats
doivent être lus dans le CI exact. #162 reste **NO-GO** : cible DEV et
intégration de la reprise native persistante si requise restent à démontrer.
Pas de tag, publication runtime ou clôture. #163 reste distinct.

## Complément : nouvelle authentification et ancrage propriétaire vivant

Cette nouvelle recette **test-only Linux** est distincte du maintien de
l'ancien grant décrit ci-dessus. Une véritable session mTLS fictive
est coupée pendant le troisième bloc après deux blocs complets vérifiés.
Le sender vérifie le MAC de l'ACK du troisième bloc (émis par le
récepteur uniquement après les deux blocs précédents vérifiés et
enregistrés). Le propriétaire de fixture garde indépendamment cette
observation, le digest du transcript authentifié, le plan/source, le
scope, les pins et le nonce de transfert déjà convenu. Il dérive
l'offset/génération et le SHA préfixe de **ses propres octets source**,
pas d'un offset ni d'une empreinte affirmés par le candidat.

Le préfixe et son nombre de blocs fictifs sont écrits et synchronisés dans
un fichier privé de fixture à création exclusive. L'ancien tampon est
abandonné puis le fichier borné est rouvert. Les autres métadonnées
historiques restent des valeurs de recette, aucun bearer, grant,
réponse d'appariement ou clé n'est restauré depuis un fichier. Ce n'est
pas l'adaptateur natif SQLite de #583/#588 ni un redémarrage réel de
l'ensemble des processus.

La politique propriétaire **reste vivante** : elle révoque l'ancien
appariement ; l'ancre indépendante est consommée une seule fois
(y compris en cas de refus), puis un **nouvel** appariement mTLS et
une confirmation propriétaire synthétique séparée créent un nouveau
grant de fixture. Le nonce d'appariement doit changer, les pins et le
plan historique rester identiques ; le nouveau transcript lie aussi
le digest de l'ancienne observation et sa génération. La relecture
des octets depuis zéro, l'observation du nouveau grant avant lecture,
le nombre exact d'octets restants, les hashes et EOF doivent tous
réussir. Le nouveau grant est révoqué à la fin, succès ou refus.

Recettes négatives : restauration cohérente d'un préfixe non nul
plus ancien qui passe la relecture locale mais est refusé par l'ancre
encore vivante ; absence de confirmation indépendante ; ancien MAC
rejoué sur nouvel exporter ; ancre révoquée ; epoch propriétaire
avancé ; rejeu d'une ancre consommée. Aucun payload ne doit circuler
sur ces tentatives refusées. Consulter le CI du SHA exact.

Cette observation propriétaire indépendante n'est **ni persistante, ni
protégée contre son propre rollback, ni un véritable propriétaire
natif**. La fixture montre seulement un cas où une ancre indépendante
encore disponible empêche une restauration de préfixe côté récepteur et
où une nouvelle autorisation synthétique est requise. Elle ne démontre
pas les protections nécessaires si le propriétaire redémarre, si les
deux états sont restaurés, ou si le stockage local est remplacé.
Aucun couplage aux handles natifs ou à la DB #583/#588, service, LAN,
IPC, permission, dépendance ou publication d'octets utilisateur.
#162 demeure **NO-GO** : ancre propriétaire indépendante protégée,
confirmation native réelle, reprise réellement couplée au checkpoint
persistant et recette cible DEV sont requises. Aucun tag ni clôture.
