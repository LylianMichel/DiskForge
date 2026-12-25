# #126 accessibilité
Dépend #125/#119. 3 tests DOM JSDOM fixture : clavier onglets, focus, menu Shift+F10/Escape, annonces et labels. Pas App réelle, ni lecteur d'écran/contraste prouvés. Futur test Windows Narrator, Tab/Shift+Tab/Enter/Escape/flèches, focus visible/restauré, thèmes clair/sombre, zoom 200 %, tailles 1280/1440, double panneau et erreurs, Lylian valide DA. Aucune action native.

## Revue FileForge intégrée — 24 décembre 2026

Socle contrôlé : `dev` `008277c3e0b439d0ddd4739185d184d58e382767`. Le ticket #126 conserve son périmètre et ses dépendances #125/#119. Aucun nouveau ticket ni accès système n'est créé. Les changements ne touchent ni le catalogue natif ni les historiques, la grille, la recherche ou l'état persistant.

| Preuve | Résultat et limite |
|---|---|
| Structure du catalogue, navigation/onglets, filtre | Les boutons natifs, étiquettes des filtres, groupes de panneaux et restitution du focus lors de fermeture d'onglet sont couverts par `tests/frontend/fileforge-a11y.test.mjs`, sur DOM simulé. |
| Métadonnées et fil d'Ariane | Après une nouvelle lecture, les zones `role=status`, `aria-live=polite`, `aria-atomic=true` restent montées et annoncent uniquement des libellés validés de la génération active. Le chargement est visible ; les erreurs gardent une seule alerte et aucun résultat précédent. Les libellés refusés ou tardifs n'apparaissent ni dans la vue ni dans les annonces. Le focus n'est pas déplacé par une réponse asynchrone. |
| Noms Unicode, largeur réduite | Le fil d'Ariane (liste ordonnée, élément courant explicite), les valeurs et dates longues ont des contraintes de largeur et des retours à la ligne. Les boutons de fil d'Ariane conservent une cible CSS minimale de 1,5 rem et le focus visible. Les styles compilés sont contrôlés, pas la géométrie réelle du WebView. |
| Contraste clair doux/sombre et accents | Réutilisation des tokens existants, CSS compilé des filtres/contours testé ; palette autorisée et rapports numériques 4,5:1 testés par `appearance.test.mjs`. Pas d'affirmation de conformité WCAG globale. |
| Tutoriel #463 | `OnboardingHelp` reste non modal : déclencheur avec état ouvert, focus titre après transition explicite, Escape puis retour au déclencheur, ignorer et relancer, disponibilité par module, zéro IPC spontané. `onboarding.test.mjs` couvre les états et la seule préférence d'affichage. #463 reste indépendant et ouvert. |
| Compatibilité Windows réelle | À effectuer sur environnement autorisé : Narrator, Tab/Shift+Tab/Enter/Espace/Escape/flèches, 125 % et 200 % de zoom/échelle, 1280/1440, thèmes clair/sombre et tous accents, double panneau à largeur réduite, erreurs/refus, focus et annonces de métadonnées. Inclure un nom Unicode long et vérifier qu'aucune donnée ancienne n'est lue. Ce rapport ne remplace pas cette recette. |

### Mutualisation et limites

Maintenir les liens P07-035 (#35), P07-036 (#36), P07-038 (#38), P07-040 (#40), P07-041 (#41), P07-042 (#42), P07-043 (#43), P07-044 (#44), sans supprimer ni recopier leurs critères. État observé à cette revue : #36/#38/#40 fermés ; #35/#41/#42/#43/#44 ouverts. Leurs mesures stockage/installation/droits/recette et validations matérielles ne démontrent pas à elles seules l'accessibilité FileForge. Les gates #125 et #119 sont ouvertes.

Les scénarios reproductibles utilisent exclusivement des données synthétiques et un adapter explicite local à JSDOM ; aucune lecture de fichiers utilisateur, de volume réel ou de service réseau. Les tests de données et de refus de `fileforge-metadata.test.mjs` restent nécessaires. `fileforge-metadata-a11y.test.mjs` ajoute les preuves d'annonces stables, de refus/obsolescence, de focus et de styles compilés. CI Linux/Windows et revue DEV doivent encore être satisfaites avant toute décision de clôture.

Les dates restent validées dans la plage Date ECMAScript (±8 640 000 000 000 secondes), avec un contrôle défensif du résultat avant affichage ISO. Le test couvre exactement les deux bornes et le refus au-delà (entiers encore représentables), sans exception de rendu ni ancienne annonce.
