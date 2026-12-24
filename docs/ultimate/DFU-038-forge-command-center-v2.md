# DFU-038 • Forge Command Center V2 (Storage Suite)

## Source exacte et revue

Travail tiré du seul ZIP Stitch V2 fourni pour la DA, nommé
`stitch_diskforge_ultimate_storage_suite (1).zip` (2 268 827 octets, SHA-256
`26a5a9ebf05e2554c57c7ca4f01e29963fddd28a26b532f46252a5ccd9b65e14`).
20 entrées contrôlées (pas de chemin sortant, lien symbolique ou fichier
chiffré). Lecture statique de `forge_command_center_v2.md`, des six HTML
et des six captures PNG ; les HTML/scripts exportés n'ont pas été exécutés.
Aucune copie de leurs données fictives, images de jeux, URL d'assets ou
scripts CDN dans la branche.

Points forts : graphite industriel peu décoratif, orange utilisé avec
parcimonie, densité technique, hiérarchie des surfaces ; l'inspecteur et
le double panneau rapprochent analyse et navigation de fichiers. Le tableau
de bord articule volumes, cartographie, groupes volumineux et opérations.
Points à améliorer : certaines légendes très petites, risque d'un dashboard
saturé, groupes redondants, et actions/données de démo à ne jamais présenter
comme disponibles. Le clair initial du fichier utilise des panneaux blancs.

## Adaptations livrées

- Coque groupée : Aperçu, **DiskForge**, **FileForge**, **SyncForge**,
  **HomeCloud**. Routes historiques inchangées et fonctions réelles
  conservées, groupement visuel seul. Bibliothèque de jeux locale sous
  FileForge ; les futures intégrations SyncForge/HomeCloud sont explicitement
  non complètes et sans lien d'action actif. Pas de HomeCloud avant vrai
  branchement ; son URL réservée affiche l'état indisponible sans IPC.
  Forge Store, PCForge/System et GameForge ne sont pas inclus dans cette
  navigation. Ils restent des applications/suites séparées.
- Graphite du MD (fond #0C0E12, latéral #101318, carte #15191F, élevé
  #1C2129, bordure #292F38, accent Forge #F97316). Clair doux : fond
  #F2EEE7, latéral #EDE8DF, carte #F8F5EF, élevé #E9E3D8, aucun blanc pur
  comme surface principale ; texte #24211F, secondaire #514C45.
- Choix <strong>Apparence</strong> dans la barre latérale : sombre, clair
  doux, cinq accents (Cuivre Forge, Saphir, Jade, Améthyste, Grenat) et
  réinitialisation. Seuls deux identifiants visuels allowlistés restent
  localement dans localStorage : aucun chemin, rapport, clé, réseau,
  permission, scan, ou activation de module. Le bouton de thème préexistant
  fonctionne toujours. États choisis accessibles via aria-pressed, labels,
  focus, clavier, contraste mesuré dans les tests pour les couleurs
  sélectionnables et textes principaux ; pas d'animation décorative.
- Cartes/résumés, treemap colorée et répartition de types : couleurs de
  visualisation fixes, séparées de l'accent. Couleurs associées aux groupes
  réellement observés et non à une classification fictive des usages.
- Densité technique : échelle de texte remontée à 13 px pour les petits
  contenus, chiffres monospace, grille 4/8 px, rayons 4/6/8 px, barre latérale
  232 px, panneaux et inspecteur adaptés à la largeur. On conserve les
  polices locales Geist/Geist Mono déjà installées, proches des fontes de la
  maquette (Inter/JetBrains Mono) plutôt que dépendre d'un CDN tiers.

## Correspondance des six écrans fournis

| Export Stitch | Adaptation React/TS dans le produit |
|---|---|
| v2_main_dashboard | Six indicateurs (capacité, occupation, libre, volumes, fichiers observés, groupes de doublons mesurés), cartes des volumes déjà inventoriés, treemap proportionnelle, répartition de types et groupes volumineux, état de transfert déjà observé ; raccourcis vers routes existantes. Aucune valeur fictive ni nouvel appel natif. |
| v2_dual_pane_explorer | Double panneau natif existant préservé sur une même racine choisie ; panneaux plus compacts, pas de transfert implicite entre eux. |
| v2_storage_analysis | Treemap existante par groupe mesuré, couleurs de séries indépendantes de l'accent, détail et navigation soumise aux garde-fous existants. |
| v2_smart_library | Section Bibliothèque intelligente / types réellement observés : filtres locaux, cartes de type, nombre/tailles du rapport ; rapport cache/partiel signalé. Ni détection automatique de programmes/jeux/projets ni opérations sur groupes simulées. |
| v2_file_explorer | Liste/fil d'Ariane/détails et onglets natifs conservés, inspecteur placé à droite si espace suffisant, affichage empilé en double panneau étroit. Pas d'activation de grille fixture native ni nouvelle permission. |
| v2_games_library | Grille/ tableau optionnels, titres, client, disque et taille déclarée des manifestes sélectionnés ; inspecteur et politique de migration existants. Icône générique locale au lieu d'images fictives/externes. Pas de bouton Lancer ou effacer cache opérationnel. |

Les écrans SyncForge / versions et HomeCloud ne sont pas présents dans le ZIP.
Les futures vues reprennent les tokens, mais pas de faux transport, outil de
sauvegarde, synchronisation ou action distante. La fenêtre de système native
est conservée, sans faux contrôles Windows ni faux centre de notifications,
recherche globale ou raccourci Ctrl+K. Barre de statut native = état déjà
observé, pas débit, fréquence, opération ou réseau simulés.

## Validation

- Build TypeScript/Vite réussi (avertissement de taille bundle connu après
  ajout du dashboard ; aucune nouvelle dépendance).
- Tests DOM : parcours existants scanner, analyse, exploration, doublons,
  transfert, rapport, jeux, navigation ; contrôle de contraste 4,5:1 pour les
  cinq accents sur surfaces structurantes, couleurs de texte/conteneurs et
  états de survol, préférences persistées/reset, données invalides filtrées,
  aucune requête supplémentaire due au thème. Test spécifique des nouveaux
  panneaux du dashboard, bibliothèque de types et basculement grille/table
  sur fixtures injectées, sans accès supplémentaire au stockage.
- Captures Stitch effectivement inspectées. Tentative de capture comparative
  du rendu local via Playwright/Chromium : wrapper Chromium présent mais
  binaire absent ; téléchargement de Chromium Headless Shell en environnement
  isolé échoué (ECONNRESET). Aucun screenshot du nouveau rendu ni validation
  pixel-perfect revendiqués. Contrôle visuel Windows/WebView2 par le
  développeur avant GO. Aucun accès au PC/HDD ni test sur fichiers personnels.

L'intégration de cette DA est purement frontend. Conserver intégralement les
raccordements natifs des branches #364, #367, #368 et suivantes lors de
l'intégration ; les tests de sécurité/fonctionnels de ces branches restent
applicables.
