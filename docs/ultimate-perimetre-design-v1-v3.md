# DFU-003 (#78) — Périmètre, design et versions V1 → V3

**Brouillon de décision, non accepté.** Sprint 8, V1.1 — Socle Ultimate.
Responsable principal : DEV ; dépend de DFU-002 (#77). Ce document prépare
une dernière décision de périmètre et les maquettes à fournir, sans changer
la DA, les routes, les permissions ou les versions existantes. Aucun
nouvel écran FileForge ou SyncForge n'a encore été validé dans ce document.

## 1. Références et décisions déjà établies

- Roadmap originale `32-diskforge-ultimate.md`, copie du 23/12/2026 :
  sections 1–8 (périmètre, ordre, architecture, design, garde-fous,
  correspondances et DFU), annexes P11/P14. Elle décrit une proposition,
  non un état de réalisation. Les trois roadmaps historiques et leurs
  132 identifiants restent inchangés.
- `docs/frontend-stitch.md` et le code `src/stitch/`, `tailwind.config.cjs` :
  les huit écrans initiaux et le design system Stitch constituent la base
  visuelle DiskForge approuvée. Le ZIP Stitch supplémentaire reçu
  (`stitch_diskforge_storage_analyzer (1).zip`) contient deux écrans
  Bibliothèques de jeux et Rapports/restauration ; ce sont les références
  des développements V0.5/V0.9. Les mockups comportent des données et actions
  d'exemple, pas des capacités natives prouvées. Les actions fictives de
  jonction, purge ou suppression ne peuvent pas devenir des affordances
  actives sans contrat et preuve.
- GitHub : [#78](https://github.com/LylianMichel/DiskForge/issues/78),
  [#79](https://github.com/LylianMichel/DiskForge/issues/79),
  [#85 DFU-010 shell modulaire](https://github.com/LylianMichel/DiskForge/issues/85),
  [#86 DFU-011 validation](https://github.com/LylianMichel/DiskForge/issues/86).
- Produit existant **DiskForge**, dépôt unique, package et profil local
  existants. « Ultimate » désigne la réunification de la roadmap ; conserver
  le nom commercial DiskForge jusqu'à décision explicite. FileForge et
  SyncForge deviennent des modules du même produit, pas des applications
  supplémentaires. Aucune réécriture, nouvel installateur ou seconde base
  imposés par ce choix.

## 2. Périmètre proposé et portes de livraison

| Livraison globale | Scope indispensable | Jalon et dépendance | Exclusions / condition de livraison |
|---|---|---|---|
| V1.0 DiskForge classique | P07 : inventaire/volumes, visualisation, gros fichiers, doublons, copie par blocs vérifiée et journal, inventaire de jeux conservateur, rapport/export/restauration assistée, installateur | S0–S7, P07-044 (#44), DFU-004 (#79) | Stabiliser ce qui existe ; aucune déclaration de V1.0 stable ou de migration réelle jeu/client si les preuves manquent. |
| V1.1 socle partagé | Contrats Rust/IPC, racines autorisées, scanner/index communs, opérations et jobs partagés, migration SQLite sur copie, shell modulaire et flags | S8 DFU-005–011 (#80–86), dépend de DFU-004 | Conserver anciennes routes et données. FileForge/SyncForge non actifs tant que non implémentés. Contrats et tests de régression avant changement. |
| V2.0 FileForge intégré | Navigation de racines sélectionnées, liste/grille, onglets/favoris/session, double panneau, recherche annulable, copie/renommage/déplacement contrôlés, aperçu sûr, historique et corbeille si supportée | R2, P11-001–044 + DFU-012–016, sprints 9–14 | Réutilisation des moteurs V1.1. Pas d'association de fichiers détournée, pas de remplacement d'Explorer Windows, pas de suppression définitive à la place d'une corbeille indisponible. |
| V3.0 SyncForge intégré | Index/versions/watcher + réconciliation, manifeste et diff validés, appairage LAN TLS vérifié, droits par appareil/dossier, transferts bornés, conflits qui préservent les deux versions, horaires/quota, sauvegarde distincte et restauration | R3, P14-001–044 + DFU-017–023, sprints 15–21 | Pas de cloud obligatoire, pas de port Internet ouvert, pas de suppression distante par défaut, pas de service admin permanent. Deux appareils réels autorisés et revue sécurité avant stable. |

Les ajouts PCForge Storage (V4.0), AppForge (V5.0), adaptateurs GameForge
étendus (V6.0), HomeCloud (V7.0) et assistant (V8.0) restent optionnels et hors
V1–V3. Aucun rapprochement forcé de GameBoost/FPS Advisor, DriverForge ou
d'un OS complet. Les fonctions jeu actuelles P07 ne sont pas remplacées par
un nouveau client de lancement.

Le planning respecte les portes historiques :

```text
V1.0 : P07-001..044 + validation 79
V1.1 : DFU-005..011 (contrats → chemins → moteurs → données/UI → validation)
V2.0 : P11-001..009 → DFU-012 → P11-010..019 → DFU-013
       → P11-020..024 → DFU-014 → P11-025..029 → DFU-015
       → P11-030..044 → DFU-016
V3.0 : P14-001..009 → DFU-017 → P14-010..014 → DFU-018
       → P14-015..019 → DFU-019 → P14-020..024 → DFU-020
       → P14-025..029 → DFU-021 → P14-030..034 → DFU-022
       → P14-035..044 → DFU-023
```

La préparation indépendante de documents/fixtures peut se faire en parallèle ;
la validation et l'intégration suivent les dépendances. Les anciens jalons
V0.x de P11/P14 ne deviennent pas des versions publiques indépendantes.
La numérotation technique actuelle ne doit pas être changée par ce
document ; proposer un tag/RC dans #44 et synchroniser manifests/verrous
seulement avec décision explicite et preuves. Le socle cloud seul n'est pas
une version installée et validée.

## 3. Direction artistique à ne pas remplacer

Le code actuel inspecté utilise :
- `src/stitch/Sidebar.tsx` : sidebar verticale rétractable 240/64 px,
  icônes Lucide 16 px, libellés, état actif orange, haut de page de 56 px.
- `src/App.tsx` / `src/stitch/viewState.ts` : hash routes historiques,
  démo web distincte de Tauri natif, thème clair/sombre sauvegardé sous la
  clé existante `diskforge-theme`.
- `tailwind.config.cjs` : couleurs réellement définies, pas une palette
  proposée au hasard.

| Élément | Valeur de référence dans le code |
|---|---|
| Accent / survol | `#F97316` / `#EA580C` |
| Sombre fond / sidebar / carte | `#0B0C0E` / `#111317` / `#16191E` |
| Sombre sélection / texte | `#3D1D08` + `#FFB380` / `#F4F4F5` |
| Clair fond / carte / texte | `#F4F4F5` / `#FFFFFF` / `#09090B` |
| Clair action / sélection | `#C2410C` / `#FFEDD5` + `#7C2D12` |
| États | Sombre succès `#22C55E`, avertissement `#EAB308`, erreur `#F87171` ; conserver leurs tokens clairs existants |
| Typographie | Geist Variable et Geist Mono Variable locales ; corps 14/20, petit 12/16, titre 18/24, mono 13/18 |
| Espacements / rayons | 4/8/12/16/24 px ; rayons 4/6/8/10/12 px |
| Icônes / composants | Lucide local, cartes, tableaux de données denses, badges, filtres, panneaux d'inspection latéraux |

Conserver les composants existants, réutiliser leurs noms de tokens et
leurs comportements accessibles. Ne pas importer le HTML/CDN du mockup,
ne pas ajouter de télémétrie fictive au mode natif. Couleur seule insuffisante :
libellé + icône/état, focus visible, contrastes et clavier ; grands tableaux
paginés/virtualisés, pas de débordement cachant une confirmation. Comparer
les vues dans les deux thèmes à la capture de référence fournie, à 1440×900
et au minimum de fenêtre supporté (à mesurer), sans prétendre une parité
pixel à pixel non mesurée.

## 4. Navigation : deux variantes proposées, une préférence

Les routes historiques `#/dashboard`, `#/disques`, `#/treemap`,
`#/explorateur`, `#/fichiers-volumineux`, `#/doublons`, `#/transfert`,
`#/historique`, `#/jeux` restent valables ; `#/rapports` est préparée par
P07-037 et devra être conservée une fois intégrée et testée. Les routes
existantes ne changent pas d'identifiant ni de signification. En V1.1,
`#/explorateur` continue de rendre la vue actuelle tant que le module
intégré n'est pas validé ; pas de deuxième Explorateur concurrent.

### Variante A — Recommandée : sidebar groupée, même coque

Conserver largeur, icônes, orange actif et thèmes. Ajouter des intitulés
visuels discrets (non interactifs, masqués si sidebar repliée) pour limiter
l'allongement de la liste à V3 sans réinventer l'application.

| Groupe | Entrées et routes proposées | Première livraison |
|---|---|---|
| Analyse | Tableau de bord, Disques, Cartographie Treemap, Fichiers volumineux, Doublons (routes historiques) | V1.0 |
| Fichiers | Explorateur (route historique enrichie), Recherche (`#/recherche`) | Explorateur historique V1.0, enrichi V2.0 |
| Opérations | Assistant de transfert, Historique, Rapports/restauration (routes historiques ou #37) | V1.0 |
| Synchronisation | Synchronisation (`#/synchronisation`), Sauvegardes (`#/sauvegardes`) | V3.0, visibles seulement quand disponibles |
| Intégrations | Bibliothèques de jeux (route historique) ; extensions futures cachées par défaut | V1.0 pour jeux ; V4+ options |
| Préférences | Paramètres (`#/parametres`) si validés : thème, exclusions, permissions et logs | Coque V1.1 proposée, capacités au fil des versions |

Dans l'Explorateur, onglets et double panneau sont des états internes :
chaque panneau a son fil d'Ariane, sa racine explicitement autorisée et sa
liste. Le clic d'un résultat Treemap/Doublons/Recherche transmet un
identifiant natif contextualisé, pas un chemin arbitraire au moteur.
Navigation depuis un cache ancien signale l'âge et revalide l'entrée.
Les transferts lancés depuis ce module apparaissent dans la file et le
journal communs. Les sous-vues Sync (appareils, dossiers, conflits,
planning) restent des onglets internes du module au début ; les URL
profondes ne seront introduites qu'avec un routeur typé et tests de
compatibilité (le routeur actuel traite des hash exacts).

### Variante B — Garde strictement la liste actuelle

Append uniquement des entrées quand prêtes, sans titres de groupes ;
Explorateur et Synchronisation utilisent leurs sous-onglets. Moins de
changement visuel immédiat, mais la sidebar devient longue et le
repérage clavier est moins clair au fur et à mesure des modules.
Le code actuel resterait quasiment identique ; à reconsidérer avant V3.

**Préférence proposée : A.** Elle conserve l'apparence Stitch, clarifie le
périmètre sans nouvelle identité et rend les capacités future/offline
lisibles. Le développeur choisit ; aucune variante n'est acceptée à ce stade.

## 5. Contrat de disponibilité et feature flags (à implémenter par DFU-010)

Les noms ci-dessous sont une proposition de contrat, pas des variables ou
commandes existantes. Les flags gouvernent la présentation et la disponibilité
de version, jamais les droits réels du moteur Rust. Le backend continue de
valider les capacités, racines, autorisations, identité, espace, collision,
statut et confirmations à chaque opération. Une route cachée ne suffit pas
pour sécuriser une commande IPC ; une invocation directe doit aussi être
refusée si non supportée.

| Flag/capacité proposé | Défaut V1.0/V1.1 | Activation |
|---|---|---|
| `storage` | Actif, capacités natives déjà prouvées seulement | Repli explicite indisponible si service absent |
| `fileforge` | Off (vue Explorateur historique reste) | V2, après DFU-016 et décision |
| `file_index` | Off, option locale par racine | V2, consentement distinct, quotas/exclusions/suppression index |
| `native_trash` | Off tant que support non établi | V2, confirmation adaptée, sinon indisponible |
| `syncforge` | Off, aucun réseau initié | V3, approbation module + capacité native + partage autorisé |
| `sync_pairing` | Off | V3, appairage explicite TLS/empreinte, refus par défaut |
| `sync_remote_delete` | Off même en V3 | Opt-in spécifique et documenté, sans supprimer silencieusement |
| `backup_versions` | Off tant que non supporté | V3, cible/versions/rétention approuvées |
| `optional_integrations` | Off, par adaptateur | V4+ après décision et preuves |

Séparer identifiant de module, état de disponibilité déclaré par le
backend et préférences locales. Flags inconnus/invalides = off ; aucune
migration de préférence ne les active par accident. Dans la démo, les
fixtures peuvent illustrer un futur écran uniquement avec une mention
explicite « Maquette / données fictives » et aucune commande réelle.
En natif, un écran non disponible retourne « Indisponible », avec motif
et retour sûr aux pages existantes : ne pas injecter de fausses mesures
ou d'anciens mocks. Un deep-link vers un module désactivé doit échouer
proprement, sans scan, appairage ni opération automatique.

Ne pas cacher les jobs existants en désactivant une vue : Historique et
Transferts restent consultables ; aucune annulation/suppression implicite
d'un travail. La pause/annulation est une action explicite selon capacité.
Les changements SQLite passent par DFU-009 (sauvegarde, migration sur
copie, test rollback, utilisateur autorise). Les associations d'applications
Windows et la clé de thème doivent rester intactes.

```mermaid
flowchart TD
  Shell[Coque DiskForge existante] --> A[Analyse et inventaire]
  Shell --> E[Explorateur historique / FileForge validé]
  Shell --> O[Jobs, historique, rapports]
  Shell --> S[SyncForge / sauvegardes si disponibles]
  A --> R[IPC typé et capacités natives]
  E --> R
  O --> R
  S --> R
  R --> P[Politique racines et accès]
  R --> J[Scanner / index / jobs communs]
  J --> DB[(SQLite versionnée)]
  S --> T[Transport TLS seulement après appairage et droits]
  T --> J
```

Le shell et les flags sont des travaux de DFU-010 après validation de cette
note, et non une implémentation anticipée de ce ticket.

## 6. Maquettes nouvelles indispensables

La vue Explorateur historique aide à fixer la grille, mais elle ne couvre pas
l'ensemble de FileForge (navigation persistante, double panneau, commandes).
Les deux maquettes Jeux et Rapports/restauration de S5/S6 ne couvrent pas
FileForge et SyncForge. Il faut demander les nouveaux écrans suivants et
leurs variantes d'état. Aucune maquette n'est réputée acceptée.

| Module / écran | Maquette à fournir | Composants/états exigés |
|---|---|---|
| FileForge — Explorateur | Navigation simple puis double panneau | Onglets/précédent/suivant, fil d'Ariane, racines/favoris, métadonnées/tri, liste/grille, pagination/virtualisation visuelle, sélection clavier. Disque absent, chemin Unicode/long, refus d'accès. |
| FileForge — Recherche | Interface résultats + contrôle d'index optionnel | Race recherche annulée, filtres texte/extension/date/taille, origine/âge, exclusions, zéro résultat et erreur. Aucun index global par défaut. |
| FileForge — Opérations et aperçu | Panneau de détail et confirmation de copie/renommage/déplacement | Source/cible explicites, espace connu/inconnu, collisions, aperçu sûr sans exécuter, confirmation, progression, refus d'écrasement/suppression. Corbeille seulement si supportée, jamais alternative destructive. |
| SyncForge — Appareils et partages | Liste de pairs, assistant d'appairage et droits | Code/empreinte fictifs, validation des deux appareils, partage/racine/direction explicites, appareil inconnu/hors ligne, refus/révocation. Pas de serveur public. |
| SyncForge — Synchronisation | Aperçu diff en lecture seule et suivi | Changements/versions, file de tâches commune, quota/débit/horaires, pause/reprise, interruption, contrôles d'intégrité et statut inconnu. |
| SyncForge — Conflits | Comparaison des deux versions | Conserver les deux, choix manuel, résolution avant action, suppression distante désactivée. Aucun bouton « résoudre automatiquement » détruisant un contenu. |
| SyncForge — Sauvegardes | Versions distinctes du sync, restauration | Cible distincte, aperçu, intégrité, rétention, confirmation ; erreurs/absence de sauvegarde et refus de collision. Ne jamais présenter le journal seul comme sauvegarde. |

Les opérations partagent des composants communs avec la DA existante :
barres de progression, cartes de synthèse, badges de disponibilité, panneaux
de détail et historique. Les états vides, chargement, erreur IPC/permission,
annulation, données périmées, support absent sont nécessaires pour chaque vue.
Maquettes en deux thèmes, écran large + panneau replié/étroit, focus clavier
visible, informations textuelles non déduites uniquement de la couleur.

### Prompt Stitch proposé — FileForge

> À partir des captures et du design system DiskForge existants, sans
> remplacer la barre latérale, le thème ni l'accent orange, créer des ajouts
> pour le **module FileForge intégré à DiskForge** : (1) Explorateur avec
> onglets, fil d'Ariane, favoris, liste/grille et double panneau ; (2) Recherche
> locale avec filtres, résultats et exclusions d'index ; (3) panneau de
> détail, aperçu sûr et confirmation d'opération avec espace, collision,
> progression et refus. Garder Geist/Geist Mono, Lucide, cartes et tableaux
> denses, tokens #F97316, fond sombre #0B0C0E / carte #16191E, thème clair
> correspondant. Prévoir états vide/chargement/permission refusée/disque
> absent, clavier, focus et panneau replié. Maquettes uniquement ; données
> fictives clairement marquées, aucune suppression/prise de contrôle,
> pas de nouvel installateur.

### Prompt Stitch proposé — SyncForge

> Sur la **même coque DiskForge** et les mêmes composants FileForge,
> ajouter les maquettes SyncForge intégrées : (1) appareils approuvés,
> partage des dossiers et appairage avec vérification d'empreinte fictive,
> refus et révocation ; (2) aperçu de synchronisation en lecture seule,
> progression/planification/quota/pause et état hors ligne ; (3) conflits avec
> deux versions, résolution explicite et conservation des deux contenus ;
> (4) sauvegardes versionnées distinctes et restauration vers une cible
> explicitement choisie. Pas de cloud, de port public, de suppression
> distante par défaut ou de promesse de reprise non implémentée.
> Préserver orange, noir/gris, thèmes clair et sombre, Geist et Lucide,
> tableaux et panneau latéral. Toutes données/identités/empreintes fictives
> annotées. États chargement, vide, erreur, permissions, annulation et refus.

Les prompts sont des spécifications à donner à l'utilisateur ; ils ne
constituent pas eux-mêmes des maquettes Stitch, et ne sont pas une
approbation d'implémentation.

## 7. Critère de réception #78 — à signer par le développeur

- [ ] Confirmer que le nom et P07 (V1.0) restent la base, V1.1 n'ajoute pas
      prématurément de fonctionnalités, V2=FileForge et V3=SyncForge,
      options V4–V8 hors périmètre.
- [ ] Choisir A (sidebar groupée) ou B (liste inchangée) et confirmer noms
      des entrées/routes nouvelles. Anciens liens/thème inchangés.
- [ ] Fournir les maquettes FileForge et SyncForge (ZIP ou captures Stitch),
      références/version exactes à noter, valider chaque écran et ses états
      de refus. Toute page nouvelle sans maquette acceptée reste à concevoir.
- [ ] Valider le principe des flags off par défaut/capacités backend,
      consentements racine/dossier/appairage et compatibilité ancienne.
- [ ] Lier la décision DFU-002, le rapport de stabilisation DFU-004 et le
      futur contrat DFU-010 ; tenir les limites et critères de chaque version.
- [ ] Relire sur fenêtre/OS et thème réels avant approbation de design ;
      relever captures ou résultats sans information personnelle.

**Décision DEV : en attente.** Ne pas fermer #78, considérer le nouveau design
accepté, changer la version technique ou démarrer une release Ultimate sur
la seule base de ce document. Cette préparation est distincte du futur
travail d'intégration et de validation du candidat cloud.
