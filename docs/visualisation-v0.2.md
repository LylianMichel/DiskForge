# P07-016 — Treemap et tableau natifs

Les maquettes Stitch restent utilisables en navigateur (données explicitement fictives). En Tauri, le même système de couleurs, la barre de navigation, la cartographie et son inspecteur reçoivent des métadonnées réellement observées.

- Cartographie : partition non chevauchante du dossier sélectionné (sous-dossiers immédiats + fichiers à la racine) ou regroupement par extension. Rectangles proportionnels aux octets logiques connus, sélection clavier/souris et détails. Maximum 30 groupes individuels puis un groupe « Autres » ; les groupes à taille inconnue ou nulle restent dans le tableau et ne sont pas représentés par une fausse surface.
- L'explorateur expose le tableau des fichiers réellement observés et la page « Fichiers volumineux » ceux strictement supérieurs à 1 Go (1 000 000 000 octets). Tri par taille ou chemin, pagination de 100 résultats maximum, tailles inconnues à la fin du tri par taille. La requête native `scan_files` ne reçoit ni chemin disque ni droit d'accès supplémentaire ; elle ne lit que l'inventaire en mémoire du dernier rapport terminal.
- Nouvelle analyse : anciens résultats supprimés ; un identifiant obsolète est refusé. Annulation/limite : résultats explicitement partiels. Échec : pas de valeurs inventées.
- La recherche par extension/date et le cache persistant sont les tickets suivants. Aucun transfert, suppression, accès privilégié ou persistance de chemins n'est introduit ici.

Tests natifs Linux : 7/7 réussis, dont pagination sur 150 fichiers, seuil strict, tri, rapport réel et rejet des anciens identifiants. Validation ARM64 en CI et interactive sur PC à effectuer.

Frontend : compilation TypeScript/Vite réussie, 3/3 tests DOM (navigation Stitch, états et annulation, proportions 75/25, tri, pagination et erreur/reprise).
