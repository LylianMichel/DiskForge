# P11-017 / #104 — Persistance de session, prototype isolé

La façade Rust `fileforge_session_fixture::FixtureSessionStore` réemploie le rusqlite et le modèle d'onglets #102. Son seul constructeur public ouvre une base **en mémoire**. Les tests de redémarrage utilisent un fichier SQLite exclusivement créé pour la fixture temporaire, hors des données utilisateur. Pas de modification ou migration de la base réelle (#84/DFU-009), ni stockage local navigateur, nouvelle IPC, ou permissions.

Version 1 : table dédiée `fileforge_fixture_session` (une ligne atomiquement remplacée, JSON strict et borné à 256 Kio). Stocke le mode liste/grille, identifiants d'onglets, historique et curseur, onglet actif, favoris/labellés, et **uniquement** des jalons fictifs prédéfinis `root` / `folder`. Ne stocke ni chemins, token/droits, root_id ou capacités, ni chemins autorisants d'un volume réel. Un état étranger à la fixture est refusé avant écriture. Une version ou un champ inconnu, historique/cursor invalide ou payload excessif est rejeté.

Lors de la reprise, reconstruction complète dans un nouveau navigateur métier, via un catalogue fourni (test fixture) qui doit revalider chaque jalon. Un volume indisponible renvoie une erreur explicite et ne déclenche aucun scan ni repli automatique. La base conserve la précédente session, pas de réauthentification implicite. Aucune conversion automatique vers références natives. Les tests démontrent relecture après fermeture/réouverture SQLite, exactitude du mode/favoris Unicode/curseur et navigation avant/après, refus des entrées invalides et volume absent.

**Intégration future obligatoire** : valider une représentation de reprise native privée et non autorisante avec #80/#81 et le développeur. La migration réelle et le chemin app-owned doivent passer par le mécanisme de sauvegarde DFU-009 ; à la réouverture native l'utilisateur redonne accès et le moteur revalide les objets. Ce prototype ne signe pas une session réelle, ne démontre pas la récupération de disques physiques et ne permet pas de clôturer #106. Tests : cargo test --locked --offline --manifest-path crates/diskforge-native/Cargo.toml, environnement cloud Linux, tests Windows et validation DEV restant à faire.

## Disposition native locale (P11-017, extension au prototype)

Le nouveau stockage `fileforge_session::LayoutStore` est indépendant de la base fictive :
le chemin est imposé côté Rust par `app_local_data_dir()/fileforge-layout.sqlite3`, jamais transmis
par le renderer. Nouvelle base SQLite version 1 (une seule table stricte, une ligne, JSON ≤ 256 octets,
base ≤ 256 Kio), pas de migration/mutation de `scan-cache.sqlite3`, du journal de transfert ou de
l'ancien prototype. Les appels explicitement déclenchés `fileforge_layout_save/load/clear` sont
sérialisés et n'ont accès à aucun état catalogue, scan, sélection ou transfert.

Le document est limité à 1–8 préférences liste/grille, index actif, mode du panneau droit (ou null),
et version. **Aucun nom, chemin, historique, favori, filtre, ID de racine/entrée, token, permission,
intention de copie ou autre donnée utilisateur** n'est enregistré. Charger/effacer une disposition
absente ne crée aucun fichier. Les schémas/versions inconnus, corruption, entrée invalide, liens,
jonctions, liens physiques et sidecars préexistants provoquent le refus ; aucun remplacement silencieux,
aucune récupération ni remise à zéro automatique. La transaction SQLite remplace une ligne seulement
après validation ; les refus validés avant publication préservent l'état précédent. En cas d'erreur d'E/S ou de confirmation SQLite ambiguë, l'interface demande de recharger pour vérifier l'état effectif. Les répertoires app-owned et le fichier sont
contrôlés, ouverture SQLite NOFOLLOW, handle Windows sans partage de suppression. Comme pour les autres
bases locales, aucun modèle de sécurité ne prétend isoler une attaque locale concurrente du même SID.

Cette extension ne conserve **que la disposition**, pas la navigation/favoris réels : la reprise
des emplacements privés nécessiterait un modèle distinct et une validation avant intégration.
Le jalon complet #106, le redémarrage natif Windows physique et les tests disque absent restent à
valider ; une métadonnée chargée ne donne jamais droit à une lecture ou une écriture du disque.

Dans l'explorateur natif à racine explicitement choisie, « Enregistrer la disposition » écrit
seulement les indices/modes visibles à la demande. Fermer la racine rend « Charger la disposition »
disponible ; son clic lit uniquement la métadonnée, sans lancer de catalogue. Un deuxième clic
« Choisir une racine et appliquer la disposition » déclenche le sélecteur natif **sans indication
de chemin**. Si annulé/refusé, aucun onglet n'est restauré et le disque reste inaccessible.
Une sélection réussie instancie des onglets à la racine fraîche, sans ancien historique/favoris,
sans sélection de fichier ni intention d'action ancienne. Les panneaux et modes sont indépendants.
Le consentement à cette nouvelle racine précède toutes les lectures : les onglets restaurés (y compris
masqués, au plus huit) et l'éventuel panneau droit peuvent demander en parallèle une page de métadonnées
de cette seule racine. Aucune analyse récursive ou extension du périmètre n'est déclenchée et chaque
demande reste soumise au catalogue natif de cette sélection.
Une réponse asynchrone d'une disposition chargée ne s'applique pas à une nouvelle sélection ordinaire.
« Effacer la disposition enregistrée » supprime la seule ligne de préférences valide, sans toucher
les dossiers ou bases de scan/transfert. Aucun chargement/enregistrement silencieux au démarrage ou
lors d'un changement d'onglet. La première intégration UI concerne le catalogue à racine choisie ;
l'explorateur de volume direct ne réutilise pas cette préférence automatiquement.

Recette locale synthétique : `cargo test --locked --offline --manifest-path crates/diskforge-native/Cargo.toml`
(8 tests spécifiques de reprise, bornes, refus et intégrité ; suite native complète Linux),
`node --test --test-concurrency=1 tests/frontend/fileforge-session-layout.test.mjs`,
`npm run build`, garde statique P07-041. Les tests UI simulent la réouverture et le sélecteur;
ils ne prétendent pas démontrer un redémarrage réel de l'exécutable Windows. Le stockage de chemins
ou références de reprise natifs reste exclu et le ticket #104 ne doit pas être présenté comme la
persistance intégrale de la session.

## Ancien candidat natif dormant — emplacements courants uniquement (25/12/2026)

Ce paragraphe décrit le train précédent ; il est conservé comme historique. Le contrat natif complet v2 ci-dessous le remplace, sans activation runtime.

Le dépôt contient maintenant une seconde persistance réelle, testable sur un
système de fichiers synthétique, sans modifier la disposition déjà intégrée.
`ResumeStore` utilise uniquement `fileforge-session.sqlite3`, dans le dossier
app-owned fourni par son futur appelant natif. Il réutilise le même contrôle de
chemin et l'ouverture SQLite `NOFOLLOW` que `LayoutStore`, avec schéma fixe,
transaction atomique, une seule ligne strictement validée, JSON ≤ 32 Kio et DB
≤ 256 Kio. Aucune migration automatique, aucune écriture à la lecture. Charger
la prévisualisation renvoie exclusivement les modes/onglets/panneau et index
actif ; effacer la session ne touche pas la base de disposition existante.

La sauvegarde est limitée à 1–8 onglets et éventuellement un panneau droit,
avec **emplacement courant uniquement**, max huit descendants par emplacement.
Le propriétaire `NativeFileForgeState` ne capture que des références observées
pour la sélection native courante, revalidées à chaque niveau via catalogue
no-follow. Une entrée de fichier, inconnue, d'un autre root, volume direct
ou chaîne excessive est refusée avant écriture. Les emplacements identiques
sont dédupliqués lors de la capture et de la reprise.

Le JSON ne stocke ni nom/chemin en clair, ID volatile, identifiant brut de
volume/fichier, jeton, autorisation, contenu, filtre, intention d'opération ni
secret. Il contient un sel local par sauvegarde et des empreintes SHA-256
pseudonymisées : racine + identité volume/répertoire + nom de sélection, puis
parent + identité volume/répertoire + nom de chaque descendant. Le sel n'est
pas une clé ; la pseudonymisation n'est **pas du chiffrement** et ne promet
pas d'empêcher toute inférence locale. Une empreinte n'est jamais un droit,
une preuve d'identité permanente ni une attestation du disque physique.

La reprise exige une nouvelle racine choisie indépendamment par le sélecteur
natif futur, avec racine précédente fermée. Le moteur crée un nouveau catalogue
NTFS sur Windows (synthetic Linux dans les tests), vérifie l'empreinte de
racine avant toute liste, puis ne parcourt que les enfants immédiats des
chaînes enregistrées avec le plafond global existant de 4096 observations.
Chaque niveau est rouvert no-follow et revalidé (même volume et identité,
aucun lien, aucun ancêtre déplacé ou substitué). Ni scan récursif ni lecture de
contenu. Une racine différente, déplacée, absente, un descendant renommé,
substitué, un lien, une chaîne incohérente ou un catalogue trop grand provoquent
le refus entier, sans changement de la session persistée. Aucun repli sur la
racine ou reprise partielle. Le catalogue neuf est consommé et abandonné en
cas d'échec ; seul le succès complet remet de nouvelles références au
propriétaire, toujours soumises aux validations de chaque lecture suivante.

**Pas d'activation** : aucune nouvelle commande Tauri, route, appel renderer,
interface fictive ou lecture/écriture au démarrage. P07-041 vérifie cette
absence en conservant exactement les trois IPC de disposition existants.
L'interface actuelle reste limitée à la disposition. L'historique complet et
les favoris ne sont toujours pas persistés ; ils demandent un modèle de
consentement, limites et revalidation distinct. Avant activation, revoir la
présentation explicite de la persistance pseudonymisée, raccorder les seules
références d'onglets observées, valider le cycle de vie du document, les vrais
sélecteurs et refus Windows, le redémarrage physique et le disque absent/USB.
Ne pas clôturer #104/#106 sur la seule preuve locale candidate.


## Contrat natif v2 — historique, favoris et session complète (#104, candidat dormant)

Le service natif `ResumeStore::save_workspace` remplace la capture incomplète. Les anciens helpers de capture de l'emplacement courant sont réservés aux tests ; aucun appel de production ne peut écraser accidentellement une vraie session avec une simple disposition. Une session complète contient les modes liste/grille par onglet, l'onglet actif, l'éventuel panneau droit indépendant, son historique de navigation et son curseur, ainsi que l'historique et les favoris ordonnés de chacun des onglets. Les favoris sont des répertoires observés, pas des fichiers ni des capacités. La racine seule est représentée explicitement par un emplacement vide d'historique ; elle n'est pas un favori. Aucun filtre de recherche, fichier sélectionné, opération, intention de copie ou pointage de contenu n'est sauvegardé.

### Stockage et limites

- La base `fileforge-session.sqlite3`, son schéma SQLite strict version 1 (une seule ligne) et les limites 32 Kio de JSON / 256 Kio de DB sont inchangés. Le document JSON est version **2**, distinct de la disposition v1. Un ancien document de reprise v1, qui n'a jamais été activé en production, est explicitement refusé ; pas de migration, réinitialisation ni écrasement silencieux. La base de disposition existante `fileforge-layout.sqlite3` n'est jamais touchée.
- 1–8 onglets et, si demandé, un panneau droit ; 1–64 visites par panneau, curseur valide, 0–64 favoris distincts par panneau. Chaque endroit référencé pointe vers un dictionnaire dédupliqué de 128 emplacements au plus (192 empreintes cumulées, profondeur maximale 8). Les plafonds du catalogue natif de 4096 observations et de volume local NTFS restent inchangés. Les cas qui excèdent les limites sont explicitement refusés, pas tronqués. Un document non canonique contenant un index invalide, une chaîne dupliquée ou non référencée, un favori racine, un curseur invalide, une version/champ inconnu ou un lien/sidecar est refusé avant mutation.
- Une chaîne ne contient que les empreintes SHA-256 salées de la racine, du parent, du volume/répertoire et du nom observé ; le sel change par sauvegarde. Ces empreintes ne sont **pas du chiffrement** : la base locale révèle le nombre de visites/favoris et peut permettre certaines inférences à un acteur local disposant des métadonnées. Aucun nom, chemin en clair, identifiant brut, token, ancien droit ni contenu ne persiste. SQLite conservera la session précédente en cas de refus validé avant publication ; le même modèle de concurrence locale et de confirmation ambiguë que la disposition s'applique.

### Cycle de vie natif

1. La sauvegarde est un appel explicite du propriétaire `NativeFileForgeState::save_workspace_session` sur le **catalogue effectivement sélectionné**. Les références d'historique et de favoris sont bornées et validées comme des références observées de cette racine, puis rouvertes par chaînes de répertoires no-follow avec identité/volume exacts avant écriture. Une poignée de métadonnées ne prouve pas le droit de lister : un sondage d'itérateur par racine, ancêtre et emplacement final vérifie la permission de lecture actuelle (au plus une entrée par vérification, aucun nom ni contenu retenu). Une feuille lisible derrière un ancêtre traversable mais non listable ne doit pas être enregistrée, car sa chaîne ne serait pas reconstituable. Les droits révoqués, références de fichier, anciennes références, substitutions et liens provoquent un refus entier.
2. Après fermeture explicite de la racine, `preview_workspace_session` retourne seulement modes, indice actif, comptes d'historique/favoris et un témoin natif opaque de révision qui compare le document exact. Ni chemins ni empreintes d'emplacement ne sortent du service natif. `clear_workspace_session` efface uniquement une session valide sur demande, racine fermée et sélecteur au repos. Annuler le sélecteur ne modifie ni la base ni les droits ; le témoin d’aperçu consommé n’est pas réarmé.
3. Le propriétaire exige un **nouveau dossier choisi indépendamment par un sélecteur natif de confiance**, jamais un ancien chemin, une suggestion de la base ou une valeur du renderer. `finish_resume` vérifie la révision exacte et la racine du catalogue neuf, résout chaque emplacement unique par enfants immédiats bornés, rouvrant/revalidant toutes les chaînes et permissions. Avant remise des nouveaux identifiants, il reconfirme tous les emplacements et compare à nouveau le document persisté. Une session changée/effacée depuis son aperçu, même si sa disposition visible n'a pas changé, ou un seul endroit indisponible (y compris un favori ou une visite non courante) refuse **tout**. Aucun repli, aucune autorisation/relecture d'ancien identifiant ou ouverture d'un ancien fichier. La sélection nouvelle est abandonnée sur échec ; aucun catalogue partiel n'est remis. La navigation ultérieure reste soumise à tous les contrôles du catalogue natif.

### Liaison de génération de l'aperçu natif (candidate dormante)

Le propriétaire retient en mémoire un seul aperçu natif explicite, associé à
son état, à la révision exacte, à une copie du service et à son dossier
app-owned. Deux aperçus du même document ont des témoins distincts. Un
aperçu étranger, obsolète ou déjà consommé ne peut pas ouvrir le sélecteur
de reprise ; un nouvel aperçu est nécessaire après refus. Une sélection
ordinaire (même annulée), l'effacement ou le remplacement de l'aperçu
invalide le précédent. Le permis de reprise dédié consomme le témoin dès
son émission ; le résultat de sélection native ne fournit que la racine
fraîche, jamais une révision, un service ou un dossier de base alternatif.
Annulation ou refus libère la sélection, mais n'arment pas de nouveau le
témoin ni ne changent la base. La vérification de révision avant/après
réconciliation reste obligatoire ; un changement externe pendant le
sélecteur refuse la reprise entière et ne modifie pas la base.

Les tests du propriétaire couvrent deux générations de contenu identique,
deux propriétaires indépendants, une sélection suivie de fermeture,
l'annulation, l'usage concurrent du sélecteur et une écriture extérieure
pendant le sélecteur. Les favoris et positions restaurés ne contiennent
que les nouvelles références, l'ancienne génération reste refusée.
Les nouvelles méthodes figurent également dans la garde statique des
symboles natifs interdits côté Tauri/renderer. Aucun raccordement IPC ni
recette physique : #104/#106 restent ouverts.

### Tests et intégration encore requise

Les fixtures réelles de service testent les deux côtés du curseur, favoris ordonnés par panneau, déduplication, limites 64/128/192, fichier et référence étrangère, corruption, indices invalides, révision obsolète, absence/remplacement/renommage, liens, droits de lecture réellement révoqués (Unix, marqueur explicite si le runner est privilégié et ne reproduit pas le refus), et redémarrage dans un processus enfant indépendant avec une base sur disque. Un propriétaire natif testé sur des répertoires réels abandonne une reprise refusée, applique seulement des références nouvelles, bloque aperçu/effacement pendant une sélection, conserve la base après annulation et refuse l'ancien témoin après effacement. Recette : `cargo test --locked --offline --manifest-path crates/diskforge-native/Cargo.toml` et `python tests/e2e/p07_041_static_checks.py`.

**Aucune activation runtime.** P07-041 reste inchangée : seuls les trois IPC de disposition existants sont autorisés et aucun accès Tauri/renderer à la reprise complète n'a été ajouté. #104 et #106 restent ouverts tant que l'intégration et la recette physique sont manquantes.

Proposition d'intégration **distincte**, à revoir avant d'ajouter la moindre commande : le renderer ne devra transmettre que l'état explicitement sauvegardé de l'historique/favoris depuis les pages validées de la sélection courante, en DTO strict et borné. Le raccordement devra utiliser le témoin natif d'une seule prévisualisation récente désormais retenu par le propriétaire, l'invalider aussi au changement d'adapter, ne jamais transmettre les empreintes ou suggérer un chemin, et déclencher le sélecteur de dossier natif via le permis dédié (annulation possible, pas de répertoire imposé). Les onglets et le panneau droit ne devront appliquer que les nouvelles références du résultat complet ; les noms de favoris devront être relus dans ce catalogue, jamais issus de SQLite. Un refus révoque tout état de reprise. L'intégration devra maintenir l'absence de chargement/sauvegarde au démarrage ou en arrière-plan, les bornes, contrôles et les permissions actuelles, conserver le bouton de disposition autonome, et obtenir revue explicite de confidentialité/interaction avant toute évolution de la garde. Recette réelle Windows NTFS : redémarrage de l'exécutable, consentement/annulation, dossier/volume différent, ACL révoquée, disque absent et USB débranché/rebranché, remplacement/jonction, base altérée, même SID concurrent et navigation clavier des onglets restaurés. Les preuves Linux ne prétendent pas démontrer ces scénarios Windows physiques.
