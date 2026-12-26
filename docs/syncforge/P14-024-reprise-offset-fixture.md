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
