# P07-043 — Préparation documentaire de la release V1.0

**État : brouillon non publiable — candidat de validation S5–S7.** Base
`dev` utilisée pour l'agrégat : `5dd922892360d66cbf673e3ac6f73b128aed1eeb`,
préparation du 24/12/2026. La livraison V0.4 est passée dans
`main` ; ce n'est pas la validation d'un installateur V1.0. Cette branche
ne choisit ni la version effective, ni la licence, ni le canal final, ne
crée aucun tag/release et ne promeut aucun artefact à une distribution
publique. Le ticket #43 dépend de #42 ; l'agrégation anticipée dans une branche
temporaire sert uniquement à exécuter la validation cloud. Aucune fusion vers
dev/main ni décision de publication avant les preuves et validations.

Source de vérité : [roadmap §§6–8 et 10](07-diskforge.md), [issues GitHub](https://github.com/LylianMichel/DiskForge/issues),
[README](../README.md), [CHANGELOG](../CHANGELOG.md) et
[descripteur provisoire](release-candidate.json).

## État réellement observé à la préparation

| Élément | État vérifié |
| --- | --- |
| #204, livraison V0.4 | Fusion dans main (`57d74451956d5aa176ef2cc7685ddf7b95cd157f`). [CI main](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280) : Linux et compilation/tests Windows ARM64 réussis. |
| #203, transfert | [CI PR](https://github.com/LylianMichel/DiskForge/actions/runs/51442933804) : Linux et Windows ARM64 réussis. [Preuve #29](https://github.com/LylianMichel/DiskForge/issues/29) : copie synthétique 65 octets C: vers D:, empreintes identiques, original préservé, collision suivante refusée, journal publié. Déconnexion simulée seulement. |
| #206, accélération CI | Fusion sur dev (`ec1bdfe11c403812bed986d0e67260b45ab4c1c9`), [CI dev](https://github.com/LylianMichel/DiskForge/actions/runs/51457759604) : deux jobs verts. Mesures de gain encore attendues sur cache chaud. |
| Jeux (#30–34) | #30–33 intégrés dans dev et automatisés verts selon le PV #34 ; validation manuelle #34 encore attendue. |
| Tests matériels et installateurs (#35–39) | Préparation réunie dans le candidat, preuves matérielles et installation restent à valider sur cette version. |
| E2E, sécurité, VM propre (#40–42) | Contrôles et procédures intégrés au candidat temporaire ; résultats finals et preuve des cibles réelles encore à compléter. |
| Décision #44 | Non prise ; RC/bêta ou V1.0 stable à choisir par le propriétaire. |
| Licence | Fichier LICENSE vide dans la base. Choix explicite requis. |

Les documents d'anciens sprints sont des rapports historiques et peuvent
encore signaler des étapes en attente au moment de leur rédaction. Ne pas les
réécrire comme si le candidat V1.0 avait passé tous ces tests. Conserver les
preuves et ajouter les résultats datés au nouveau candidat.

## Version technique : constat et proposition

Le contrôle local des manifests au commit de base montre :

| Emplacement | Valeur |
| --- | --- |
| package.json, package-lock.json (version du package racine) | 0.1.0 |
| src-tauri/tauri.conf.json | 0.1.0 |
| src-tauri/Cargo.toml, entrée locale diskforge du Cargo.lock | 0.1.0 |
| crates/diskforge-domain, diskforge-scanner, diskforge-native | versions de crates internes 0.1.0 |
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

Le contrôle a été exécuté en lecture seule sur le commit préparatoire ;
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
lien du run de CI, état de signature réel et test VM propre. Les installateurs
x64/ARM64 sont des **cibles** ; ne pas présenter une compilation hors bundle
comme un installateur. La signature n'est pas attestée à ce stade. Une somme
de contrôle identifie le fichier, pas l'identité de son éditeur ; ne demander
de contourner ni SmartScreen ni l'antivirus. Si la diffusion d'un candidat non
signé est approuvée, déclarer clairement cet état et réserver les tests à
des évaluateurs informés et à des environnements autorisés.

| Contrôle | Attendu | État du candidat |
| --- | --- | --- |
| #34 | Aucun déplacement arbitraire de jeu géré par DRM/client ; preuve native et fixture répertoire | À renseigner |
| #35–39 | Essais matériels, droits, temps/RAM, rapport/restauration, installateur et limites | À renseigner |
| #40 | Parcours doublons puis copie SHA-256 depuis la fenêtre native avec fichier artificiel | À renseigner |
| #41 | Cas critiques de sécurité/permissions, confidentialité, dépendances et ressources ; aucun blocage masqué | À renseigner |
| #42 | Installer, démarrer, arrêter, réinstaller et désinstaller sur environnement propre, persistance vérifiée | À renseigner, par architecture |
| Preuve de version | Identifiant stable, versions synchronisées, mêmes binaires et checksums que le test final | À renseigner |
| Documentation | README reproductible par une autre personne, limites, captures réelles autorisées, changelog daté, arrêt en cas d'erreur | Brouillon |
| Licence et notices | Choix du propriétaire, notices des composants redistribués vérifiées | Bloqué en attente de décision |
| #44 | Décision RC/bêta/stable, diffusion explicite et tag éventuel après validation | Non décidée |

Ne pas fermer #44 ou déclarer stable si les preuves manquent. Si une
fonctionnalité est repoussée, l'indiquer explicitement dans le périmètre,
le README et le changelog ; conserver bêta si un défaut bloquant demeure.

## Licences des dépendances et ressources : préparation, pas d'avis juridique

Le fichier LICENSE est vide sur la base de travail. Ne pas choisir une
licence au nom du propriétaire ni considérer le dépôt public comme autorisant
la copie/modification/redistribution. Demander son choix explicite avant
publication, puis ajouter le texte approuvé par le propriétaire.

L'inventaire des **174 entrées dépendances** du package-lock (toutes
plateformes, production/développement/options confondues) a donné cette
distribution des déclarations `license` :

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
