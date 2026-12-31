# #713 — Dossier des notices et du candidat final V1

**Brouillon de préparation, non publiable.** Relevé du 31/12/2026 sur
`dev` `16af7c37c3d88cdf93f37dc9ec5e83c2195ced44`.
Couvre DiskForge + FileForge local minimal, sans activation des fonctions
reportées. La licence source GPL-3.0-only est distincte de la conformité
des binaires. Voir [licences et provenance](licensing.md), [#713](https://github.com/LylianMichel/DiskForge/issues/713),
[#623](https://github.com/LylianMichel/DiskForge/issues/623) et
[#44](https://github.com/LylianMichel/DiskForge/issues/44).

## Avancement vérifié — 31/12/2026 à 18 h CET

L'inventaire de départ ci-dessous reste historique. Les contrôles suivants
complètent la préparation, sans modifier les critères d'acceptation.

| Preuve | Résultat et limite |
| --- | --- |
| [Archives #23](https://github.com/LylianMichel/DiskForge/issues/713#issuecomment-8255008879) | Quatre ZIP et quatre EXE contrôlés en lecture seule ; empreintes, CRC et manifests cohérents. Chaque archive contient trois fichiers seulement ; aucune notice séparée. Extraction indépendante du payload et installation non prouvées. |
| [Audit #23](https://github.com/LylianMichel/DiskForge/issues/713#issuecomment-8255103177) | Source exacte : 889/889 blobs identiques ; npm audit 174 entrées, aucun avis signalé ; 469/469 versions Rust vérifiées, aucun avis OSV signalé, une version retirée. Limité aux bases et date du relevé. |
| [Correction et inventaire Windows #718](https://github.com/LylianMichel/DiskForge/issues/713#issuecomment-8255742175) | `field-offset` 0.3.8 sélectionné par Cargo, non retiré lors du contrôle ; absent des deux graphes filtrés Windows. 248 archives Rust externes par architecture vérifiées, 466 textes candidats collectés (dont 7 compléments). Rôles du graphe, pas contenu binaire attesté. |
| [Inventaire frontend #718](https://github.com/LylianMichel/DiskForge/issues/713#issuecomment-8255782598) | Sept packages observés dans la sortie Vite Linux, huit textes usuels, onze polices WOFF2 comparées aux sources. Pas de preuve du setup Windows ni d'arbitrage des licences alternatives. |
| [Build de test #24](https://github.com/LylianMichel/DiskForge/actions/runs/52981698689) | Commit `6720eefba1aadf13798ea1f15425f36f1f9536b0`, 494 tests réussis et 17 ignorés par architecture. Les quatre ZIP sont référencés par GitHub ; téléchargement/recalcul indépendant non effectué pour ce build. Sans signature ni recette finale. |

Les verrous de l'arbre de développement vérifié
`57e43ae5d847756f048a3d6ddfc4e5493a45582c` correspondent aux deux blobs
utilisés pour la collecte #718 : Cargo desktop
`441b364e1a0efc41c358130608f9a5537d4b86f0` et npm
`672055c3138c3e3fe9ab04b13371e068c0b8217c`. Ce rapprochement ne remplace
pas un audit actualisé de tous les verrous et de l'artefact final.
La [CI 52989260885](https://github.com/LylianMichel/DiskForge/actions/runs/52989260885)
a réussi après #719, mais aucun build d'installation de cet arbre n'est attesté.

**À rapprocher à la livraison :** inventaire réel des composants, textes et
attributions applicables y compris WebView2, source du candidat exact,
signature, preuve indépendante du payload et recette standard x64/ARM64.
Les textes conservatoires collectés ne sont pas déclarés intégrés aux binaires,
ni autorisés pour une redistribution non examinée. Les portes #713/#623/#44/#134
restent ouvertes.

## Inventaire de départ — déclarations, pas redistribution attestée

Les six Cargo.lock de la CI et package-lock.json sont identiques aux blobs
du 28/12. 469 versions de crates externes uniques, 174 entrées npm hors
racine, toutes avec déclaration ; 165 marquées dev, 9 non marquées dev.
Voici les neuf entrées npm non marquées dev. **L'inclusion dans le bundle
final et les textes de licence effectifs restent à vérifier pour chaque
ligne**, notamment les entrées de types qui ne sont pas présumées
redistribuées. Une déclaration alternative n'est pas une décision de licence.

| Composant | Version verrouillée | Licence déclarée | Inclusion finale |
| --- | --- | --- | --- |
| @fontsource-variable/geist | 5.3.1 | OFL-1.1 | inconnue |
| @fontsource-variable/geist-mono | 5.3.1 | OFL-1.1 | inconnue |
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT | inconnue |
| @types/react | 19.3.4 | MIT | inconnue (types) |
| csstype | 3.2.4 | MIT | inconnue (types) |
| lucide-react | 1.96.0 | ISC | inconnue |
| react | 19.3.1 | MIT | inconnue |
| react-dom | 19.3.1 | MIT | inconnue |
| scheduler | 0.28.0 | MIT | inconnue |

Le verrou desktop comprend 439 entrées externes. Le graphe du build exact,
les textes des versions effectivement incluses et la distinction runtime,
build/tests restent à établir par architecture ; les 469 versions ne
peuvent pas être prises pour la liste de redistribution. SQLite est
compilé avec l'option bundled de rusqlite : identifier version SQLite,
libsqlite3-sys, wrappers et autres composants effectivement utilisés
et leurs textes ou notices applicables.

Le dépôt contient LICENSE (GPLv3) et les textes Tauri
`LICENSES/tauri-MIT.txt` et `LICENSES/tauri-Apache-2.0.txt`.
Ce n'est pas un inventaire exhaustif. Vérifier également l'iconographie
et les polices réelles, le logo original, les ressources Stitch et leurs
conditions d'utilisation. La provenance du design est décrite dans
[frontend-stitch.md](frontend-stitch.md) ; ne pas supposer que tout
fichier de l'archive externe peut être redistribué.

## Dossier de livraison séparé du packaging QA existant

Le workflow [package-windows.yml](../.github/workflows/package-windows.yml)
produit des candidats de test, dont les répertoires vérifiés ont chacun
un inventaire fixe de trois fichiers. Ne pas modifier ces gardes pour
faire passer les notices, ne pas qualifier ces candidats de release.
La configuration Tauri ne spécifie pas explicitement les champs
bundle.license, bundle.licenseFile, bundle.resources ou webviewInstallMode ;
cela ne prouve pas le contenu du setup. Examiner le mode WebView2 et
les fichiers effectivement livrés, sans supposer un installateur autonome.

Pour chaque architecture **x64 et ARM64**, constituer un dossier de livraison
distinct, après identification et validation du candidat exact :

- [ ] Identité du commit, architecture, provenance du run et date de recette.
- [ ] Artefact final exact, empreinte SHA-256 et signature vérifiée (#623).
- [ ] Source correspondante immuable du même arbre, avec scripts/configuration
  nécessaires à la reconstruction, lien et empreinte de l'archive.
- [ ] GPLv3 intégrale, notices tierces et textes applicables à toutes les
  ressources réellement redistribuées ; chaque attribution reliée au fichier.
- [ ] Inventaire des composants, versions, origine, rôle runtime/build/test,
  preuve d'inclusion ou de non-inclusion, licence retenue (si alternative),
  emplacement du texte et état de revue. Les inconnues demeurent inconnues.
- [ ] Preuve de contenu de l'installateur, mode WebView2 effectif, installation
  propre sous profil standard, démarrage, désinstallation, restauration et
  mise à jour manuelle officielle sans perte. Rapport x64/ARM64.
- [ ] Contrôle des avis de sécurité et états d'index actuels du graphe
  verrouillé, droits et confidentialité sur cible propre ; anomalies bloquantes
  résolues, aucune divulgation de données personnelles.
- [ ] README FR/EN, changelog, versionnement et notes de release mis à jour
  depuis ces résultats, revue développeur, puis GO #713, #623 et #44/#134.

Aucun nouvel installateur n'est produit ni publié par cette checklist.
L'inventaire réel, les textes complets, la source correspondante pour le
binaire final, la signature et la recette finale ne sont pas attestés.

## Références de préparation

- [GNU GPLv3, sections 1, 4–6](https://www.gnu.org/licenses/gpl-3.0.html).
- [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)
  : résolution exacte et déclarations licence ou fichier de licence,
  à distinguer du contenu réellement embarqué.
- [Vite, options de build](https://vite.dev/config/build-options)
  : le graphe de production et les sorties doivent être rapprochés.
- [SQLite copyright](https://www.sqlite.org/copyright.html)
  : le cœur SQLite et ses wrappers doivent rester distingués.
- [Tauri, installateurs Windows](https://v2.tauri.app/distribute/windows-installer/)
  et [Microsoft, distribution WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution).

Ce document ne constitue pas un avis juridique ni un GO de diffusion.
