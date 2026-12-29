# Licences et provenance de DiskForge

## Licence du projet

Le 28 décembre 2026, Lylian Michel a choisi la GNU General Public License,
version 3 uniquement (`GPL-3.0-only`) pour les contributions sur lesquelles il
détient les droits. Le texte complet est dans [LICENSE](../LICENSE). Les
éléments tiers conservent leurs licences, leurs droits d'auteur et leurs
conditions d'attribution ; le projet ne prétend pas les relicencier.
La source peut être partagée conformément à ses licences ; ce choix ne
constitue ni une certification de conformité des artefacts ni une décision
de release stable ou de publication d'installateur.

## État des preuves au 28/12/2026

Base : `dev` `a04ef7cd86dc9606ad6cab7022c3c2358ab5c9a0`. Inventaire déclaratif, en lecture seule.
Les comptes ne constituent pas une analyse juridique ni la liste des
composants effectivement embarqués dans un installateur.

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
| **Total** | **174** |

Les 174 entrées hors racine comportent une déclaration de licence. Les
versions de `lightningcss` et ses binaires optionnels (MPL-2.0), ainsi que
`caniuse-lite` (CC-BY-4.0) et `lru-cache` (BlueOak-1.0.0) concernés, sont
marqués développement dans le lock : leur présence ne prouve pas leur
redistribution. Geist/Geist Mono (OFL-1.1), Lucide (ISC) et les composants
Tauri conservent leurs notices.

Rust : 469 versions de crates externes uniques dans les six Cargo.lock
(plateformes et usages confondus). 261 manifestes de versions correspondantes
ont été lus dans un cache local ; 208 manquaient dans ce cache et restent
inconnues. Des déclarations MPL-2.0, Unicode-3.0 et diverses licences
permissives ont notamment été recensées. Aucune déclaration n'est assimilée
à une preuve de compatibilité effective ni à un audit de vulnérabilités.

## Template Tauri et identité visuelle

Les fichiers suivants étaient identiques, par SHA Git, à des fichiers du
[template create-tauri-app](https://github.com/tauri-apps/create-tauri-app)
(arbre amont `e165c55fe0562fad928822c4b8c7f3559163cde4`) :

- `src-tauri/.gitignore`
- `src-tauri/build.rs`
- `src/vite-env.d.ts`
- `tsconfig.json`
- `tsconfig.node.json`

Code du template : © 2019–2022 The Tauri Programme within The Commons
Conservancy, MIT et/ou Apache-2.0 selon leur provenance. Les textes amont
sont conservés dans [MIT](../LICENSES/tauri-MIT.txt) et
[Apache-2.0](../LICENSES/tauri-Apache-2.0.txt). Cette attribution n'exclut pas
d'autres parties dérivées qui nécessitent les mêmes vérifications.

Les 16 anciens fichiers `src-tauri/icons/` étaient identiques aux icônes
du template, dont le logo est déclaré CC-BY-NC-ND par l'amont. Ils sont
remplacés dans ce changement, sans modifier l'historique Git, par un emblème
DiskForge original construit à partir de formes vectorielles propres, sans
police ni ressource tierce. Source :
[`diskforge-logo.svg`](../src-tauri/icons/diskforge-logo.svg).
Le nom, les dimensions et les formats des 16 fichiers générés sont conservés.
Les archives et captures de maquettes ne sont pas incluses. La provenance de
l'interface est décrite dans [frontend-stitch.md](frontend-stitch.md) :
les droits sur les entrées et éléments tiers du design Stitch et les
conditions applicables à l'export doivent être vérifiés avant une
distribution qui les contient. Les [conditions Google](https://policies.google.com/terms)
ne constituent pas une garantie de droits sur des contenus tiers.

## Régénération des icônes

Le rendu initial a été généré avec Inkscape 1.4, Python 3.12.16 et Pillow
13.0.0 (rendu 2048 pixels, redimensionnement Lanczos). Les 16 fichiers ont
été décodés et leurs dimensions et transparences contrôlées ; l'inspection
visuelle a couvert les tailles 16 à 512 px. Le script de régénération
`scripts/generate-diskforge-icons.py` reproduit cette procédure vers un
répertoire neuf, sans écraser les ressources du dépôt. Exemple depuis la
racine, avec ces outils préalablement disponibles :

```sh
python scripts/generate-diskforge-icons.py diskforge-icons-staging
```

Comparer les formats, empreintes et le rendu avant d'adopter les fichiers ;
les octets compressés peuvent varier avec les versions. Ce script n'est
pas exécuté automatiquement pendant le build. Le packaging Windows et
l'affichage sur la machine cible restent à compiler et vérifier.

## Avant toute release

- Finaliser l'inventaire exact des dépendances livrées par architecture,
  incluant SQLite, polices, ressources, NSIS et WebView2 si redistribués,
  et résoudre les 208 versions Rust restées inconnues.
- Vérifier les licences et mentions applicables, y compris les obligations
  de source et les notices des fichiers tiers, les droits des contributeurs
  et la source correspondante (scripts/config nécessaires).
- Compiler et tester l'installateur final sur une machine adaptée et vérifier
  les critères #41–44. La validation de la signature reste indépendante.
- SignPath Foundation exige notamment un projet open source maintenu, une
  diffusion antérieure dans la forme à signer, un build vérifiable et des
  approbations de signature. [Conditions](https://signpath.org/terms).
  Un candidat limité doit d'abord être autorisé et validé ; pas de
  candidature, signature, tag ou publication automatique. La signature
  du setup ne remplace pas celle du lecteur dédié : les preuves de signature
  et d'ouverture réelle relèvent de [#623](https://github.com/LylianMichel/DiskForge/issues/623),
  distinct de #100 clos pour son périmètre de développement.

## Contrat documentaire d’un futur artefact distribué (#41, #43)

Relevé de `dev` `46d54ac46dccc245df22c66ed881cbf1c14f1f3f`, après intégration du choix GPL-3.0-only (#619). La [CI de la PR #619](https://github.com/LylianMichel/DiskForge/actions/runs/52299145366) et la [CI du commit intégré](https://github.com/LylianMichel/DiskForge/actions/runs/52301928715) ont réussi les vérifications frontend/domaine Linux et la compilation Tauri Windows ARM64. Ces exécutions ne valident pas le packaging NSIS, l’extraction du contenu ou une installation propre.

Le workflow [package-windows.yml](../.github/workflows/package-windows.yml) conserve ses deux inventaires QA : `package-candidate/` (setup NSIS, `build-info.json`, `SHA256SUMS.txt`) et `portable-candidate/` (`diskforge.exe`, `build-info.json`, `SHA256SUMS.txt`). Le `LICENSE` de la racine et les notices de tiers ne figurent pas dans ces inventaires ; ni `bundle.license`, `bundle.licenseFile` ni `bundle.resources` n'est explicite dans [tauri.conf.json](../src-tauri/tauri.conf.json). Ces constatations portent sur la configuration et le contrat QA, pas sur le contenu effectivement extrait du setup, ni sur une distribution autorisée.

Avant une diffusion de binaire, préparer pour chacun des artefacts x64 et ARM64 un dossier de livraison distinct des candidats CI :

- Identifiant du candidat (commit/arbre, run/architecture) et SHA-256 de chaque fichier final, après éventuelle signature ; inventaire réellement observé de la livraison, pas seulement la liste des locks.
- Copie intégrale GPLv3, notices et textes de licence des composants réellement redistribués ; vérifier leur présence et leur lisibilité dans le paquet ou son dossier de téléchargement, conserver les mentions et conditions propres aux tiers. Les noms/versions, origine, licence retenue lorsqu’alternative, justification d’inclusion et emplacement de la notice sont à consigner. L’inventaire Rust incomplet reste bloquant.
- Accès gratuit et équivalent au code source correspondant exactement au binaire proposé, avec scripts/configuration et informations nécessaires à sa construction/installation, sous réserve des exceptions applicables ; publier le lien/empreinte du source correspondant à côté du téléchargement du binaire. Ne pas substituer une branche mutable ou un simple lien générique au candidat correspondant ([GPLv3 §§1, 4–6](https://www.gnu.org/licenses/gpl-3.0.html)).
- Identifier le mode WebView2 effectivement retenu et ce qui est embarqué ou téléchargé depuis Microsoft ; aucune option `webviewInstallMode` n’est explicite dans les configurations actuelles. La documentation Tauri décrit un bootstrapper téléchargé par défaut ; le comportement réel et les conditions propres aux composants redistribués restent à vérifier ([Tauri](https://v2.tauri.app/distribute/windows-installer/), [Microsoft](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)). Ne pas annoncer un installateur autonome/hors ligne sans preuve.
- Verrouiller le dossier de livraison à la liste exacte des fichiers vérifiés, sans secrets, logs privés, captures ni données personnelles. Confirmer contenu, signature, installation/désinstallation/persistance sur le même candidat et obtenir le GO de release ; ne pas modifier ou signer les anciens artefacts QA pour satisfaire rétroactivement ces critères.

Statut au relevé : inventaire de distribution finale et notices complètes NON VALIDÉS ; source correspondante pour un binaire final NON PRODUITE ; installateur final/signature NON VALIDÉS. Le choix de licence source ne permet pas de clôturer #41/#43 ou de publier un binaire.
