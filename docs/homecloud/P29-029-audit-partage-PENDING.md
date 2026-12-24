# P29-029 (#342) — audit minimal des partages

Événements locaux en mémoire : création, téléchargement réussi,
révocation, ID opaque non secret uniquement. Aucun bearer, hash,
nom, chemin, payload ou URL ; aucun log stdout ni stockage persistant.
Rétention séparée 64 événements par propriétaire, 64 comptes maximum
(aligné AccountStore), aucun compteur global visible. Refus anonymisés
en compteur interne saturant, jamais reliés à une identité supposée.
Seule session authentifiée propriétaire peut lire ses événements ;
jeton de partage n'est pas une session. Pas d'export global.
Test autorisé/refusé réel : 33/33 Rust Linux.
Références #37/#123/#172. Journal d'audit durable, timestamps,
stratégie rétention/incident et transport public restent DEV PENDING ;
ne pas confondre ce tampon diagnostic avec un audit réglementaire.
