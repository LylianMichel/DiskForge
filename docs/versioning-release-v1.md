# P07-043 — Préparation documentaire de la release V1.0

**État : brouillon non publiable — Ultimate en développement sur `dev`.**
Relevé documentaire du 24/12/2026 sur `44e0e39b04f2c4af4d34732d12b47348e1b6a467`
(arbre `229124251d1d6c1e5695b499ae6990c6a7bdc99e`, identique à la tête #495
`ddea88566cec44242c34e5e1b60261d87e2f2172`). Sa
[CI 51661236762](https://github.com/LylianMichel/DiskForge/actions/runs/51661236762)
a réussi Linux/Windows ARM64. Cette preuve concerne le code compilé/testé,
pas un installateur final approuvé ni un tag. La V0.4 est une livraison
historique et le candidat cloud S5–S7 de #212 est maintenant fusionné dans
`dev` ; ses artefacts restent des preuves d'un ancien arbre.

Cette mise à jour ne change ni la version effective, ni la licence, ni le
canal final. Le ticket #43 dépend de #42 et reste ouvert : installation
propre du candidat final, licence, documentation et revue DEV non achevées.
Aucun tag, publication, activation de service ni décision GO autorisés ici.

Source de vérité : [roadmap §§6–8 et 10](07-diskforge.md), [issues GitHub](https://github.com/LylianMichel/DiskForge/issues),
[README](../README.md), [CHANGELOG](../CHANGELOG.md) et
[descripteur provisoire](release-candidate.json).

## État réellement observé au relevé (historique explicitement séparé)

| Élément | État vérifié |
| --- | --- |
| #204, livraison V0.4 | Fusion dans main (`57d74451956d5aa176ef2cc7685ddf7b95cd157f`). [CI main](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280) : Linux et compilation/tests Windows ARM64 réussis. |
| #203, transfert | [CI PR](https://github.com/LylianMichel/DiskForge/actions/runs/51442933804) : Linux et Windows ARM64 réussis. [Preuve #29](https://github.com/LylianMichel/DiskForge/issues/29) : copie synthétique 65 octets C: vers D:, empreintes identiques, original préservé, collision suivante refusée, journal publié. Déconnexion simulée seulement. |
| #206, accélération CI | Fusion sur dev (`ec1bdfe11c403812bed986d0e67260b45ab4c1c9`), [CI dev](https://github.com/LylianMichel/DiskForge/actions/runs/51457759604) : deux jobs verts. Mesures de gain encore attendues sur cache chaud. |
| Jeux (#30–34) | Intégrés et fermés administrativement au relevé. [PR #209](https://github.com/LylianMichel/DiskForge/pull/209) et CI verte pour la classification ; retest pur recontrôlé 5/5, 135 combinaisons le 24/12 sur `f01efd76`. Ce n’est pas une preuve de migration physique d’un jeu. |
| Tests matériels et installateurs (#35–39) | #36–38 fermés, #35 et #39 ouverts. #212 intégré ; supports réels, droits compte standard, rapport/restauration et gate DEV restent à valider selon périmètre. |
| E2E, sécurité, VM propre (#40–42) | #40 fermé, #41/#42 ouverts. #212 démontre les fixtures de sécurité, le parcours et le smoke historique, pas la recette propre du build Ultimate final. |
| Ultimate sur dev, #198 | FileForge et SyncForge locaux, préparations HomeCloud/SMART/applications/IA inactives. Transport inter-PC, sauvegarde durable v5, sécurité, accessibilité et matériel restent à valider. #198 ouvert. |
| Décision #44 | Non prise ; RC/bêta ou V1.0 stable à choisir par le propriétaire. |
| Licence | Fichier LICENSE de 0 octet sur le SHA de référence. Choix explicite du propriétaire et notices requis. |

Les documents d'anciens sprints sont des rapports historiques et peuvent
encore signaler des étapes en attente au moment de leur rédaction. Ne pas les
réécrire comme si le candidat V1.0 avait passé tous ces tests. Conserver les
preuves et ajouter les résultats datés au nouveau candidat.

## Preuves historiques du candidat S5–S7, pas de l'Ultimate actuel

[PR #212](https://github.com/LylianMichel/DiskForge/pull/212) fusionnée vers
`dev`, tête historique `0a12c73106d57e2f24c681d149afa36fe0db3a27`, merge
`4580a0d626a7fef78aab903a5658d1dc067697ed`. Son
[workflow 51473779891](https://github.com/LylianMichel/DiskForge/actions/runs/51473779891)
a réussi 2/2 (Linux et Windows ARM64), et le
[workflow 51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895)
a réussi 6/6 (benchmarks scanner, NSIS et installation sur les deux architectures).

| Architecture | SHA-256 historique du setup.exe | Smoke CI |
| --- | --- | --- |
| ARM64 | `76E4A22BE3B40AE82EE90EF58C088751E019A3A8700288E1DE99BA4E3E38F8D1` | [Job 159072811396](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/job/159072811396) |
| x64 | `FB2CA417A14B9AB8372CA8FD06C6A9715177DD927BD576295B502C521F19483C` | [Job 159072811436](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/job/159072811436) |

Le rapport de #212 atteste le payload installé à l'empreinte attendue,
l'architecture PE, l'installation par utilisateur, la fenêtre principale et
fermeture gracieuse, la désinstallation/réinstallation et la conservation des
témoins synthétiques app-local et extérieurs. Les SHA ci-dessus identifient
les setup.exe extraits (pas les ZIP). Artefacts de CI historiques non signés,
à disponibilité limitée ; ne pas les présenter comme un téléchargement
stable ou comme une preuve du nouvel arbre Ultimate. Runners Windows
éphémères mais prééquipés et comptes avec jeton administrateur : ni VM
standard propre, ni preuve de journal applicatif/restauration réelle, ni
validation sur supports physiques du développeur. Rejouer #42 sur les
artefacts finaux avec le même commit exact, et conserver les résultats
expurgés. Le rapport #212 conserve les mesures et détails d'époque.

## Version technique : constat et proposition

Le contrôle en lecture seule des manifests au SHA documentaire actuel montre :

| Emplacement | Valeur |
| --- | --- |
| package.json, package-lock.json (version du package racine) | 0.1.0 |
| src-tauri/tauri.conf.json | 0.1.0 |
| src-tauri/Cargo.toml, entrée locale diskforge du Cargo.lock | 0.1.0 |
| crates/diskforge-domain, diskforge-scanner, diskforge-native, diskforge-homecloud | versions de crates internes 0.1.0 |
| exercises/size-demo | démonstration autonome 0.1.0 |

Ces valeurs sont des versions réelles de développement, différentes des
jalons V0.4/V0.5 de la roadmap. Ni `README`, ni `CHANGELOG`, ni
`release-candidate.json` ne doivent changer la version effective
automatiquement. Proposition non approuvée : `1.0.0-rc.1` pour identifier
un premier candidat technique. Stable : `1.0.0` seulement après décision #44.

### Synchroniser les versions après validation explicite

- Déterminer le canal (RC/bêta ou stable), le numéro SemVer retenu, les
  fonctionnalités incluses/exclues et l'autorisation de diffusion.
- Mettre à jour dans une PR distincte de versionnement les versions racines
  de package.json et package-lock.json, de src-tauri/tauri.conf.json
  et du paquet application src-tauri/Cargo.toml. Regénérer uniquement les
  entrées de verrouillage affectées ; ne pas éditer ou supprimer les locks
  pour faire passer un build. Si `npm version` est utilisé, le lancer sans
  tag Git ni scripts non examinés (`--no-git-tag-version --ignore-scripts`).
  Faire relire le diff avant commit.
- Les crates internes et le mini-exercice peuvent évoluer indépendamment.
  Ne modifier leurs versions que si un choix de versionnement distinct le
  justifie ; dans ce cas contrôler aussi chaque Cargo.lock qui les référence.
  Ne pas remplacer globalement les occurrences de 0.1.0 : des dépendances
  extérieures emploient leurs propres versions.
- Contrôler les overrides de configuration Tauri Windows ajoutés par #38
  et les paramètres d'installateur. Si un MSI est retenu, WiX exige une
  version numérique adaptée ; une prérelease SemVer doit être vérifiée
  au bundler et sa correspondance installateur documentée, pas obtenue par
  troncature aveugle ou utilisation d'un nombre non validé. Conserver
  l'identifiant de bundle `com.diskforge.app` et les codes d'upgrade stables
  pour la persistance et les mises à jour.
- Rejouer les tests verrouillés, produire les candidats x64/ARM64 depuis le
  **même commit exact**. Refaire le test sur machine propre #42 avec les
  artefacts finaux : un changement de version invalide une preuve antérieure
  si elle portait sur un autre build. Vérifier la version affichée par le
  programme, l'installateur et le processus de mise à jour.
- Dater l'entrée de CHANGELOG seulement après identification du commit et du
  canal. Mettre à jour le descripteur JSON avec décision, artefacts et preuves ;
  il doit rester `draft-not-publishable` tant qu'un critère bloquant demeure.
  Une fois les preuves et accords réunis, le développeur valide la PR
  `dev → main`, puis #44 décide s'il faut créer un tag/release ou rester en
  bêta. Aucun tag n'est créé par cette préparation.

Sources : [Tauri — configuration](https://v2.tauri.app/reference/config/),
[Tauri — installateurs Windows](https://v2.tauri.app/distribute/windows-installer/).

### Contrôle reproductible, lecture seule

Après versionnement, exécuter depuis la racine avec Python 3.11+ :

```python
import json
import tomllib
from pathlib import Path

p = json.loads(Path("package.json").read_text(encoding="utf-8"))
lock = json.loads(Path("package-lock.json").read_text(encoding="utf-8"))
tauri = json.loads(Path("src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
cargo = tomllib.loads(Path("src-tauri/Cargo.toml").read_text(encoding="utf-8"))
cargo_lock = tomllib.loads(Path("src-tauri/Cargo.lock").read_text(encoding="utf-8"))
local = [
    x["version"] for x in cargo_lock["package"]
    if x["name"] == cargo["package"]["name"] and "source" not in x
]
values = [p["version"], lock["version"], lock["packages"][""]["version"],
          tauri["version"], cargo["package"]["version"], *local]
assert len(local) == 1, local
assert len(set(values)) == 1, values
print("Version application cohérente :", values[0])
```

Le contrôle a été exécuté en lecture seule sur le SHA documentaire actuel ;
résultat : version application cohérente à **0.1.0**, aucun fichier de
configuration changé. Si le futur projet utilise un chemin vers package.json
dans le champ version Tauri, adapter le contrôle à cette configuration avant
de conclure.

Après mise à jour des manifests et locks, utiliser les commandes du README et
du workflow CI, en conservant `--locked` sur les validations. Le passage de ce
contrôle documentaire ne prouve ni le fonctionnement du MSI/NSIS ni une
installation réussie.

## Checklist de release candidate, non signée tant que non validée

Pour chaque architecture réellement validée, renseigner dans le descripteur
le nom, taille, SHA-256, format du fichier, version affichée, canal, commit,
lien du run de CI, état de signature réel et test VM propre. Les installateurs historiques x64/ARM64 ont été testés sur runners ; les
installateurs finaux x64/ARM64 restent des **cibles à valider**. Ne pas présenter une compilation hors bundle
comme un installateur. La signature n'est pas attestée à ce stade. Une somme
de contrôle identifie le fichier, pas l'identité de son éditeur ; ne demander
de contourner ni SmartScreen ni l'antivirus. Si la diffusion d'un candidat non
signé est approuvée, déclarer clairement cet état et réserver les tests à
des évaluateurs informés et à des environnements autorisés.

| Contrôle | Attendu | État du candidat |
| --- | --- | --- |
| #34 | Aucun déplacement arbitraire de jeu géré par DRM/client ; preuve native et fixture répertoire | Fermé administrativement ; fixture classification/distinction, pas migration réelle |
| #35–39 | Essais matériels, droits, temps/RAM, rapport/restauration, installateur et limites | #36–38 fermés ; #35/#39 PENDING, preuves historiques partielles |
| #40 | Parcours doublons puis copie SHA-256 depuis la fenêtre native avec fichier artificiel | Fermé ; rejouer sur nouvel artefact exact |
| #41 | Cas critiques de sécurité/permissions, confidentialité, dépendances et ressources ; aucun blocage masqué | PENDING : ACL standard/droits, secrets, audit actuel et revue DEV |
| #42 | Installer, démarrer, arrêter, réinstaller et désinstaller sur environnement propre, persistance vérifiée | Smoke historique x64/ARM64 vert ; nouvelle VM standard et journal/restauration réelle PENDING |
| Preuve de version | Identifiant stable, versions synchronisées, mêmes binaires et checksums que le test final | À renseigner |
| Documentation (#43) | README reproductible par une autre personne, limites, captures réelles autorisées, changelog daté, arrêt en cas d'erreur | Actualisation factuelle, encore brouillon tant que #42/licence non validés |
| Licence et notices | Choix du propriétaire, notices des composants redistribués vérifiées | Bloqué en attente de décision |
| #44 / #198 | Décision RC/bêta/stable, diffusion explicite et tag éventuel après validation | Non décidée ; transport/stockage distant, SMART et autres options non validées restent désactivés |

Ne pas fermer #44 ou déclarer stable si les preuves manquent. Si une
fonctionnalité est repoussée, l'indiquer explicitement dans le périmètre,
le README et le changelog ; conserver bêta si un défaut bloquant demeure.

## Licences des dépendances et ressources : préparation, pas d'avis juridique

Le fichier LICENSE est vide (0 octet) au SHA de référence. Ne pas choisir une
licence au nom du propriétaire ni considérer le dépôt public comme autorisant
la copie/modification/redistribution. Demander son choix explicite avant
publication, puis ajouter le texte approuvé par le propriétaire.

L'inventaire **historique** des 174 entrées dépendances du package-lock
(toutes plateformes, production/développement/options confondues) avait donné
cette distribution des déclarations `license`, à recalculer avant diffusion :

| Déclaration du lock npm | Entrées |
| --- | ---: |
| MIT | 125 |
| Apache-2.0 OR MIT | 13 |
| MPL-2.0 | 12 |
| ISC | 10 |
| Apache-2.0 | 6 |
| OFL-1.1 | 2 |
| BSD-2-Clause | 2 |
| BSD-3-Clause | 2 |
| CC-BY-4.0 | 1 |
| BlueOak-1.0.0 | 1 |

Aucune entrée de ce lock ne manquait de champ license, mais ce recensement
n'est pas une analyse de compatibilité ni une liste des composants réellement
redistribués. Refaire l'inventaire après intégration des fonctionnalités
et vérifier les textes, attributions, éventuelles notices et obligations
applicables au bundle exact.

```python
from collections import Counter
import json
from pathlib import Path
packages = json.loads(Path("package-lock.json").read_text(encoding="utf-8"))["packages"]
print(Counter(item.get("license", "unknown") for path, item in packages.items() if path))
```

Pour les crates, capturer `cargo metadata --locked --format-version 1 --manifest-path src-tauri/Cargo.toml`
sur le candidat autorisé, analyser les déclarations licence ou fichier licence
des versions effectivement verrouillées et distinguer runtime, build et tests.
Les Cargo.lock du socle ne suffisent pas à déterminer les licences. Vérifier
aussi les notices de SQLite embarqué, Geist/Geist Mono (polices), Lucide
(icônes), ressources Stitch/illustrations et termes de redistribution du
runtime WebView2 si le package en inclut. Ne pas publier des captures ou
archives de maquettes dont les droits de partage n'ont pas été confirmés.

Une preuve de licence non résolue doit être une limitation explicite ou un
blocage de diffusion selon le cas. La documentation finale ne doit pas
qualifier le logiciel de libre ni annoncer un installateur signé sans preuve.
