# P11-019 (#106) — pont de reprise candidat, non activé

Ce changement prépare un point d'entrée Tauri et un parcours de navigateur
explicite pour la reprise du backend natif de #104. **Les deux gardes restent
à false** (`RESUME_RUNTIME_ALLOWED` Rust et `NATIVE_RESUME_CANDIDATE`
renderer). Aucune fenêtre, consultation de session ni écriture de session
ne peut être déclenchée dans le produit standard par ce pont. Les trois IPC
de disposition existants restent indépendants et inchangés.

## Contrat et limites

- La sauvegarde candidate n'est proposée qu'avec un adaptateur explicitement
  fourni. Elle nécessite des observations de pages validées de tous les
  onglets et du panneau droit (si présent) ; une navigation pending ou en
  erreur refuse la sauvegarde. Aucun autosave au montage, au changement de
  vue ou à l'arrêt.
- Les objets traversant le pont identifient le propriétaire déjà sélectionné
  par une génération et des références opaques. Aucun chemin, libellé,
  empreinte persistée, booléen de consentement libre, job ou fichier n'est
  accepté. Le dialogue natif explicite précède la sauvegarde ; le backend
  revérifie les références et les limites, conserve exclusivement les
  empreintes salées déjà définies dans #104.
- La reprise candidate exige une racine fermée, une lecture d'aperçu native
  à la demande, le consentement au résumé puis une sélection de dossier
  indépendante. Le témoin reste en mémoire native ; l'annulation, l'absence
  du disque et la substitution refusent la reprise entière sans réécriture.
  Les onglets, historiques, curseurs, favoris et panneaux ne sont publiés
  qu'après réconciliation de toutes les références et renouvellement de
  leur génération. Les noms de favoris sont réactualisés lorsqu'ils sont
  observés dans une page, jamais restitués depuis un chemin stocké.
- Le candidat ne déplace ni n'ouvre de fichier et n'ajoute ni capacité Tauri,
  ni permission système, ni réseau. L'échange de références en mémoire
  reste strictement à l'intérieur de cette racine et n'est pas une
  autorisation de copie.
- Les tests UI injectent un adaptateur synthétique ; ils ne sollicitent pas
  l'IPC système. Le test Rust d'interaction injecte des callbacks de
  consentement/choix sur une fixture réelle et contrôle l'annulation,
  l'absence, le renouvellement des références et l'intégrité de la base.
  La garde statique maintient l'interdiction d'activation et limite les deux
  signatures IPC, le refus avant consultation/écriture et les accès au
  propriétaire natif au module candidat dédié.

## Recette restant à réaliser

Après CI verte et revue explicite, préparer une **recette séparée Windows**
sur des dossiers fictifs et une autorisation distincte. Vérifier deux onglets
avec historiques avant/arrière, favoris, double panneau, sauvegarde
explicitement confirmée, fermeture complète et nouveau processus.
Ne jamais utiliser de vrai dossier utilisateur. Tester l'absence de disque
(VHD ou périphérique de test autorisé), annulation avant et après le
sélecteur, déplacement/substitution uniquement dans une fixture, puis
nouvelle racine correcte. Vérifier refus total, aucune consultation automatique,
base de session inchangée et génération fraîche. La recette de l'interface
native et la décision #106 restent ouvertes ; ce pont dormant n'est **ni
une activation, ni la validation du jalon**.
