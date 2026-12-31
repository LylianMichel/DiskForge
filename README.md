# DiskForge

[English version](README.en.md) · [Code source](https://github.com/LylianMichel/DiskForge) · [Licence](LICENSE)

DiskForge est une application desktop open source d'analyse du stockage et d'exploration locale des fichiers, développée avec Rust, Tauri 2, React/TypeScript et SQLite.

## V1 publique visée

**DiskForge + FileForge, en local uniquement.** Périmètre minimal retenu le 31/12, sous réserve de recette : analyse des dossiers autorisés, visualisation de l'espace, recherche et navigation, copies vérifiées conservant la source sans écrasement, rapports, interface claire/sombre et installation. Les doublons sont des résultats d'analyse, pas une autorisation de suppression. Déplacement réel, écrasement, corbeille, SMB, détection automatique des jeux, SyncForge et HomeCloud réseau sont reportés à des mises à jour ultérieures ; ils ne sont pas annoncés comme disponibles.

**Version technique actuelle : 0.1.0, candidat non validé pour diffusion.** Aucun installateur n'est recommandé pour le public à ce stade. Cible prévue : Windows 11 x64 et ARM64. Les contributions propres à DiskForge sont publiques sous GPL-3.0-only ; les composants tiers gardent leurs propres licences ([détails](docs/licensing.md)).

**Dernier relevé vérifié du 31/12/2026, 18 h CET :** #718 corrige la version retirée de `field-offset` et #719 ajoute les libellés de navigation des volumes FileForge en FR/EN. La [CI intégrée 52989260885](https://github.com/LylianMichel/DiskForge/actions/runs/52989260885) sur `57e43ae5d847756f048a3d6ddfc4e5493a45582c` a réussi. Le [build de test #24](https://github.com/LylianMichel/DiskForge/actions/runs/52981698689), antérieur à #719, contient quatre candidats x64/ARM64 non signés (988 tests réussis, 34 ignorés) ; il ne valide pas le dernier arbre ni l'installation finale. Aucun téléchargement public recommandé. Les [preuves et textes de notices collectés](docs/release-notices-checklist.md) ne constituent pas une validation des licences redistribuées. #713, #623, #44 et #134 restent ouverts ; #673 demeure partielle, sans sélecteur global activé.

**Relevé de développement du 31/12/2026, 12 h 40 CET (historique) :** #714 (documentation FileForge), #715 (libellés FR/EN supplémentaires, présentation seulement) et #716 (préparation des notices) sont fusionnées. La [CI intégrée 52954899572](https://github.com/LylianMichel/DiskForge/actions/runs/52954899572) du commit `d630de829398becb1825e12186a6d0b5aae15cc1` a réussi 2/2 (Linux et Windows ARM64), sans nouveau setup. #39, #41–43, #106 et #107 sont clos en développement, sans validation du candidat final. La [recette #713](docs/versioning-release-v1.md), les [notices](docs/release-notices-checklist.md) et la signature #623 restent obligatoires ; décision de diffusion #44/#134 distincte. La localisation #673 demeure partielle.

**Relevé Atlas du 31/12/2026 (historique) :** les 12 PR Atlas (#699–#710)
sont intégrées dans `dev` `6b6711e470d3cbfac3ea02d427ab366d4e63ff90`.
La [CI générale 52927002843](https://github.com/LylianMichel/DiskForge/actions/runs/52927002843)
a réussi ses deux jobs Linux et Windows ARM64, sans nouvel installateur.
La palette claire/sombre, la lisibilité du tableau de bord, les résultats,
FileForge, les rapports, l'inventaire de jeux et l'historique ont évolué.
Les tickets [#106](https://github.com/LylianMichel/DiskForge/issues/106)
et [#107](https://github.com/LylianMichel/DiskForge/issues/107) sont clos
pour le développement : reprise des onglets avec volume absent, retour du
volume et navigation depuis les résultats, avec confirmation du développeur
sur le candidat précédent. Voir les rapports d'issue pour les limites.
Le jalon [#39](https://github.com/LylianMichel/DiskForge/issues/39) est clos
sur le périmètre copie vérifiée conservant la source ; le déplacement natif
est reporté au [#712](https://github.com/LylianMichel/DiskForge/issues/712),
sans activation. Le candidat de diffusion final, ses licences redistribuées et la signature
[#623](https://github.com/LylianMichel/DiskForge/issues/623) restent à valider.

**Relevé de développement du 30/12/2026 :** nouvelle identité visuelle
multicolore, thème clair adouci, visuels de setup NSIS et accès clavier direct
au contenu. Des composants et parcours fictifs FR/EN sont intégrés, mais
l'application reste en français par défaut : aucun sélecteur global de
langue ni traduction complète de la fenêtre native n'est disponible.
La [CI générale 52756926930](https://github.com/LylianMichel/DiskForge/actions/runs/52756926930)
sur `dev` `a5b537de422f07267ae64c7aeb9948fdfce3258c` a réussi 2/2 (Linux et
Windows ARM64, compilation Tauri sans installateur). Ce contrôle ne valide
ni les nouveaux installateurs x64/ARM64, ni la recette graphique, ni la
signature. Voir le [changelog](CHANGELOG.md) et les
[preuves historiques d'installation](docs/versioning-release-v1.md).

## Installer et mettre à jour (après validation seulement)

Consulter les publications officielles du [dépôt GitHub](https://github.com/LylianMichel/DiskForge). Une fois un installateur approuvé publié, choisir l'architecture correspondante et vérifier son origine, son empreinte SHA-256 et la signature selon les instructions de la publication. Suivre la procédure de mise à jour manuelle de la version validée et sauvegarder les réglages/données nécessaires. Ne jamais désactiver les protections Windows. Aucun téléchargement actuel, installateur final, signature ou mécanisme de mise à jour automatique n'est attesté ici.

## État de développement et preuves historiques

> **Candidat de validation non publiable (version technique 0.1.0).**
> Les travaux S5–S7 historiques sont intégrés (PR #212 puis #214 vers main).
> Relevé du 29/12/2026 : `dev` `a84bc20136214f50030fe42303d1c44c98ff0e3b` ; la
> [CI 52500732578](https://github.com/LylianMichel/DiskForge/actions/runs/52500732578)
> est verte sur Linux et Windows ARM64 (2/2). Elle couvre les tests automatisés
> et la compilation Tauri sans installateur, pas une installation propre ni une
> validation de diffusion. Les preuves datées antérieures restent historiques.
> #39 et #41–44 restent ouverts ; #42 est un préalable de #43. Les preuves
> antérieures et les fixtures natives ne constituent pas une validation
> de release. Le choix de licence source GPL-3.0 du 28/12/2026 est distinct
> de la validation du candidat : aucun tag ni installateur final approuvé.

## Fonctionnalités et limites du socle vérifié

| Fonction | Périmètre du socle |
| --- | --- |
| Disques et scanner | Volumes locaux, choix natif d'un sous-dossier, annulation et résultats partiels signalés. Taille non mesurable affichée comme inconnue. |
| Visualisation | Treemap dossier/type, explorateur, fichiers volumineux, filtres, cache local daté et actualisation explicite. |
| Doublons | Candidats par taille, SHA-256 en streaming, pagination, choix de conservation sans suppression automatique. |
| Transfert | Copie d'un fichier ordinaire par blocs, entre sous-dossiers NTFS locaux Windows, confirmation native, vérification taille/SHA-256, publication sans remplacement et journal. Original conservé. |

### Fonctionnalités du candidat S5–S7 (validation finale en attente)

| Fonction | Périmètre du candidat intégré |
| --- | --- |
| Bibliothèques de jeux | Lecture ciblée des manifestes Steam/Epic via sélection explicite, tailles déclarées et chemins non corroborés distingués ; classification conservatrice. Aucune migration autonome ni exécution de client. |
| Comparaison de dossiers | Vérification de chemins relatifs, dossiers vides, tailles et SHA-256 en lecture seule ; refus des divergences ou entrées ambiguës. Aucune copie ni opération destructive de dossier. |
| Rapports et restauration | Rapport local des 100 dernières copies, export JSON/CSV de la ligne choisie sans chemin, nom, empreinte ou erreur brute. Restauration d'une sauvegarde correspondant au journal local, dans un dossier vide, NTFS local, jusqu'à 1 Gio. Original et sauvegarde conservés, aucun écrasement. Aucun import de rapport ni retour automatique au chemin d'origine. |
| Installation | Workflow de candidats NSIS par architecture native x64 et ARM64, non signés. Les résultats d'installation sur le candidat intégré doivent rester distincts des preuves de compilation et des anciens packages V0.4. |

Aucun déplacement forcé d'un jeu ou d'une application installée, changement de
droits, suppression système, purge automatique ou déduction d'économie réelle
à partir du seul scan. Un logiciel géré par un client ne doit jamais être
déplacé arbitrairement. Les fonctionnalités sont en validation : ne pas
assimiler une maquette, un test avec IPC simulée ou un artefact CI à une
preuve de parcours utilisateur réel.

### DiskForge Ultimate — développement et preuves partielles

FileForge, SyncForge et HomeCloud ont du code et des fixtures intégrés, mais
ne sont pas des fonctionnalités validées pour une release. Les preuves de
catalogue/navigation FileForge sont distinctes d'une recette complète de
fenêtre et de disque absent (#106). Le ticket [#100](https://github.com/LylianMichel/DiskForge/issues/100)
est clos pour son périmètre de développement après recette native isolée et
CI. Le chemin TXT reste toutefois désactivé : signature et recette positive
du lecteur réellement approuvé restent à faire dans [#623](https://github.com/LylianMichel/DiskForge/issues/623).
Le transfert reste conservatoire ; copie vérifiée n'est pas déplacement
réel (#39). Les preuves SyncForge de reprise et de publication (#162, #163)
portent sur des fixtures synthétiques locales et n'établissent ni une
autorité native en production ni un transfert entre appareils. HomeCloud
reste limité aux préparations et aux fixtures loopback ; le LAN privé et
l'accès distant ne sont pas activés (#351, #355). Aucun lecteur externe,
migration de jeu ou accès à des données personnelles ne doit être déduit
d'un résultat de CI.

Détails des portes de validation : [état, version et checklist de publication](docs/versioning-release-v1.md).

## Installation utilisateur — candidat en préparation

La cible initiale est Windows 11 ; les architectures prévues pour les packages
candidats sont **x64 et ARM64**. Linux et Windows ARM64 ont des preuves automatisées actuelles. Les packages
NSIS x64/ARM64 historiques du [run 51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895)
ont passé l'installation, démarrage/arrêt, désinstallation et réinstallation
sur runners Windows éphémères prééquipés (jeton admin). Ce n'est pas une
installation propre sur compte standard ni un test des packages du commit
actuel. #42 reste distinct ; [PR #532](https://github.com/LylianMichel/DiskForge/pull/532)
est intégrée dans dev après deux replays hébergés réussis ([51844881239](https://github.com/LylianMichel/DiskForge/actions/runs/51844881239) et [51852592651](https://github.com/LylianMichel/DiskForge/actions/runs/51852592651)) sur x64/ARM64, sans établir une installation propre ni une restauration réelle.

Au relevé du 27/12, la [PR #599](https://github.com/LylianMichel/DiskForge/pull/599)
intégrée est une preuve de packaging ARM64 hébergé uniquement : [job
161225007582](https://github.com/LylianMichel/DiskForge/actions/runs/52139544444/job/161225007582),
build NSIS réel, binaire PE et empreintes vérifiés, métadonnées seules
déposées. Le runner avait un jeton administrateur ; smoke d'installation
ignoré, aucun lancement ni désinstallation de ce candidat. L'empreinte
attendue du payload est dérivée du binaire brut, pas extraite dans cette
preuve. La [PR #603](https://github.com/LylianMichel/DiskForge/pull/603)
d'extraction statique reste ouverte (résultat non acquis au relevé). Même
un succès d'extraction ne remplacerait pas l'installation propre standard,
la persistance/restauration ou la signature.

Au contrôle suivant (27/12, 23 h 20 CET), la CI générale de la PR #603
[52178192530](https://github.com/LylianMichel/DiskForge/actions/runs/52178192530)
a réussi 2/2 ; le job de packaging [161349140833](https://github.com/LylianMichel/DiskForge/actions/runs/52178192545/job/161349140833)
a construit NSIS ARM64 mais a refusé la sortie de 7-Zip pour caractère ou fin
de ligne inattendu. Aucun payload extrait, aucun installateur lancé.

- L'exécutable ARM64 de test de la CI V0.4 n'est **pas** un installateur final.
- Les packages candidats ne sont pas attestés signés tant qu'aucune procédure
  de signature n'a été validée. Vérifier origine, architecture et SHA-256 ;
  une empreinte publiée ne remplace pas une signature ni une décision de
  confiance. Ne désactiver aucune protection Windows.
- WebView2 Runtime est nécessaire au desktop Windows ; son mode
  d'installation dépendra du packaging réellement validé. Node, npm, Rust et
  Visual Studio ne doivent pas être nécessaires pour lancer l'application
  installée : c'est un critère du test sur machine propre, à confirmer.
- Le comportement de mise à jour, désinstallation et persistance reste à
  vérifier par architecture sur le candidat final. Ne désinstaller aucune
  installation existante pour le prouver : utiliser un environnement de test.

Voir [état, version et checklist de publication](docs/versioning-release-v1.md).

## Développement

Prérequis de compilation : Git, Node.js 22.22.2+ dans la branche 22 ou 24.15+
dans la branche 24 (moteurs du verrouillage actuel, notamment jsdom), npm,
Rust stable et Cargo. Sous Windows : WebView2, Visual Studio Build Tools,
développement Desktop C++, MSVC adapté à l'architecture et SDK Windows.
Consulter les [prérequis officiels Tauri 2](https://v2.tauri.app/start/prerequisites/).
La CI du socle utilise Node 22 et Rust stable ; vérifier les versions avant
de démarrer, plutôt que conserver un Node 22 ancien non compatible.

Depuis la racine du dépôt :

```sh
git --version
node --version
npm --version
rustc -Vv
cargo --version
npm ci
npm run build
```

En développement, choisir l'une des commandes, pas les deux simultanément :

```sh
npm run dev
```

Cette commande sert l'aperçu web à `http://localhost:1420`, avec données
**fictives** ; elle ne permet aucune opération native sur vos fichiers.

```sh
npm run tauri dev
```

Sous Windows, le second lancement ouvre la fenêtre desktop native et démarre
le serveur frontend via Tauri. Si MSVC/SDK ne sont pas trouvés, ouvrir le
terminal développeur Visual Studio correspondant à la cible, puis vérifier
`rustc -Vv` et le linker avant de relancer. Ne pas installer Rust ou MSVC sur
un poste qui sert uniquement à tester l'installateur final.

Pour compiler un binaire Windows **sans package d'installation**, dans le
terminal de développement adapté :

```sh
cargo check --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --no-bundle
```

Les commandes de build et vérification automatisée figurant dans la CI ont
réussi sur Linux/Windows ARM64 au run #529. Node v22.24.0, Rust 1.101.0.
La [CI du précédent arbre du 27/12](https://github.com/LylianMichel/DiskForge/actions/runs/52169958809)
a réussi les étapes Linux frontend/domaine et Windows ARM64 de compilation,
tests scanner/natifs, tests HomeCloud synthétiques et build Tauri sans bundle.
Le workflow de cet arbre confirme notamment `npm ci`, `npm run build`,
`npm run test:frontend --if-present` (Linux), `cargo test --locked
--manifest-path crates/diskforge-native/Cargo.toml` (ARM64), `cargo check
--locked --manifest-path src-tauri/Cargo.toml` et `npm run tauri build --
--no-bundle` (ARM64). Les trois étapes NTFS dédiées opt-in ARM64 et
l'installation Linux privée opt-in étaient ignorées ; il ne s'agit pas de
tests de lancement, de LAN ou d'installation propre. Ne pas considérer une
commande proposée ci-dessus comme rejouée localement.

`npm run dev` et `npm run tauri dev` sont des commandes de lancement de
l'environnement de développement, pas une preuve de smoke sur ce commit.
Ne pas assimiler test ancien, maquette ou commande documentée à un nouveau test. Les
dépendances sont verrouillées par les fichiers `package-lock.json` et
`Cargo.lock`. Voir [historique CI](docs/ci.md).

## Prendre en main l'application native

1. Dans **Tableau de bord**, choisir via le dialogue natif un sous-dossier
   local autorisé. Lancer l'analyse, éventuellement l'annuler ; ne pas
   assimiler un résultat partiel à un inventaire exhaustif.
2. Consulter **Disques**, la cartographie **Treemap**, **Explorateur** et
   **Fichiers volumineux**. Un cache représente un résultat daté, pas l'état
   garanti du disque aujourd'hui.
3. Dans **Doublons**, lancer la vérification SHA-256 des candidats, consulter
   leurs chemins et choisir de conserver une copie ou toutes les copies.
   Cette décision de session ne supprime ni n'écrase aucun fichier.
4. Dans **Assistant de transfert**, choisir un fichier ordinaire et un
   sous-dossier de destination NTFS local. Lire les précontrôles et la
   confirmation native, vérifier l'état final « copie vérifiée et publiée »
   puis consulter l'historique. Une cible déjà présente doit être refusée.
5. Dans **Bibliothèques de jeux**, choisir un dossier de manifestes autorisé
   (Steam/Epic), examiner provenance, classification, état et éventuel guide
   officiel. Aucun déplacement de jeu n'est exécuté par DiskForge.
6. Dans **Assistant de transfert**, la comparaison de dossiers est une
   vérification en lecture seule ; sélectionner deux dossiers artificiels,
   comparer les manifests et vérifier explicitement les refus.
7. Dans **Rapports et restauration**, sélectionner une ligne de journal,
   exporter vers un dossier local et confirmer dans la fenêtre native. Pour
   restaurer, choisir une sauvegarde correspondant à l'empreinte du rapport
   historique, un autre dossier vide et confirmer la nouvelle copie. Ne pas
   utiliser un rapport JSON/CSV comme instruction de restauration. Voir
   [contrat de restauration](docs/rapports-v0.9.md).

Ces parcours S5/S6 ont des preuves historiques #34/#37/#40 sur données
synthétiques ; ils doivent être rejoués sur la release candidate exacte
si le périmètre est annoncé. Le déplacement effectif (suppression contrôlée
de la source) n'est pas démontré. Voir [rapport #39](docs/validation-v0.9.md). La démo web ne permet aucune
opération native.

### Démonstration avec des fichiers synthétiques sur Windows

Dans PowerShell, créer des dossiers neufs et une fixture :

```powershell
$fixture = Join-Path $env:USERPROFILE ("DiskForge-demo-" + [guid]::NewGuid().ToString("N"))
$source = Join-Path $fixture "source"
$destination = Join-Path $fixture "destination"
New-Item -ItemType Directory -Path $source,$destination | Out-Null
$a = Join-Path $source "a.txt"
$b = Join-Path $source "b.txt"
"Fixture artificielle : aucun document personnel" | Set-Content -LiteralPath $a -Encoding UTF8
Copy-Item -LiteralPath $a -Destination $b
Write-Host "Source : $source ; destination : $destination"
```

Dans la fenêtre native, analyser uniquement `$source` et repérer le doublon.
Sélectionner ensuite `a.txt` dans Transfert et `$destination` comme cible.
Contrôler la conservation de la source et l'empreinte de la copie :

```powershell
$copied = Join-Path $destination "a.txt"
Test-Path -LiteralPath $a
Test-Path -LiteralPath $copied
(Get-FileHash -LiteralPath $a -Algorithm SHA256).Hash -eq (Get-FileHash -LiteralPath $copied -Algorithm SHA256).Hash
```

Recommencer vers la même destination : la collision doit être refusée, et
les empreintes rester identiques. Ce scénario est un guide de reproduction
du parcours #40, historiquement validé sur Windows ARM64 (32 octets,
SHA-256, source conservée et collision refusée), pas un nouveau test du
candidat actuel. Ne pas débrancher un disque pendant une écriture et ne
pas tester sur des fichiers personnels.

## Confidentialité, erreurs et limites

Le scanner ne suit pas les liens et ne doit pas parcourir une installation
protégée ou une racine arbitraire. Les permissions ordinaires sont conservées.
Ne pas contourner les refus ni interpréter une valeur inconnue comme zéro.

Le cache de scan et le journal SQLite sont locaux à l'application ; ils
peuvent contenir des chemins et empreintes de fichier. Ils ne constituent ni
des sauvegardes des fichiers, ni des preuves perpétuelles. Ne pas les publier
et ne pas les exporter vers un tiers sans examiner leur contenu. La version
V0.4 ne chiffre pas ces bases elle-même.

La copie V0.4 traite le flux principal d'un fichier ordinaire, pas les ACL,
flux NTFS secondaires ou autres métadonnées étendues. Après interruption,
un partiel peut subsister et le journal peut être non terminal : ne pas
écraser, effacer ou reprendre automatiquement. Une nouvelle copie doit être
préparée séparément après vérification ; l'original est conservé.

## Vérification avant PR

Depuis la racine :

```sh
npm ci
npm run build
npm run test:frontend
cargo fmt --manifest-path exercises/size-demo/Cargo.toml -- --check
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml -- --check
cargo fmt --manifest-path crates/diskforge-scanner/Cargo.toml -- --check
cargo fmt --manifest-path crates/diskforge-native/Cargo.toml -- --check
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo test --locked --manifest-path exercises/size-demo/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml -- --nocapture
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
python3 tests/fixtures/integrations/check_fixtures.py
python3 tests/e2e/p07_041_static_checks.py
git diff --check
```

Utiliser le lanceur Python disponible sur Windows si `python3` n'existe pas.
Pour le build desktop Windows, ajouter les commandes `cargo check` et
`npm run tauri build -- --no-bundle` ci-dessus et vérifier le workflow complet.
Le script abrégé `npm run check` ne couvre pas à lui seul tous les tests
scanner/natifs. Ne pas assimiler tests React DOM (IPC synthétique),
compilation multiplateforme et essais utilisateur sur une machine réelle.

Preuves de jalons : [scanner](docs/verification-v0.1.md),
[visualisation](docs/verification-v0.2.md), [doublons](docs/verification-v0.3.md),
[transfert](docs/verification-v0.4.md) et
[preuve finale #29](https://github.com/LylianMichel/DiskForge/issues/29).
Les rapports historiques documentent leur état au moment de la préparation ;
la [CI de main V0.4](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280)
a ensuite passé ses jobs Linux et Windows ARM64.

## FAQ

- **Pourquoi la sélection de la racine du disque est-elle refusée ?** Choisir
  un sous-dossier ordinaire local autorisé, par exemple un dossier de test.
- **Les doublons peuvent-ils être effacés d'un clic ?** Non, leur vérification
  est en lecture seule et les choix n'effectuent aucune purge.
- **Que faire si la cible de transfert existe ?** Ne pas l'écraser. Choisir
  une destination autorisée différente, vérifier le journal et l'original.
- **Puis-je lancer l'application avec `npm run dev` ?** Seulement la
  démonstration web. Pour les données natives, utiliser le desktop.
- **Puis-je déplacer un jeu installé en déplaçant son dossier ?** Pas avec
  ce parcours : le client et ses contraintes doivent être respectés.

## Collaboration, roadmap et licences

Une branche par ticket, PR vers `dev`, et PR `dev` vers `main` en fin de
sprint validé. Les travaux indépendants peuvent être préparés en parallèle,
mais les dépendances doivent être intégrées dans l'ordre. Assigner la PR et
les labels/jalon correspondant au ticket. Ne publier ni données personnelles,
ni secrets, ni résultats de scans réels.

- [Cahier des charges du projet](docs/07-diskforge.md)
- [Objectifs](docs/Objectif.md)
- [Architecture](docs/architecture.md)
- [Changelog](CHANGELOG.md)
- [Préparation du candidat et décision de version](docs/versioning-release-v1.md)

Copyright © 2026 Lylian Michel pour les contributions dont il détient les droits.
Le code source et les contributions propres à DiskForge sont mis à disposition
sous la [GNU General Public License, version 3 uniquement](LICENSE)
(`GPL-3.0-only`). Les composants tiers restent soumis à leurs licences
respectives ; voir [licences et provenance](docs/licensing.md). Cette licence
source ne vaut pas validation d'un installateur, certification de sécurité ou
approbation d'une release par le projet. Les obligations relatives aux composants
redistribués doivent être vérifiées sur chaque artefact final.

## Module HomeCloud (préparation)

[Objectif, environnement et périmètre](docs/homecloud/README.md). Les preuves HomeCloud concernent des fixtures locales/loopback ; aucun
serveur desktop activé, aucun LAN ou accès distant validé. FileForge entre dans le périmètre local visé pour la V1 publique, sans être
validé pour publication à ce stade. SyncForge et HomeCloud sont reportés à
des versions ultérieures.
