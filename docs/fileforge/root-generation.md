# P11-019 (#106), dépendance DFU-012 (#96) — génération de catalogue entre processus

Les références FileForge sont des corrélations d'observations bornées, pas
des autorisations. Jusqu'ici, le catalogue utilisait root-{sequence} à partir
d'un compteur propre au processus : deux nouveaux exécutables pouvaient
attribuer le même root_id et le même ID local à deux observations distinctes.
Le stockage de reprise ne conserve aucun EntryRef, mais un client qui garde
une ancienne référence hors session pouvait la présenter après redémarrage.

La génération conserve exactement le contrat numérique existant et la borne
de 64 caractères : root- suivi de 39 décimales de 128 bits d'entropie système
fraîche par catalogue, puis 20 décimales du compteur u64 non réutilisable dans
le même processus. Le backend utilise getrandom 0.2.17, version déjà verrouillée
dans les dépendances Desktop/HomeCloud. Aucun timestamp, identité machine,
chemin ou stockage ne participe ; aucun fallback si le générateur échoue,
si l'entropie est nulle ou si le compteur est épuisé. Collision
inter-processus pour le même compteur : probabilité 2^-128 avec le générateur
système opérationnel (pas une promesse d'impossibilité mathématique).
Le compteur local assure une valeur différente dans un même processus même
si l'entropie se répète. Les catalogues recréés gardent le périmètre et les
contrôles déjà existants, sans nouvelle IPC, changement de permission, droit
implicite ou reprise automatique.

Recette : test unitaire d'échec/valeur nulle/épuisement de la source, répétition
d'entropie synthétique et respect du contrat ; test d'intégration
fresh_processes_never_replay_an_old_root_reference avec deux exécutables
indépendants, chacun son premier catalogue et sa première entrée dans un
dossier temporaire propre. L'ID d'entrée local est volontairement identique,
le scope doit être différent ; inspection, listage et ancienne référence
parent sont refusés, les nouvelles références fonctionnent. Aucun chemin
synthétique ou utilisateur n'est transporté entre processus, seulement la
référence fictive.

Cette correction ne remplace pas la revalidation d'identité/ACL, ni le
sélecteur natif réel, ni les recettes Windows/USB/redémarrage de l'interface.
Elle contribue à #106, sans clôturer le jalon à elle seule.
