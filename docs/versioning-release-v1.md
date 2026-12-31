# P07-043 — Préparation documentaire de la release V1.0

**État : brouillon non publiable, recommandation bêta interne / NO-GO stable
au 25/12/2026.** Relevé du commit exact `dev`
`21c4afa6225130fa34b628a776efb0c41d436c51` ; conserver les preuves historiques
de la préparation `5dd922892360d66cbf673e3ac6f73b128aed1eeb`.
Les PR #212 et #214 ont intégré les travaux S5–S7, sans publication.
#43 dépend de #42, toujours ouvert ; #44 dépend de #43. Le statut du candidat
n'autorise ni changement des manifests de version ni tag, release ou diffusion.
Le développeur décide du périmètre, de la version et du canal après les preuves.

Source de vérité : [roadmap §§6–8 et 10](07-diskforge.md), [issues GitHub](https://github.com/LylianMichel/DiskForge/issues),
[README](../README.md), [CHANGELOG](../CHANGELOG.md) et
[descripteur provisoire](release-candidate.json).

## Mise à jour du 31/12/2026, 12 h 40 CET — dossier de recette minimale

**NO-GO diffusion en l'état.** Le périmètre décidé est l'analyse, la navigation et la recherche FileForge locales, les copies vérifiées conservant la source sans écrasement, les rapports, l'interface claire/sombre et l'installation. Déplacement réel, écrasement, corbeille, SMB, détection automatique des jeux et modules réseau sont reportés sans activation. Ne pas assimiler ce périmètre à la roadmap complète.

Les PR #714–#716 sont intégrées. [CI 52954899572](https://github.com/LylianMichel/DiskForge/actions/runs/52954899572) 2/2 sur `d630de829398becb1825e12186a6d0b5aae15cc1` : Linux et compilation Windows ARM64, sans nouvel installateur. La clôture de développement de #39, #41–43, #106 et #107 ne valide pas les artefacts destinés à la diffusion. #713 et #623 restent obligatoires ; #44 et #134 restent ouverts.

### Journal de recette à compléter par architecture

Reporter chaque résultat sur un candidat final identifié, sur un environnement Windows de test propre avec des données exclusivement fictives. Les deux colonnes commencent à **non exécuté** pour ce candidat ; ne pas recopier une preuve historique comme résultat actuel. Pour chaque anomalie, indiquer l'étape et la conséquence observable sans collecter de noms, chemins ou contenus personnels.

| Contrôle attendu | x64 | ARM64 |
| --- | --- | --- |
| Identité, provenance, SHA-256 et signature du setup et de son contenu | Non exécuté | Non exécuté |
| Installation standard, WebView2, premier démarrage | Non exécuté | Non exécuté |
| Analyse locale et navigation/recherche dans un dossier fictif choisi | Non exécuté | Non exécuté |
| Copie vérifiée : original conservé, destination correcte, aucun écrasement | Non exécuté | Non exécuté |
| Rapport local, thème clair/sombre et navigation clavier | Non exécuté | Non exécuté |
| Fonctions reportées et lecteur externe non annoncés ni activés sans leur validation | Non exécuté | Non exécuté |
| Redémarrage, persistance, désinstallation/réinstallation et restauration des réglages fictifs | Non exécuté | Non exécuté |
| Mise à jour manuelle officielle sans perte de données/réglages | Non exécuté | Non exécuté |
| Contrôles de droits et confidentialité, audit actuel et dossier de notices/source | Non exécuté | Non exécuté |

Identifiant du commit final : à renseigner. Run de packaging : à renseigner. Identité/empreintes des artefacts : à renseigner. Date et contexte de chaque recette : à renseigner. Résultat indépendant ou déclaration DEV : distinguer explicitement. Les éléments du [dossier des notices](release-notices-checklist.md) doivent être vérifiés sur les fichiers réellement livrés.

Ne pas publier de tag, de release ou de binaire avant les contrôles obligatoires et le GO distinct. Les relevés précédents restent historiques.

## Mise à jour du 31/12/2026 — intégration Atlas et clôtures de développement (historique)

Le périmètre public prévu demeure **DiskForge + FileForge local** ;
SyncForge et HomeCloud sont différés. Version technique 0.1.0 inchangée,
aucun tag ni installateur final approuvé.

| Élément | Preuve vérifiée / limite |
| --- | --- |
| Atlas #699–#710 | Douze PR fusionnées ; CI individuelles 24/24 réussies. |
| Candidat intégré | `dev` `6b6711e470d3cbfac3ea02d427ab366d4e63ff90` ; [CI 52927002843](https://github.com/LylianMichel/DiskForge/actions/runs/52927002843), Linux et ARM64 2/2. Pas de nouveau setup. |
| Recette interne | 172 tests frontend et build ARM64 optimisé sans installateur sur combinaison locale ; 152 tests Rust du premier lot (aucun changement Rust ensuite). Aperçus fictifs, pas une recette native du nouvel artefact. |
| Installation précédente | [#42](https://github.com/LylianMichel/DiskForge/issues/42) : retour développeur favorable sur x64/ARM64 du [run 52797136005](https://github.com/LylianMichel/DiskForge/actions/runs/52797136005). Profil Windows standard propre et restauration après réinstallation confirmés par le développeur le 31/12 ; preuve déclarative. Identité indépendante du payload et dépendance #41 restent ouvertes. |
| FileForge #106 | [Clôture développement](https://github.com/LylianMichel/DiskForge/issues/106) après recette de reprise des onglets, éjection/reconnexion du volume de test et confirmation du message d'indisponibilité et de la réouverture du dossier fictif. |
| Navigation #107 | [Clôture développement](https://github.com/LylianMichel/DiskForge/issues/107) après confirmation des parcours Treemap, doublons, autres résultats, dossier indisponible, clavier et double panneau. |
| #39 | [Clôture au périmètre V1 copie vérifiée](https://github.com/LylianMichel/DiskForge/issues/39) approuvée le 31/12 ; maintien de la source. Le déplacement natif effectif est reporté au [#712](https://github.com/LylianMichel/DiskForge/issues/712), sans activation. Le retour favorable du développeur sur le déplacement n'est pas assimilé à une nouvelle preuve native. |
| #41–44, #623 | Toujours ouverts au relevé. Retour favorable général #41 sans nouvel audit final. La recette #42 du candidat précédent est déclarée réussie, mais la dépendance #41 et le payload demeurent à vérifier. |

**Décision :** documentation de développement actualisée, pas de GO de
diffusion. Pour l'artefact final, vérifier source correspondante,
architecture, identité, notices, recette propre, signature et décision
explicite de release. Ne pas reporter un succès de l'ancien candidat
sur le nouvel exécutable. Les rapports d'issue sont la source de l'état
courant ; les relevés ci-dessous restent historiques.

## Mise à jour du 29/12/2026, 23 h 59 CET — candidat Windows et recette externe partielle

Candidat technique **0.1.0 non signé**, issu de `dev`
`3fa2e5818c61663df60c08f45d4a551ea6c59aa2`.
La [CI générale 52622057363](https://github.com/LylianMichel/DiskForge/actions/runs/52622057363)
est verte ; le [run de packaging 52623949804](https://github.com/LylianMichel/DiskForge/actions/runs/52623949804)
a compilé les deux candidats NSIS et portables. Les deux jobs natifs
[x64](https://github.com/LylianMichel/DiskForge/actions/runs/52623949804/job/162845218168)
et [ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/52623949804/job/162845218685)
ont chacun 494 tests réussis, 0 échec et 17 ignorés. Les contrôles indépendants
de contenu NSIS, le benchmark et le smoke d'installation ont été ignorés
dans ce run manuel. Les exécutables ne sont pas signés.

| Installateur candidat | SHA-256 de l'exécutable calculé au build |
| --- | --- |
| `DiskForge_0.1.0_x64-setup.exe` | `7135CAA99183DAC3E20966078B04EF246362E4F911B6DE27FC92FA389D4F0713` |
| `DiskForge_0.1.0_arm64-setup.exe` | `BD381323C48B8FE1059772DEA851D33D2AD6366A0C46123C3BDF62C09676DCD4` |

### Recette manuelle sur un autre PC Windows x64

| Contrôle | Constat et limite |
| --- | --- |
| Identité du fichier téléchargé | Le développeur a fourni le résultat Windows de `certutil -hashfile` pour l'installateur x64 ; son SHA-256 correspond exactement au build ci-dessus. Cette preuve n'est pas une signature ni une extraction du payload. |
| Démarrage / interface DiskForge | Une photo fournie par le développeur montre l'application ouverte, l'écran Doublons SHA-256 avec données natives et 177 fichiers vérifiés. L'interface signale une vérification partielle et 0 incident affiché ; ne pas assimiler à un scan exhaustif. |
| Recette manuelle Windows | Le développeur indique que tous ses essais ont réussi. Installation, redémarrage, persistance, désinstallation et réinstallation ne disposent pas de résultats individualisés et indépendamment observés ; le caractère propre et standard du profil reste à établir. |
| FileForge local | Le développeur rapporte que le module fonctionne dans DiskForge ; parcours précis et résultats non détaillés. |
| SyncForge | Fonctionnement rapporté par le développeur, sans preuve de transfert authentifié entre deux PC ou LAN privé. La décision de V1 publique locale (#44, #134, #198) maintient SyncForge/HomeCloud hors diffusion V1. |

La photographie et les données de l'autre machine ne sont pas publiées, et
aucun nom, chemin de fichier ni empreinte de données utilisateur n'est reproduit.
Les déclarations du développeur sont distinctes des observations et des
résultats CI. Ces constats fournissent une preuve supplémentaire pour
[#42](https://github.com/LylianMichel/DiskForge/issues/42),
[#132](https://github.com/LylianMichel/DiskForge/issues/132) et
[#86](https://github.com/LylianMichel/DiskForge/issues/86), et alimentent les
préparations #43/#133/#44/#134/#198. Ne clôturer aucun de ces tickets sur la seule
base de cette recette : les critères spécifiques, l'intégrité vérifiée du
payload NSIS (#603), les droits/confidentialité (#41/#131), les licences/notices,
la signature (#623) et les contrôles de diffusion demeurent distincts.
Aucune activation, changement de version, publication stable, recommandation
d'exécution ou contournement des protections n'est autorisé par cette preuve.

## Mise à jour du 29/12/2026 — preuve de développement, pas une release

Sur `dev` `a84bc20136214f50030fe42303d1c44c98ff0e3b`, la [CI
52500732578](https://github.com/LylianMichel/DiskForge/actions/runs/52500732578)
a réussi 2/2. Le job [Linux 162421685579](https://github.com/LylianMichel/DiskForge/actions/runs/52500732578/job/162421685579)
a validé les tests frontend, la garde IPC/confidentialité et les deux tests TCP de reprise #649. Le job [Windows
ARM64 162421685036](https://github.com/LylianMichel/DiskForge/actions/runs/52500732578/job/162421685036)
a validé les tests scanner/natifs, le contrôle ACL de fixture et les 15 tests
FileForge TXT (0 échec, 0 ignoré). La compilation native est sans installateur ;
les recettes NTFS opt-in DFU-011, DFU-037 et #108 sont ignorées. Aucune preuve d'installation
sur compte standard ni de nouveau contrôle d'index des dépendances n'en découle.

| Porte | État au 29/12/2026 |
| --- | --- |
| [#100](https://github.com/LylianMichel/DiskForge/issues/100) | Clos pour le développement après intégration de #650 et [CI 52487032741](https://github.com/LylianMichel/DiskForge/actions/runs/52487032741). Recette graphique isolée : refus secondaire, Non, choix A/B fictifs et absence de choix/sink après rechargement réel pendant le dialogue. Fermeture demandée pendant le dialogue différée ; pas de preuve native Close+Oui en cours de dialogue. |
| [#623](https://github.com/LylianMichel/DiskForge/issues/623) | Ouvert : signature Authenticode réelle, vérification des exécutables finaux et recette positive du lecteur signé/approuvé ; garde TXT fermée jusque-là. Aucun lecteur externe lancé. |
| #106, #162/#163, #351/#355 | Restent ouverts pour leurs propres preuves. #649 a ajouté reprise TLS sur TCP localhost et refus d'un pair étranger ; aucun transfert inter-PC ou accès LAN natif n'est attesté. |
| #39, #41–44, #86, #198 | Restent ouverts ; déplacement réel, audit final, installation propre, décision release et autres critères P0 ne sont pas satisfaits par ces résultats. |

Le relevé JSON du 27/12 dans `release-candidate.json` et les constats ci-dessous
restent historiques. Aucun champ de décision de release, numéro de version,
artefact attesté, tag ou publication n'est modifié par cette mise à jour.

## Mise à jour du 28/12/2026 — licence du code source

Le propriétaire choisit GPL-3.0 (version 3 uniquement) pour ses contributions.
Le texte de licence, les icônes originales et les informations relatives aux
composants tiers sont traités dans [licences et provenance](licensing.md).
Les relevés des 25 et 27/12 ci-dessous sont historiques, notamment le fichier
LICENSE vide au moment de ces relevés. Le choix de licence source ne valide
ni la conformité des dépendances redistribuées ni un installateur final.
Le descripteur JSON conserve ses preuves et portes de release historiques.

## Mise à jour documentaire du 27/12/2026 — pas une décision de release

Base de ce complément : `dev` `5319f834e84bf55f1e1484209cdf8223e7daaa87`. Sa [CI
52179503921](https://github.com/LylianMichel/DiskForge/actions/runs/52179503921)
est en cours au relevé ; ne pas lui attribuer les résultats de l'arbre
précédent `cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6`. Les tableaux et preuves datés
du 25/12 ci-dessous restent historiques, pas des assertions sur un candidat final.

### Vérifications réellement constatées

| Preuve | Résultat et limite |
| --- | --- |
| [CI push 52169958809](https://github.com/LylianMichel/DiskForge/actions/runs/52169958809) sur l'arbre précédent exact cf40fed | Linux et Windows ARM64 2/2. Linux : frontend/domaine, formatage, frontières IPC/confidentialité et fixtures HomeCloud. ARM64 : tests scanner/natifs/HomeCloud, vérification des locks, cargo check et Tauri release sans bundle. Trois recettes NTFS ARM64 dédiées et installation Linux opt-in ignorées. Aucune recette GUI/installateur final. |
| [PR #599](https://github.com/LylianMichel/DiskForge/pull/599) intégrée ; [job 161225007582](https://github.com/LylianMichel/DiskForge/actions/runs/52139544444/job/161225007582) | NSIS ARM64 compilé et provenance/empreintes du build vérifiées ; témoin `P07_042_ARM64_PACKAGE_PROOF_NO_INSTALL`, jeton admin=True. Seulement métadonnées QA ; smoke d'installation ignoré. SHA-256 setup de ce run : `C05457266FB5595ACBF0C6C15DD5BC52C23CEB80F936F2A98E0D7B1123BCAAB6` ; payload attendu dérivé : `DFBAC37B69FCED62EA909B95EDFAA5EB3AD39950465D9630F958069CFDA52616`. Ni extraction du payload ni signature ou installation propre prouvées. |
| [PR #603](https://github.com/LylianMichel/DiskForge/pull/603) et [PR #606](https://github.com/LylianMichel/DiskForge/pull/606) | Brouillons ouverts au relevé ; respectivement extraction statique ARM64 et complément de documentation de setup. Ne pas comptabiliser comme intégrés ; ni installation ni signature réelle. |
| [PR #605](https://github.com/LylianMichel/DiskForge/pull/605) intégrée ; [job ARM64 161348901183](https://github.com/LylianMichel/DiskForge/actions/runs/52178116101/job/161348901183) | Six tests de forme du conteneur PE fictif réussis ; validation structurelle test-only, signature Authenticode réelle et lecteur approuvé absents. #100 reste ouvert. |
| #595/#602 et #591/#598 | Contrats/fixtures durable propriétaire et TLS IP en mémoire ; ni autorité native ni usage inter-PC/LAN effectif. |
| #600/#601 et #604 | Correctifs des fixtures concurrentes et contrat de cycle de vie signataire, test-only ; ne valident pas à eux seuls les fonctionnalités ou la release. |

Lecture seule des manifests sur l'arbre cf40fed : six valeurs applicatives et la
crate interne HomeCloud sont cohérentes à 0.1.0. Le verrou npm contient toujours
174 entrées dépendances avec déclarations de licence (distribution historique
ci-dessous inchangée) ; LICENSE reste vide. Ce constat n'est ni un audit
juridique ni une autorisation de distribution.

### Tickets et décisions à finaliser

Décompte administratif : 138/220 tickets de roadmap clos (62,7 %), 82 ouverts ;
deux tickets CI hors roadmap à distinguer ; 376 PR fusionnées au relevé.
Ce rapprochement est un état GitHub, pas un taux de certification des
fonctions. Les tickets P07 #1–38 et #40 demeurent historiquement clos (39/44) ;
#39, #41, #42, #43, #44 sont ouverts. Ne pas changer leur état dans une PR doc.

| Blocage | À obtenir avant GO |
| --- | --- |
| #39 | Déplacement réel et conservation/contrôle de la source démontrés, ou exclusion décidée explicitement par le développeur ; copie seule n'est pas déplacement. |
| #41 | Audit sécurité et confidentialité complet, permissions Windows compte standard et examen des dépendances/notices ; contrôles automatiques partiels ne suffisent pas. |
| #42 | Installer sans contournement de protections, démarrer, arrêter, réinstaller et désinstaller sur Windows propre standard x64/ARM64 autorisé ; redémarrage, persistance du journal, restauration et supports concernés, pour artefacts finaux exacts et signés selon décision. |
| #43 / #44 | Relecture DEV du README et reproduction des commandes/parcours sur candidat exact, vérifier liens, état de chaque issue, droits/notices, choix explicite de version, canal et distribution. Aucune fusion/tag/release automatique. |
| #86 / #198 | Recette P0/V1.1 et revue finale Ultimate ; conserver limitations et fonctions non validées hors périmètre publié. |
| #100 / #106 / #162 / #163 / #351 / #355 | Lecteur réellement signé et approuvé, lifecycle GUI/disque absent, reprise/autorité et LAN privé réels manquants selon chaque ticket ; aucune activation directe par cette documentation. |

### Contrôle complémentaire du 27/12 à 23 h 20 CET

Au contrôle suivant (27/12, 23 h 20 CET), la CI générale de la PR #603
[52178192530](https://github.com/LylianMichel/DiskForge/actions/runs/52178192530)
a réussi 2/2 ; le job de packaging [161349140833](https://github.com/LylianMichel/DiskForge/actions/runs/52178192545/job/161349140833)
a construit NSIS ARM64 mais a refusé la sortie de 7-Zip pour caractère ou fin
de ligne inattendu. Aucun payload extrait, aucun installateur lancé.

Le README, ce document et le descripteur doivent être relus ensemble.
L'extraction statique #603, même si elle devient verte, prouvera uniquement
les octets visibles du payload ; ce n'est pas une installation ou preuve de
persistance. Maintenir le statut `draft-not-publishable`, version 0.1.0,
pas de tag/publication. #43 dépend de #42 ; aucune clôture sans preuves et
accord du développeur.

## État historique réellement observé (25/12/2026)

| Élément | État vérifié |
| --- | --- |
| #204, livraison V0.4 | Fusion dans main (`57d74451956d5aa176ef2cc7685ddf7b95cd157f`). [CI main](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280) : Linux et compilation/tests Windows ARM64 réussis. |
| #203, transfert | [CI PR](https://github.com/LylianMichel/DiskForge/actions/runs/51442933804) : Linux et Windows ARM64 réussis. [Preuve #29](https://github.com/LylianMichel/DiskForge/issues/29) : copie synthétique 65 octets C: vers D:, empreintes identiques, original préservé, collision suivante refusée, journal publié. Déconnexion simulée seulement. |
| #206, accélération CI | Fusion sur dev (`ec1bdfe11c403812bed986d0e67260b45ab4c1c9`), [CI dev](https://github.com/LylianMichel/DiskForge/actions/runs/51457759604) : deux jobs verts. Mesures de gain encore attendues sur cache chaud. |
| Jeux (#30–34) | #30–34 clos ; #34 : Steam, Epic, comparaison identique et différente, aucun déplacement arbitraire. |
| Tests matériels et installateurs (#35–39) | #35–38 clos pour critères propres ; run #529 ACL/chemins, run historique 51473779895 benchmark, exports/restauration #37 natifs et NSIS x64/ARM64 ; #39 ouvert, déplacement réel et supports physiques non établis. |
| E2E, sécurité, VM propre (#40–42) | #40 clos sur parcours natif synthétique. #41 ouvert (contrôles automatiques et heuristiques, audit final distinct) ; #42 ouvert (PR #532), Windows propre/compte standard/artefact exact à confirmer. |
| Décision #44 | Non prise ; RC/bêta ou V1.0 stable à choisir par le propriétaire. |
| Licence | LICENSE vide au commit exact ; tous droits réservés pour le moment, droits tiers et autorisation diffusion restent à vérifier. |

Les documents d'anciens sprints sont des rapports historiques et peuvent
encore signaler des étapes en attente au moment de leur rédaction. Ne pas les
réécrire comme si le candidat V1.0 avait passé tous ces tests. Conserver les
preuves et ajouter les résultats datés au nouveau candidat.

## Version technique : constat et proposition

Relevé de lecture seule des manifests et locks applicatifs au commit exact ; historique des crates internes conservé :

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

Contrôle historique exécuté en lecture seule sur le commit préparatoire.
Sur le commit exact actuel, les six valeurs applicatives consultées directement
(package.json, package-lock racine et entrée racine, tauri.conf.json,
src-tauri/Cargo.toml, entrée locale diskforge de Cargo.lock) sont 0.1.0.
Aucun fichier de version ou configuration n'a été changé. Si le futur projet utilise un chemin vers package.json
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
| #34 | Aucun déplacement arbitraire de jeu géré par DRM/client ; preuve native et fixture répertoire | Clos, preuves historiques bornées |
| #35–39 | Essais matériels, droits, temps/RAM, rapport/restauration, installateur et limites | #35–38 clos, #39 NO-GO ; supports physiques/déplacement non établis |
| #40 | Parcours doublons puis copie SHA-256 depuis la fenêtre native avec fichier artificiel | Clos, historique #40 |
| #41 | Cas critiques de sécurité/permissions, confidentialité, dépendances et ressources ; aucun blocage masqué | Ouvert ; contrôles automatiques vert, audit/arbitrage à terminer |
| #42 | Installer, démarrer, arrêter, réinstaller et désinstaller sur environnement propre, persistance vérifiée | Ouvert ; anciens smoke CI et PR #532, pas de Windows vierge/compte standard |
| Preuve de version | Identifiant stable, versions synchronisées, mêmes binaires et checksums que le test final | 0.1.0 cohérent, nouveaux artefacts exacts à produire |
| Documentation | README reproductible par une autre personne, limites, captures réelles autorisées, changelog daté, arrêt en cas d'erreur | Actualisé 25/12, vérification par nouvelle personne requise |
| Licence et notices | Choix du propriétaire, notices des composants redistribués vérifiées | Tous droits réservés ; inventaire lock npm, droits tiers/autorisation diffusion non établis |
| #44 | Décision RC/bêta/stable, diffusion explicite et tag éventuel après validation | Non décidée |

Ne pas fermer #44 ou déclarer stable si les preuves manquent. Si une
fonctionnalité est repoussée, l'indiquer explicitement dans le périmètre,
le README et le changelog ; conserver bêta si un défaut bloquant demeure.

### Éléments probants du candidat et décisions de #44

- [CI PR #529 51844649720](https://github.com/LylianMichel/DiskForge/actions/runs/51844649720) Linux job 160283152689 et Windows ARM64 job 160283153064 verts, arbre `5c3c9e4d1feda9d2a5cbec697754d0ed3ef99d8c` identique au merge dev. Tests frontend, scanner (ACL réellement refusée et restaurée : `WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS`), tests natifs et build sans bundle. Node 22.24.0, Rust 1.101.0. Aucun nouveau package x64/ARM64 attesté par ce run. Voir [matrice #39](validation-v0.9.md).
- [Run historique 51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895), commit `f66c9c43b642e3097d40a423f5fb6d0ca84206b8`, six jobs verts ; anciens candidats NSIS, non signés selon dossier de préparation. Résultats `NSIS_SMOKE_PROOF` dans les jobs d'installation 159072811436 (x64) et 159072811396 (ARM64). Les archives et les exécutables sont des objets distincts ; les SHA-256 suivants sont ceux des **installateurs**, pas des ZIP.

| Architecture / artefact historique | SHA-256 installateur | Résultat et réserve |
|---|---|---|
| x64, artefact CI 17722686439 | `FB2CA417A14B9AB8372CA8FD06C6A9715177DD927BD576295B502C521F19483C` | Windows build 26100 ; application installée conforme au hash NSIS attendu (transformation Tauri 2.13.1), fenêtre observée, arrêt gracieux, désinstallation/réinstallation et sentinelles inchangées. |
| ARM64, artefact CI 17721074705 | `76E4A22BE3B40AE82EE90EF58C088751E019A3A8700288E1DE99BA4E3E38F8D1` | Windows build 26200 ; mêmes contrôles et mêmes limites, hash installé distinct du binaire pré-bundle. |

Les deux runners étaient prééquipés, jeton admin même si installation utilisateur courant, sentinelles synthétiques. Ne pas inscrire ces artefacts comme candidats finaux dans le JSON. [PR #532](https://github.com/LylianMichel/DiskForge/pull/532) intégrée dans dev après deux replays du smoke hébergé [51844881239](https://github.com/LylianMichel/DiskForge/actions/runs/51844881239) et [51852592651](https://github.com/LylianMichel/DiskForge/actions/runs/51852592651) x64/ARM64 réussis (installation, lancement, arrêt, désinstallation, réinstallation et sentinelles), pas preuve Windows vierge ou restauration réelle. Une nouvelle preuve est nécessaire par arch sur le commit de la release.

### État P07 (issues GitHub consultées au relevé)

| Tickets P07 | État observé |
|---|---|
| #1–38 | 38 clos selon GitHub (y compris #35 après #529). Les preuves historiques et limites demeurent dans les tickets. |
| #39 | Ouvert : rapport préparé, critère littéral déplacement réel non prouvé ; décision du développeur requise. |
| #40 | Clos : recette doublon/copie historique ARM64 sur 32 octets, source préservée. |
| #41 | Ouvert : contrôles statiques verts, refus fichier verrouillé testé en CI Windows par #533 ([51854661045](https://github.com/LylianMichel/DiskForge/actions/runs/51854661045)) ; pas d’audit exhaustif ni arbitrage humain. |
| #42 | Ouvert : replay hébergé PR #532 ; VM propre/compte standard/artefacts actuels restent non attestés. |
| #43 | Ouvert : documents actualisés ; dépendance #42 et vérification des droits/installation non satisfaites. |
| #44 | Ouvert : demande de décision future, aucune publication. |

39/44 tickets P07 clos au relevé, pas 39/44 critères de V1.0 certifiés. Ce décompte ne porte ni sur les autres suites ni sur tous les tickets Ultimate.

### Définition de terminé (§8) et recommandation à présenter au propriétaire

| Critère roadmap §8 | Conclusion de ce relevé |
|---|---|
| Inventaire, visualisation, doublons, déplacements validés, journal et exports | Partiel : les preuves de copie préservent l'original ; déplacement effectif non démontré. |
| Tous les critères de chaque version validés ou fonctionnalité reportée explicitement exclue | Non : #39 et #41–44 ouverts ; proposition d'exclusion à arbitrer, pas d'exclusion unilatérale. |
| Tests critiques passent, aucune erreur bloquante connue masquée | Partiel : CI exacte verte, contrôle des droits et confidentialité borné ; audit #41 et tests cible manquants. |
| Nouvelle personne installe et reproduit le parcours principal | Non attesté : anciens smoke sous CI prééquipée, pas de VM vierge compte standard ni recette finale par architecture. |
| Données et erreurs traçables ; sources externes et limitations indiquées | Partiel : journal et exports synthétiques éprouvés historiquement/automatiquement, recette persistance/installation exacte et notices de tiers à terminer. |

**Recommandation technique : conserver bêta interne, version actuelle 0.1.0, sans tag ni diffusion.** Le propriétaire doit choisir (1) compléter et valider le déplacement réel sur fixture ou reporter explicitement cette fonctionnalité et réviser le critère de #39, (2) confirmer les tests et plateformes retenus, (3) faire valider #41/#42, (4) autoriser le canal et la version, les droits/avis tiers et la distribution, (5) générer et tester les installateurs exacts, puis décider #44 et autoriser explicitement un éventuel tag/push/publication. Ce document n'est pas une décision du développeur et n'effectue aucune de ces actions.

## Licences des dépendances et ressources : préparation, pas d'avis juridique

À la date du relevé initial (25/12), LICENSE était vide et les droits réservés.
Ce constat est conservé comme preuve historique. La décision GPL-3.0 du 28/12
est documentée dans [licences et provenance](licensing.md). La validation
juridique des éléments tiers et la décision sur les binaires restent séparées.

L'inventaire en lecture seule des **174 entrées dépendances** du package-lock
au commit exact (toutes plateformes, production/développement/options
confondues) a donné cette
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
annoncer la conformité globale du bundle ni un installateur signé sans preuve.
