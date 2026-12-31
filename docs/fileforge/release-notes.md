# FileForge — préparation documentaire de release (P11-043 / #133)

**NON PUBLIABLE — état au 27/12/2026.** Relevé du commit exact de `dev`
`5319f834e84bf55f1e1484209cdf8223e7daaa87`. Version technique 0.1.0,
jalon cible FileForge V1.0 / DiskForge Ultimate V2.0 : non atteint.
#133 dépend de #132 (installation propre) et de #119 (index/recherche),
tous deux ouverts. Ce brouillon ne ferme aucun ticket, ne change pas les
flags de release, les versions, les droits ou les associations Windows.
Aucun tag, installateur final attesté ou publication n'est autorisé.

## Mise à jour du 31/12/2026 — V1 locale minimale

Décision développeur explicite : la V1 publique visée est un seul desktop
DiskForge + FileForge local, limité à l'analyse, navigation, recherche,
copies vérifiées conservant la source sans écrasement, rapports, interface
claire/sombre et installation. Déplacement réel (#712), écrasement,
corbeille, SMB, détection automatique des jeux, SyncForge et HomeCloud
réseau sont reportés et ne doivent pas être activés ni annoncés comme
disponibles. Les critères complets des tickets d'origine demeurent ouverts.

La [PR #711](https://github.com/LylianMichel/DiskForge/pull/711) a actualisé
les README FR/EN, changelog, versionnement et descripteur commun. `dev`
`16af7c37c3d88cdf93f37dc9ec5e83c2195ced44` a passé la
[CI 52940491330](https://github.com/LylianMichel/DiskForge/actions/runs/52940491330)
Linux et Windows ARM64 2/2 (sans nouvel installateur). Les douze PR Atlas
#699–#710 sont intégrées. Les 16 pages ont été examinées en aperçu fictif
et les tests frontend combinés ont réussi 172/172 ; ces observations ne
constituent pas une recette native du candidat final.

### Matrice de recette locale ciblée

| Parcours inclus | Preuve disponible | Restant avant GO de diffusion |
| --- | --- | --- |
| Catalogue, racines autorisées, navigation | #97–99, #102–105 clos ; #106 et #107 clos sur recette précédente, dont reprise d'onglets après retrait/reconnexion et parcours depuis analyse confirmés par le développeur le 31/12. | Rejouer le parcours sur le candidat final ; dossier indisponible expliqué, pas de réutilisation d'ancienne autorité. |
| Recherche et filtres | #115–117 clos pour leurs critères propres ; correctif de focus #664. | #114/#118/#119 : recherche réellement annulable, cohérence des résultats et exclusion/suppression d'index effectives sur le périmètre activé. Pas d'accès dérivé du cache. |
| Copie vérifiée et rapports | #111 et #123 clos ; #39 clos dans périmètre copie conservatoire, transfert effectif reporté au #712. | Confirmer l'intégration réelle des copies, progression, annulation et journal commun du parcours activé (#110/#113), en préservant la source et sans écrasement. |
| Interface et accessibilité | Atlas intégré, tests automatiques et aperçus fictifs ; #126/#366 restent ouverts. | Navigation clavier, focus, contraste et recette réelle des fonctions incluses. Localisation FR/EN #673 : partielle, aucun sélecteur global complet attesté. |
| Fonctions reportées | #108/#109 (déplacement/écrasement), #122 (corbeille), #125 (SMB, périmètre reporté) et #365 (détection automatique des jeux) restent ouverts. | Ne pas activer ni présenter ces fonctions comme livrées ; contrôler que tout parcours reporté reste indisponible. |
| Installation et publication | Candidat #22, run 52797136005 : deux builds NSIS ; recette standard propre x64/ARM64 et restauration déclarées réussies par le développeur. #678 clos. | #713 : candidat final exact, droits/confidentialité, audit actuel, notices, payload, installation propre et mise à jour ; #623 : signature, confiance ; #44/#134 : décision distincte. |

La GPL-3.0-only de la source est adoptée depuis le 28/12 ; les droits et
notices tiers restent distincts. Voir [licences](../licensing.md).
L'inventaire déclaratif du 31/12 indique 469 versions de crates externes
et 174 entrées npm, sept verrous identiques au relevé du 28/12 ; il ne
prouve ni conformité du paquet redistribué ni audit d'avis actuels.

### État des tickets au 31/12 (instantané GitHub)

22/44 tickets P11 clos, 22 ouverts ; deux portes d'intégration
(#96 et #107) closes, #113/#119/#135 ouvertes pour leurs propres critères.
Les anciens relevés ci-dessous restent historiques. #100, #101 et #106
sont désormais clos en développement, #107 également ; le lecteur externe
de confiance reste conditionné à #623. #133 documente la préparation,
pas une clôture anticipée de #132/#119 ni une autorisation de publier.

## Installation et documentation communes

FileForge est intégré au dépôt DiskForge, sans application, installateur,
base ou pipeline autonome. Voir [README commun](../../README.md),
[CHANGELOG commun](../../CHANGELOG.md), [versionnement commun](../versioning-release-v1.md)
et [descripteur provisoire](../release-candidate.json) (ticket #43).
Le changelog ci-dessous est spécifique au module ; ne pas créer un numéro
de version indépendant ou recopier les manifests.

Prérequis de développement : Git, Node 22.22.2+ dans la branche 22 ou
24.15+ dans la branche 24 selon les moteurs du lock, npm, Rust stable/Cargo.
Windows 11 x64 ou ARM64 : WebView2, Visual Studio Build Tools avec MSVC
de l'architecture cible et SDK Windows. SQLite est fourni par le projet,
sans serveur SQL. Voir [setup](setup.md), [préparation FileForge](README.md)
et [prérequis Tauri 2](https://v2.tauri.app/start/prerequisites/).
Vérifier les versions réellement appelées dans le terminal, notamment Node
et Rust ; ne pas modifier le PATH ou installer d'autres outils pour masquer
un échec. Aucun accès administrateur requis pour le parcours de démonstration.

### Commandes attestées, depuis la racine du dépôt

Le [run de push exact 52179503921](https://github.com/LylianMichel/DiskForge/actions/runs/52179503921)
est terminé avec succès (2/2). Le workflow `.github/workflows/ci.yml`
et ses étapes achevées donnent les commandes ci-dessous. Les exemples
et tests utilisent des données fictives ; ce relevé ne les a pas relancés.

```sh
npm ci
npm run build
npm run test:frontend --if-present
cargo run --locked --manifest-path crates/diskforge-domain/Cargo.toml --example fileforge_fixture
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml -- --nocapture
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
cargo check --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --no-bundle
```

- Linux job 161353314433 : npm ci, build, tests frontend, formatage Rust,
  domaine et mini-exercice dont exemple FileForge (commande cargo +stable
  équivalente), fixtures, frontières IPC et confidentialité réussis.
- Windows ARM64 job 161353314107 : npm ci, domaine, exemple FileForge,
  scanner, tests natifs, frontend build, cargo check Tauri et build
  release sans bundle réussis. Vérification des lockfiles et de
  l'architecture/SHA-256 du binaire de test réussie. Aucun installateur
  produit par cette étape ; pas d'attestation Windows x64 dans ce run.
- Diagnostics opt-in NTFS DFU-037, DFU-011, #108 : non exécutés dans ce
  run ; leur état `skipped` n'est pas une réussite du scénario.

## Démonstration et démarrage

L'exemple Rust ci-dessus a historiquement démarré sous Linux et Windows
ARM64 ([#91](https://github.com/LylianMichel/DiskForge/issues/91),
[PR #230](https://github.com/LylianMichel/DiskForge/pull/230)).
Il affiche le nom FileForge, une page de catalogue fictif et ses entrées ;
il ne lit aucun argument, fichier, environnement ou réseau. Le résultat
n'est pas une observation d'un disque réel. Voir [objectif et scénario A/B](objectif.md).

Pour l'aperçu web, `npm run dev` (localhost:1420) : maquette/données
fictives, aucune opération native. Pour le lancement de développement
Windows, `npm run tauri dev` dans le terminal développeur adapté :
fenêtre native existante, pas d'installateur. Ces deux lancements sont des
instructions historiques, pas des tests graphiques exécutés sur le SHA
de ce relevé.

Pour une recette de navigation, préparer un dossier de test neuf dans
un sous-dossier NTFS local autorisé, avec un fichier texte fictif et
un sous-dossier vide. Ne sélectionner aucune donnée personnelle.
Dans l'Explorateur natif, choisir ce dossier avec le dialogue du système,
vérifier le catalogue et le fil d'Ariane ; tester l'annulation d'une nouvelle
sélection et fermer la racine. Selon le périmètre intégré, essayer les
onglets et le double panneau. Les capacités et refus attendus sont décrits
dans [DFU-013](../ultimate/DFU-013-navigation-native.md). N'utiliser aucun
chemin/ID de cache comme autorisation. Ne pas essayer d'ouverture de contenu,
déplacement, corbeille ou écrasement par cette recette ; le scénario final
scan → explorateur → copie vérifiée reste à valider (#135).

## Notes de release spécifiques — candidat NON PUBLIÉ

| Sprint / jalon | Ce qui est attesté et limite |
| --- | --- |
| S9 / préparation | Squelette, contrat, cycle Git et CI communs ; #96 clos sur son périmètre propre. Préparation et exemples ne sont pas un explorateur complet. |
| S10 / navigation | Périmètres catalogue, racines, métadonnées, onglets, liste/grille, session et double panneau clos (#97–99, #102–105). Le branchement natif partiel #107 et les jalons #101/#106 restent ouverts ; une navigation disponible ne signifie pas ouverture du contenu autorisée. |
| S11 / opérations | #111 clos pour preuves ciblées de copie inter-volume. #108–110, #112 et #113 ouverts : création/renommage/déplacement, confirmation, tâches et intégration native ne sont pas intégralement validés. |
| S12 / recherche | Index facultatif, exclusions/suppression et UI filtrée ciblés (#115–117 clos). Recherche récursive annulable #114 et jalon #118 ouverts. #119 doit prouver cohérence des résultats avec l'analyse réelle, suppression effective de l'index et intégration commune ; aucun accès dérivé de l'index. |
| S13 / menus et reprises | #123 clos pour son contrat de journal/reprise. Menus #120, aperçus #121, corbeille #122 et jalon #124 ouverts. Ne pas annoncer ces fonctions comme livrées. |
| S14 / qualité et livraison | Mesure cloud #127 close pour son périmètre synthétique uniquement : 4096 fichiers de 1 octet, pagination 200, p50 54,677 ms, p95 61,264 ms, refus à 4097, 5 répétitions. Ce n'est pas un benchmark HDD Windows/50 000 entrées. #125–126 et #128–135 ouverts. |

### Limites critiques et portes de livraison

- [#100](https://github.com/LylianMichel/DiskForge/issues/100) : lecteurs
  fiables uniquement. PR #562 politique, #592 candidat dédié inerte,
  #596 observation d'un artefact isolé et #604 contrat d'état restent
  distincts d'une identité signée. PR #605 intégrée au SHA relevé, six
  tests Windows ARM64 de structure PE fictive réussis sur
  [CI PR 52178116101](https://github.com/LylianMichel/DiskForge/actions/runs/52178116101).
  Une structure de certificat valide ne prouve ni signature Authenticode,
  ni confiance de l'éditeur, ni autorisation de lancement. Aucun lecteur
  dédié signé et approuvé n'est disponible ; aucune association OS
  arbitraire, exécution de lecteur ou modification de confiance n'est validée.
- [#106](https://github.com/LylianMichel/DiskForge/issues/106) : preuves QA
  de session/onglets distinctes de la validation de disque absent. La
  reprise après redémarrage graphique et l'indisponibilité réelle de la
  sélection doivent être vérifiées sur un hôte volontairement isolé ;
  aucun contournement du garde des points de montage/liens.
- [#39](https://github.com/LylianMichel/DiskForge/issues/39), #108 et #113 :
  copie vérifiée avec conservation de la source ne prouve pas déplacement
  (suppression contrôlée de la source), transfert d'ACL/flux NTFS ni
  libération d'espace. Aucune suppression, écrasement ou déplacement
  automatique n'est réputé validé.
- #119 : porte du moteur d'index/recherche partagé, ouverte.
  #125/#126 : supports et accessibilité sur cible restent à attester.
- #131 : droits, erreurs et confidentialité sur parcours final ;
  #128 : installateur et associations inchangées ; #132 : installation
  propre du même candidat, démarrage/arrêt, désinstallation, données
  persistantes et restauration. Compilation/artefact CI seuls insuffisants.
- #134/#135 : décision du propriétaire, validation du parcours final et de
  la release. Jamais de publication, tag ou activation complète par défaut.

## État des issues FileForge (relevé, pas nouvelle validation)

Chaque numéro est une issue du [dépôt](https://github.com/LylianMichel/DiskForge/issues).
44 tickets P11-001 à P11-044 : 19 clos / 25 ouverts (43,2 % clos).
Cinq portes d'intégration DFU séparées : une close / quatre ouvertes.
La clôture enregistrée atteste le périmètre propre de l'issue, jamais un
GO de release ou l'achèvement de toutes ses dépendances.

| Groupe | Clos | Ouverts |
| --- | --- | --- |
| S9 (P11-001–009) | #87 #89 #91 #92 #93 #95 | #88 #90 #94 |
| S10 (010–019) | #97 #98 #99 #102 #103 #104 #105 | #100 #101 #106 |
| S11 (020–024) | #111 | #108 #109 #110 #112 |
| S12 (025–029) | #115 #116 #117 | #114 #118 |
| S13 (030–034) | #123 | #120 #121 #122 #124 |
| S14 (035–044) | #127 | #125 #126 #128 #129 #130 #131 #132 #133 #134 |
| Portes DFU | #96 | #107 #113 #119 #135 |

Mise à jour de la grille obligatoire après tests/PRs/validation, sans
supprimer d'identifiants ni fermer sur la seule présence du code.

## Confidentialité, licences et décision

Les fixtures restent isolées, les chemins/empreintes et journaux réels
restent locaux. Ne pas publier des données personnelles ni des exports
non examinés ; une restriction d'accès ou une identité incertaine doit
rester un refus. Le `LICENSE` est vide au SHA relevé ; tous droits réservés
pour le moment, aucun changement de licence. La visibilité publique ne
signifie pas autorisation de redistribution. Notices et droits des
dépendances à contrôler dans le dossier commun #43 avant diffusion.

Version réellement lue dans `package.json` et
`src-tauri/tauri.conf.json` : 0.1.0 ; synchronisation des autres manifests
et locks selon le dossier commun, sans modification dans ce brouillon.
Avant de proposer une publication : identifier le SHA final, reprendre
le README/changelog et les preuves, noter chaque artefact x64/ARM64
(nom, format, SHA-256, taille, signature réelle, environnement et test
d'installation), conserver le descripteur non publiable jusqu'aux preuves.

**IA :** rédiger, contrôler les liens, mettre à jour les preuves et les
limites après chaque test réellement exécuté. **DEV :** relire, rejouer
les parcours sur Windows propre et compte standard, vérifier les
licences, approuver le périmètre et le canal, décider #134/#135.
#133 reste ouvert tant que #132 et #119 ne sont pas validés. Aucun
nouvel installateur, aucune activation et aucune release dans cette note.
