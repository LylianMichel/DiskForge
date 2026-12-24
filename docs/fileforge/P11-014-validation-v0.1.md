# P11-014 (#101) — Gate FileForge V0.1, Sprint 10

**ÉTAT : PENDING — aucune validation cible ni décision Go, aucune clôture ni tag.**

Source : [issue #101](https://github.com/LylianMichel/DiskForge/issues/101),
jalon Sprint 10 — V2.0 — FileForge : navigation ; priorité P0, responsable DEV.
Critère exact : « Parcours clavier et chemin Unicode fonctionnent. Rejouer les
tests des tickets précédents. Consigner ce qui a réellement été testé, les
limites et le tag Git si tous les critères sont satisfaits. »

Dépendance directe : P11-013/#100 et porte DFU-012/#96. Chaîne #97 → #98 →
#99 → #100. Ne pas traiter une branche de préparation comme intégrée. #102
dépend de cette porte : les travaux ultérieurs préparatoires ne la ferment pas.
Réutilisation des références #11 et #12 (P07-011/012) : conserver tous les
identifiants, démontrer adaptation à FileForge, pas de duplication des fonctionnalités.

## Entrée de recette

- [ ] SHA candidat après intégration de #96 et #97–100 sur la base de revue.
- [ ] Conditions d'acceptation de chaque ticket vérifiées sur ce SHA.
- [ ] Build Windows ARM64 et tests de non-régression S5–S7 documentés sur ce SHA.
- [ ] Fixture privée artificielle, aucune donnée personnelle : racine
  choisie explicitement, sous-dossier `Été_日本_😀`, un texte `note-é.txt`, un
  sous-dossier vide, 30+ fichiers fictifs pour dépasser une page si sa taille
  l'impose (ajuster au seuil réel). Utiliser un dossier test distinct des
  fichiers de l'utilisateur et des racines système.
- [ ] Préparer aussi une fixture refusée (lien/sous-dossier inaccessible) si
  possible avec les autorisations du développeur ; ne pas créer de lien ni
  modifier les permissions d'un dossier réel. Ne pas ouvrir de fichier
  exécutable, script, raccourci, document sensible ; utiliser uniquement le TXT
  fictif. Tester le refus et non l'exécution d'une extension non autorisée.

## Matrice de recette (à faire sur la cible Windows)

| ID | Ticket | Manipulation | Résultat requis | État / preuve |
|---|---|---|---|---|
| V01-1 | #97 | Sélectionner la fixture, parcourir jusqu'à page suivante puis revenir, observer état vide/chargement/erreur | Pas de doublon/omission à la pagination, erreur/indisponibilité explicite, navigation possible sans souris | PENDING |
| V01-2 | #97/#99 | Tab / Maj+Tab, Enter/Espace uniquement sur les contrôles réellement présents ; vérifier focus visible, ordre logique et absence de piège clavier | Liste, commandes de navigation, fil d'Ariane et action disponible utilisables au clavier ; focus conservé ou replacé logiquement après navigation | PENDING |
| V01-3 | #98 | Essayer hors sélection, ID d'une racine précédente ou chemin non autorisé dans les tests automatisés ; annuler le picker natif | Aucun chemin arbitraire IPC accepté, sélection annulée sans effet, ancien ID/refus explicite. Ne pas injecter de chemins sur des fichiers réels | PENDING |
| V01-4 | #98/#99 | Naviguer au dossier ÉTÉ/Unicode exact de fixture, sélectionner le TXT et remonter par le fil d'Ariane | Nom exact (accents, CJK, emoji selon support réel), nombre et métadonnées cohérents, fil d'Ariane correct ; pas de réinterprétation/normalisation d'identité ni fallback trompeur | PENDING |
| V01-5 | #98/#100 | Cas chemin ambigu/bidi, lien, objet disparu, accès refusé (fixture ou simulation) | Refus ou état explicitement indisponible ; pas de lecture au travers d'un lien, ni navigation hors racine | PENDING |
| V01-6 | #100 | Action d'ouverture explicite sur note-é.txt seulement avec association OS sûre et attendue | Ouverture du fichier fictif dans l'application associée, pas de shell générique/commande arbitraire ; annulation/refus sans effet. Si aucune association admissible, état explicite et gate non validée tant que la recette requise n'est pas reproduite | PENDING |
| V01-7 | #97/#99 | Tester clavier et lisibilité à la taille d'écran cible, vérifier texte long, erreur et état vide | Contrôles atteignables, pas de débordement masquant l'action, labels distincts, pas de faux succès | PENDING |

Ne pas confondre la politique du vérificateur de répertoire ASCII conservateur
avec les règles Unicode du navigateur FileForge. Les règles refusant bidi,
contrôles ou chemins ambigus ne justifient pas de déclarer Unicode général
supporté sans tester le parcours réel.

## État préparatoire publié (hors dev ; aucun Go)

Parent de cette recette : branche test/P11-013-ouverture-preflight,
commit 9c785cb394f8f2a2d4bf90f24457334a96a235c9, arbre
2b1dffb9bcb32b1925f8322adb6283ff74472a59. Source #99 : commit
33f3ff315a6243f7add1d20d36bc40382fd7c08a. Ces branches sont préparatoires,
pas une intégration dans dev ni une validation humaine.

- #97 : pagination/frontend fixture, tests fileforge-pagination.test.mjs.
- #98 : service de lecture seule préparé, aucun nouveau droit IPC. Les
  métadonnées sont réobservées sans suivre les liens ; pas de preuve native
  d'identité fichier stable suffisante pour ouverture OS.
- #99 : FileDetailsCatalog inspect(ref)/breadcrumb(root,parent), métadonnées et
  fil d'Ariane FileForgeMetadata.tsx avec fixture explicitement identifiée ;
  référence scoped, aucun chemin dans DTO, état indisponible sans adaptateur,
  aucun IPC. Sur le SHA #99 ci-dessus, build TS/Vite et 15/15 tests frontend
  vérifiés par l'équipe (dont fileforge-metadata.test.mjs). Ces preuves de
  fixture ne sont pas un parcours natif Unicode/clavier.
- #100 : policy pure open_policy.rs, test fileforge_open_policy.rs, refus
  extensions actives/liens/reparse/courses/identité ; même cas valide retourne
  BlockedUntilNativeAssociationProof. Sur le SHA #100 ci-dessus, 25/25 tests
  domaine vérifiés par l'équipe (dont quatre tests de cette politique). Aucune
  ouverture réelle, capacité IPC ou association OS active ajoutée.
  **L'ouverture OS effective n'est pas implémentée/validée à ce stade.**
  V01-6 reste bloqué ; ne pas déclencher une ouverture arbitraire pour faire
  passer le gate. Une preuve native d'association et de stabilité est
  nécessaire. La publication de cette recette PENDING permet seulement de
  préparer les branches dépendantes, pas de considérer #101 comme validée.

## Rejeu automatisé (IA, candidat exact)

1. Lire README/scripts et les tests ajoutés par #97–100, répertorier leurs noms
   exacts et leurs fixtures ; ne pas inventer une commande de test avant
   l'intégration. Sur l'arbre actuel, les suites génériques incluent
   `npm ci`, `npm run build`, `npm run test:frontend` et
   `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml`.
   Rejouer également scanner/domain et tests de limites de sécurité ciblés.
2. Exécuter les suites réellement existantes, noter SHA exact, OS/architecture,
   versions, commande, code retour et résumé des tests. Capturer uniquement
   les fixtures ; pas de noms ni chemins personnels dans les preuves publiques.
3. Vérifier que les tests #97 (pagination UI/états), #98 (racine/accès),
   #99 (métadonnées/breadcrumb) et #100 (association allowlist/refus) sont
   effectivement inclus. Tests avec mocks ou type-check ARM64 ne prouvent
   pas l'interaction réelle du clavier, l'association OS ou l'intégrité de la
   sélection Unicode sur Windows.
4. Si build/fixture manque, échec de test ou anomalie : consigner blocage,
   ticket de correction et rejouer sur nouveau SHA. Aucun verdict implicite.

## Rapport à renseigner (non renseigné)

| Élément | Valeur |
|---|---|
| SHA candidat exact / branche | À relever |
| Référence CI / run + état | À relever |
| Windows version + architecture, taille écran | À relever |
| UX/DA approuvée par développeur | PENDING |
| Résultats automatisés / artefacts | PENDING |
| Résultats V01-1 à V01-7 / captures fixtures | PENDING |
| Anomalies, limites, cas non couverts | À relever |
| Décision développeur explicite Go/No-go, date | PENDING |
| Tag Git (uniquement après décision et autorisation) | Aucun |

**Règle de sortie :** Go seulement si #96 + #97–100 validés, parcours clavier et
chemin Unicode réellement reproduits sur la cible, défauts P0 résolus, preuves
et limites consignées, décision DEV explicite. Sinon PENDING/No-go, ne pas
fermer #101 ni débloquer formellement #102. Le tag et les merges suivent les
instructions de Lylian (PR vers dev puis validation sprint dev vers main) :
ce document ne les autorise pas.
