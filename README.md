# DiskForge

Projet 07/31 — analyse et gestion locale du stockage. DiskForge aide à visualiser
l'espace occupé, détecter les doublons et préparer des copies vérifiées. Stack :
Rust, Tauri 2, React/TypeScript et SQLite.

> **Développement intégré sur `dev`, version technique `0.1.0`, non publié.**
> Le socle DiskForge V0.4 a été livré historiquement par #204 ; la validation
> cloud S5–S7 [#212](https://github.com/LylianMichel/DiskForge/pull/212) a ensuite été intégrée dans `dev`. DiskForge Ultimate ajoute
> des parcours locaux FileForge et SyncForge et des préparations HomeCloud.
> Référence de cette mise à jour documentaire : `44e0e39b04f2c4af4d34732d12b47348e1b6a467`.
> CI de la dernière PR [#495](https://github.com/LylianMichel/DiskForge/actions/runs/51661236762) verte sur l'arbre de ce commit. Les gates de recette,
> l'installation propre de l'Ultimate, la licence et la décision #44/#198
> restent ouverts. Aucun tag stable, release ou installateur final approuvé.

## Fonctionnalités et limites du socle vérifié

| Fonction | Périmètre du socle |
| --- | --- |
| Disques et scanner | Volumes locaux, choix natif d'un sous-dossier, annulation et résultats partiels signalés. Taille non mesurable affichée comme inconnue. |
| Visualisation | Treemap dossier/type, explorateur, fichiers volumineux, filtres, cache local daté et actualisation explicite. |
| Doublons | Candidats par taille, SHA-256 en streaming, pagination, choix de conservation sans suppression automatique. |
| Transfert | Copie d'un fichier ordinaire par blocs, entre sous-dossiers NTFS locaux Windows, confirmation native, vérification taille/SHA-256, publication sans remplacement et journal. Original conservé. |

### Fonctionnalités S5–S7 intégrées (validation finale en attente)

| Fonction | Périmètre intégré sur dev |
| --- | --- |
| Bibliothèques de jeux | Détection ciblée à la demande ou sélection manuelle des manifestes Steam/Epic, tailles déclarées et chemins non corroborés distingués ; classification conservatrice. Aucune migration autonome ni exécution de client. |
| Comparaison de dossiers | Vérification de chemins relatifs, dossiers vides, tailles et SHA-256 en lecture seule ; refus des divergences ou entrées ambiguës. Aucune copie ni opération destructive de dossier. |
| Rapports et restauration | Rapport local des 100 dernières copies, export JSON/CSV de la ligne choisie sans chemin, nom, empreinte ou erreur brute. Restauration d'une sauvegarde correspondant au journal local, dans un dossier vide, NTFS local, jusqu'à 1 Gio. Original et sauvegarde conservés, aucun écrasement. Aucun import de rapport ni retour automatique au chemin d'origine. |
| Installation | Workflow de candidats NSIS par architecture native x64 et ARM64, non signés. Les résultats d'installation sur le candidat intégré doivent rester distincts des preuves de compilation et des anciens packages V0.4. |

Aucun déplacement forcé d'un jeu ou d'une application installée, changement de
droits, suppression système, purge automatique ou déduction d'économie réelle
à partir du seul scan. Un logiciel géré par un client ne doit jamais être
déplacé arbitrairement. Les fonctionnalités sont en validation : ne pas
assimiler une maquette, un test avec IPC simulée ou un artefact CI à une
preuve de parcours utilisateur réel.

### DiskForge Ultimate : périmètre intégré, sans extension des droits

| Module | Parcours réellement raccordés / limites |
| --- | --- |
| FileForge local | Catalogue par volume NTFS choisi et confirmé (métadonnées bornées, rapport toujours partiel), navigation/onglets/double panneau, recherche et filtres dans les périmètres observés. Copie avec le moteur commun, création/renommage seulement depuis une racine d'opérations autorisée distincte. Le glisser-déposer interne crée une intention ; le sélecteur natif et la confirmation de la copie restent indépendants. Aucun déplacement de source par ce geste. |
| Transferts | Copie vérifiée et journal commun ; contrôle de pause/reprise dans la session, annulation et refus après engagement de la publication. Pas de file multi-tâches persistante ni de reprise automatique après redémarrage. |
| SyncForge local | Prévisualisation de deux dossiers explicitement choisis ; observations/versionnement locaux et watcher opt-in borné, comparaison/conflits et conservation de copies distinctes avec sélections natives séparées, journal/export, observation planifiée locale, sauvegarde et récupération **mono-fichier**. Aucun appairage inter-PC, synchronisation réseau automatique ou suppression distante. |
| HomeCloud | Moteur Rust, tests de stockage et HTTPS loopback expérimentaux, contrats de client et d'hôte natif non activés. La récupération logique DFHCBK02 en fixture vers nouvelle cible privée ne prouve pas une restauration autonome de serveur durable v5. Pas de service desktop actif, NAS/LAN, transport distant ni garantie de chiffrement au repos. |
| Jeux et autres options | Steam/Epic locales uniquement ; aperçu GameForge minimisé (pas de transmission ni migration automatique). Santé SMART : adaptateur compilé uniquement pour tests, carte non montée. Inventaire applications/désinstallation et intégrations IA : préparations désactivées, aucune exécution/élévation/envoi automatique ; PCForge reste indépendant. |
| Interface | Tableau de bord personnalisable, notifications locales opt-in, aide et thèmes. Des contrôles clavier/contrastes et gestes internes ont été réalisés sur des versions précises ; recette complète de l'Ultimate encore à mener. |

Détails : [catalogue volumes](docs/ultimate/DFU-036-explorateur-volumes.md),
[pause de copie](docs/fileforge/P11-022-pause-transfert-natif.md),
[SyncForge local](docs/syncforge/P14-011-versions-natives.md),
[sauvegarde mono-fichier](docs/P14-033-sauvegarde-et-recuperation.md),
[HomeCloud](docs/homecloud/README.md) et
[santé disque inactive](docs/ultimate/DFU-024-sante-lecture-seule.md).
Les vues d'information et fixtures ne sont pas assimilées à un service actif.

## Installation utilisateur — aucune release finale approuvée

Cibles envisagées : Windows 11 **x64 et ARM64**. Preuve historique réelle sur
le candidat S5–S7 `0a12c73106d57e2f24c681d149afa36fe0db3a27`, [workflow
installateurs/QA 51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895) :
6/6 jobs verts, packages NSIS des deux architectures, SHA-256 du payload
installé et architecture PE concordants, installation par utilisateur,
fenêtre observée/fermeture gracieuse, désinstallation/réinstallation et
témoins de persistance synthétiques intacts. Le [rapport #212](https://github.com/LylianMichel/DiskForge/pull/212) donne les hashes et
artefacts historiques non signés (leur disponibilité peut expirer).

**Limites** : ces runners Windows étaient éphémères mais prééquipés, avec
jeton administrateur. Ils ne constituent pas une preuve de VM propre sous
compte standard, de conservation/restauration du journal réel ni du build
Ultimate actuel. Le [contrôle de la PR #495](https://github.com/LylianMichel/DiskForge/actions/runs/51661236762)
a réussi Linux/Windows ARM64, compilation Tauri et tests, pas un nouvel
installateur final. Refaire le packaging et la recette #42 depuis l'arbre
final sélectionné, pour chaque architecture revendiquée.

- Aucun installateur signé, vérifié et approuvé pour une release stable
  n'est annoncé. Une empreinte publiée ne remplace ni signature ni confiance
  dans l'éditeur ; ne contourner aucune protection Windows.
- WebView2 Runtime est nécessaire au desktop. Node, npm, Rust et MSVC sont
  des outils de développement, non des dépendances du desktop installé ;
  confirmer ce comportement sur une machine propre.
- Installation, lancement, arrêt, réinstallation/désinstallation,
  persistance du journal et restauration doivent être reproduits dans une
  VM ou machine de test autorisée, sans altérer une installation existante.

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

Les commandes de CI ci-dessus ont des preuves Linux/Windows ARM64 sur le
socle, pas une garantie de fonctionnement sur toutes plateformes. Les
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
5. Dans **Bibliothèques de jeux**, déclencher la détection à la demande ou
   choisir un dossier de manifestes autorisé (Steam/Epic), examiner provenance,
   classification, état et éventuel guide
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

Ces parcours S5/S6 sont intégrés dans dev, mais leurs validations manuelles
restent distinctes des tests automatisés. La démo web ne permet aucune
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
les empreintes rester identiques. Ce scénario reproduit le parcours #40 sur données synthétiques ; il doit
être rejoué sur l’artefact final, distinct des anciennes preuves V0.4/S5–S7. Ne pas débrancher un disque pendant une écriture et ne
pas tester sur des fichiers personnels.

## Confidentialité, erreurs et limites

Le scanner ne suit pas les liens et ne doit pas parcourir une installation
protégée ou une racine arbitraire. La navigation par volume FileForge exclut
les zones système/profils non autorisés et conserve un état partiel. Les permissions ordinaires sont conservées.
Ne pas contourner les refus ni interpréter une valeur inconnue comme zéro.

Le cache de scan et le journal SQLite sont locaux à l'application ; ils
peuvent contenir des chemins et empreintes de fichier. Ils ne constituent ni
des sauvegardes des fichiers, ni des preuves perpétuelles. Ne pas les publier
et ne pas les exporter vers un tiers sans examiner leur contenu. Aucun chiffrement applicatif de ces bases au repos
n’est revendiqué pour cette version.

La copie vérifiée locale traite le flux principal d'un fichier ordinaire, pas les ACL,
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

- **Pourquoi le sélecteur de dossier refuse-t-il la racine du disque ?** Ce
  sélecteur demande un sous-dossier autorisé. Le catalogue FileForge par
  volume est un parcours distinct, limité aux métadonnées et toujours partiel.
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

Le fichier [LICENSE](LICENSE) du projet est actuellement vide ; il ne constitue
pas une autorisation de réutilisation libre. Le propriétaire doit choisir la
licence et approuver la distribution explicitement. Les notices des composants
Rust, npm, polices, icônes et ressources graphiques verrouillés doivent être
recensées puis vérifiées avant release.

## Module HomeCloud (préparation)

[Objectif, environnement et périmètre](docs/homecloud/README.md). Le service expérimental loopback et ses fixtures ne sont pas un serveur desktop actif ; aucun second desktop, connexion LAN ou accès distant activé.
