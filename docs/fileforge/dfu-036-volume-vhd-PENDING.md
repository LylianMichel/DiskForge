# DFU-036 — recette VHD cloud (preuve partielle)

PR de recette, pas de changement du moteur, du frontend, des autorisations ou de l'IPC. Le workflow s'exécute uniquement sur la branche de test exacte et un runner GitHub Windows ARM64 jetable, après attestation des capacités sans installation. La recette crée une image dynamique NTFS de 128 Mio uniquement, borne le backing à 256 Mio et exige 2 Gio libres sur l'hôte. Elle réutilise les garde-fous de DFU-008 : fichier unique, identité de fichier, identité de disque virtuel, partition et volume exacts, exclusion des disques initiaux/système, inventaire initial/final. Elle échoue sans tenter de réparer un disque non identifié.

Vérifications attendues :
- Détection et choix explicite de l'identifiant du VHD, GUID de volume et identité réelle de racine, refus d'un chemin fourni en clair.
- Annulation du permis de sélection, lecture du catalogue avec pagination, inspection et breadcrumb. Les répertoires protégés, autres profils fictifs, secret, élément caché et jonction fictive ne figurent pas dans les résultats.
- Pas de capacité d'écriture du catalogue ; comparaison avant/après des empreintes, tailles, attributs et dates de modification des sentinelles fictives. Cela ne constitue pas une preuve kernel exhaustive sur toutes les lectures/écritures.
- Annulation du scan demandée ; sur un si petit VHD il peut avoir terminé avant cette demande (annulation idempotente), donc pas de preuve d'interruption active.
- Démontage précis de l'image, reconstruction de la seule identité de volume capturée dans un second processus, refus de réouverture ; ce n'est pas un test de déconnexion physique pendant un scan ou une session GUI active.
- Nettoyage de l'image attestée, contrôle de l'inventaire physique et de la capacité de l'hôte inchangée selon les bornes du script.

La réussite n'est acquise que si le job opt-in exact est vert. Permissions ACL Windows refusées sur matériel réel, profil courant sur le volume OS, USB physique, capture/acceptation Stitch, intégration et dépendances #107/#119 restent à vérifier. Aucune clôture de #361 ni de #365.
