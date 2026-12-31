# Changelog — DiskForge

Les entrées ci-dessous décrivent les jalons de la roadmap, pas des tags Git,
ni des releases publiées. La version technique du socle reste `0.1.0`.

## Non publié — V1 locale minimale, 31/12/2026 à 12 h 40 CET (0.1.0)

- Décision de périmètre : analyse, navigation et recherche locales, copies vérifiées conservant la source sans écrasement, rapports, thème clair/sombre et installation. Déplacement réel, écrasement, corbeille, SMB, détection automatique des jeux et modules réseau reportés sans activation.
- #714 documentation FileForge ; #715 complément de libellés FR/EN (localisation #673 encore partielle) ; #716 inventaire déclaratif et préparation des notices. Aucune modification du moteur ou des autorisations.
- CI individuelle 6/6 puis [CI intégrée 52954899572](https://github.com/LylianMichel/DiskForge/actions/runs/52954899572) 2/2 sur `dev` `d630de829398becb1825e12186a6d0b5aae15cc1`, sans nouvel installateur.
- #41–43 clos pour le développement ; contrôles finaux regroupés au #713, signature #623 maintenue et décisions #44/#134 ouvertes. Aucun tag, ni preuve du nouvel artefact final, ni GO de diffusion.

## Non publié — relevé de développement du 31/12/2026 (0.1.0, historique)

- Atlas (#699–#710) : douze PR fusionnées, palette claire/sombre neutre
  avec accents de modules, hiérarchie du tableau de bord, densité des
  résultats, Treemap, rapports, inventaire de jeux et historique, contrôles
  de présentation FileForge et messages de simulation. Aucun élargissement
  des fonctionnalités natives ou droits.
- CI individuelles 24/24 réussies ; [CI intégrée 52927002843](https://github.com/LylianMichel/DiskForge/actions/runs/52927002843)
  Linux et Windows ARM64 2/2 sur `dev` `6b6711e470d3cbfac3ea02d427ab366d4e63ff90`.
  La recette interne combinée a également produit 172 tests frontend réussis
  et une compilation ARM64 optimisée sans installateur ; les 152 tests du
  domaine Rust concernaient le premier lot, sans changement Rust ensuite.
  Les aperçus fictifs, la compilation et les tests automatisés ne sont pas
  une recette graphique native du candidat final.
- #106 et #107 : clôtures de développement le 31/12 après confirmation
  déclarative des derniers contrôles du candidat précédent, en complément
  des recettes et PR historiques. Voir les [preuves #106](https://github.com/LylianMichel/DiskForge/issues/106)
  et [preuves #107](https://github.com/LylianMichel/DiskForge/issues/107).
- #39 est clos sur le périmètre V1 locale copie vérifiée, après GO explicite
  du développeur ; le déplacement natif est reporté au #712 avec ses critères
  intacts. Le retour développeur sur le déplacement ne constitue pas une
  preuve indépendante du parcours natif documenté. #41–44 et #623 sont ouverts.
  Pour #42, il confirme le profil propre et la restauration sur le candidat
  précédent. Ces déclarations ne valident pas indépendamment le nouveau
  candidat, l'audit final #41, la signature ou la diffusion.

## Non publié — relevé de développement du 30/12/2026 (0.1.0)

- Périmètre V1 publique locale visé : DiskForge et FileForge, sous réserve
  de recette ; SyncForge/HomeCloud reportés sans activation (#674, #198).
  README français et anglais disponibles. Compilation du candidat et
  publication validée sont des étapes distinctes.
- Présentation : fonds du thème clair adoucis (#675), palette multicolore et
  navigation retravaillées (#679), deux visuels de setup NSIS originaux
  (#680), accès clavier direct au contenu (#682). Les recettes graphiques
  et d'accessibilité natives restent à effectuer.
- Localisation #673 : dictionnaires FR/EN, formats d'affichage, navigation,
  aide, personnalisation, notifications, aperçus fictifs, vues de capacité,
  de fichiers, de cartographie, de jeux et de rapports en lecture seule
  (#681, #683–#692). La langue de l'application principale demeure le
  français : aucun sélecteur global activé, et les parcours natifs non
  traduits ainsi que leurs preuves d'acceptation restent à traiter.
- Preuve exacte : [CI générale 52756926930](https://github.com/LylianMichel/DiskForge/actions/runs/52756926930)
  sur `dev` `a5b537de422f07267ae64c7aeb9948fdfce3258c`, jobs Linux
  [163287627489](https://github.com/LylianMichel/DiskForge/actions/runs/52756926930/job/163287627489)
  et ARM64
  [163287627003](https://github.com/LylianMichel/DiskForge/actions/runs/52756926930/job/163287627003)
  terminés avec succès. Suite frontend, fixtures synthétiques, domaine,
  frontières IPC/confidentialité et compilation Tauri sans installateur.
  Les recettes opt-in NTFS DFU-037, DFU-011, #108 et paquet/installation
  Linux restent ignorées dans ce run. Aucune nouvelle installation ou
  signature constatée.
- La preuve de packaging x64/ARM64 du 29/12 et la recette Windows externe
  partielle de l'ancien candidat sont documentées séparément (#677,
  [relevé de préparation](docs/versioning-release-v1.md)) ; elles ne
  s'appliquent pas à un nouveau binaire. Les portes #39, #41–44, #86,
  #106, #131–134, #198, #623 et #673 restent distinctes. Pas de modification
  du canal, de la version, des critères d'acceptation ou de la décision
  de diffusion.

### Candidats Windows du 30/12/2026 — build uniquement

Le [run manuel 52758002141](https://github.com/LylianMichel/DiskForge/actions/runs/52758002141)
du même commit exact `a5b537de422f07267ae64c7aeb9948fdfce3258c` a construit
les installateurs NSIS et candidats portables. Les jobs
[x64 163291263296](https://github.com/LylianMichel/DiskForge/actions/runs/52758002141/job/163291263296)
et [ARM64 163291263598](https://github.com/LylianMichel/DiskForge/actions/runs/52758002141/job/163291263598)
totalisent chacun, sur les 28 lignes de synthèse Rust : **494 réussites, 0 échec, 17 ignorés**.
Les empreintes des fichiers ci-dessous sont celles calculées au build ;
elles sont distinctes de celles des archives ZIP des artefacts CI.

| Artefact candidat | Fichier EXE et SHA-256 calculé |
| --- | --- |
| `diskforge-windows-x64-installer-candidate` | `DiskForge_0.1.0_x64-setup.exe` — `3FE47F6CCF3778C1A6FD1E6781F42ABDA14C6C333B4E3BD634F81FA5B0282D47` |
| `diskforge-windows-arm64-installer-candidate` | `DiskForge_0.1.0_arm64-setup.exe` — `EB49E139D41944D23BC4DF9C55DDF8EAACF37ED99C93BCF994799DD68A5910EC` |
| `diskforge-windows-x64-portable-candidate` | `diskforge.exe` — `3D1F5B8A8C83CDE7D9653A3FF2D9D059E8B03F363D98A2AA5704F88872C421FB` |
| `diskforge-windows-arm64-portable-candidate` | `diskforge.exe` — `15B7C6A565DF9FD5C9B1DF5F3BA6CB0FD5786B9311BEB53A12C2A99EF7291C68` |

Les portables sont les binaires bruts correspondants, pas des installateurs.
Les archives CI sont repérées séparément par leurs propres empreintes ZIP.
Le workflow classe les candidats comme non signés ; le contrôle de contenu
NSIS indépendant, les mesures scanner et la recette d'installation ont été
ignorés. Ni extraction réelle, ni installation propre, ni lancement ou
recette visuelle de l'assistant NSIS n'ont été constatés. Aucune publication de release,
recommandation d'exécution ou GO de diffusion : #42, #132, #623 et #678
conservent leurs critères de preuve. Les observations du 29/12 portent sur
un autre binaire.

## Non publié — preuves de développement du 29/12/2026 (0.1.0)

- #650 : invalidation du propriétaire FileForge TXT au début d'une navigation
  native. Le ticket #100 est clos pour le développement : 15/15 tests ciblés,
  recette Windows isolée avec refus secondaire, réponse Non, sélections A/B
  fictives et refus après rechargement réel pendant le dialogue. La demande de
  fermeture pendant ce dialogue a été différée ; l'interruption immédiate par
  fermeture n'a pas été observée et n'est pas déclarée réussie. La garde de
  production reste fermée ; aucun lecteur externe lancé. Signature et recette
  positive du lecteur de confiance : #623, ouvert.
- #649 : preuve de reprise sur sockets TCP localhost, avec préfixe et suffixe
  vérifiés et refus de l'empreinte d'un pair TLS étranger. Pas de transfert
  entre appareils ni de preuve d'activation de l'autorité native ; #162 reste ouvert.
- CI exacte de dev `a84bc20136214f50030fe42303d1c44c98ff0e3b` : [run
  52500732578](https://github.com/LylianMichel/DiskForge/actions/runs/52500732578)
  Linux/Windows ARM64 2/2 ; compilation sans installateur. Le candidat demeure
  non publiable. #39, #41–44, #86, #106, #162/#163 et #351/#355 restent ouverts.

## Non publié — transition de licence du 28/12/2026 (0.1.0)

- Choix GPL-3.0-only pour les contributions propres à DiskForge ; texte complet
  et provenance des composants tiers documentés dans `docs/licensing.md`.
- Logo original DiskForge (SVG source) et 16 déclinaisons de packaging en
  remplacement des icônes de template Tauri. Aucune modification du packaging
  ni des fonctionnalités ; aucun lancement, tag ou binaire publié.
- Inventaire de licences encore partiel. La signature Authenticode et les
  validations de release restent ouvertes (#41–44, #100).

## Non publié — relevé documentaire du 27/12/2026 (0.1.0)

Base `dev` `5319f834e84bf55f1e1484209cdf8223e7daaa87` ; [CI
52179503921](https://github.com/LylianMichel/DiskForge/actions/runs/52179503921)
en cours au relevé. Sur l'arbre précédent `cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6`, [CI
52169958809](https://github.com/LylianMichel/DiskForge/actions/runs/52169958809)
Linux/Windows ARM64 2/2 : tests et compilation sans bundle, pas d'installation
propre ni de lancement en production. La preuve du 25/12 reste historique.

- #595 : ancrage propriétaire durable testé en fixture multiprocessus (#162) ;
  #602 : contrat de coordination propriétaire (#162/#163), sans autorité ni
  transfert natifs approuvés. #600/#601 : fiabilisation des fixtures concurrentes
  de publication/cache, pas de changement métier. #162/#163/#86 restent ouverts.
- #591/#598 : politique LAN privée dormante et identité TLS IP en duplex mémoire ;
  ni écoute LAN, ni communication entre deux PC. #351/#355 restent ouverts.
- #604 : cycle de vie du signataire en fixture uniquement ; #605 intégrée,
  [CI PR ARM64 161348901183](https://github.com/LylianMichel/DiskForge/actions/runs/52178116101/job/161348901183)
  six tests de structure PE fictive réussis. Aucun lecteur signé, pin
  indépendant ou ouverture autorisée, #100 reste ouvert.
- #599 : packaging NSIS ARM64 sur runner hébergé (jeton admin), sans installation,
  lancement ou extraction réelle du payload. #603 (extraction statique) reste
  ouverte au relevé ; le contrôle suivant a réussi les tests généraux 2/2
  mais refusé la sortie 7-Zip avant l'extraction (run 52178192545).
  #42 reste ouvert ; #43 est une préparation documentaire
  et #44 une décision future.
- Décompte administratif au relevé : 138/220 tickets de roadmap clos (62,7 %),
  82 ouverts ; deux tickets CI hors roadmap distincts et 376 PR fusionnées.
  Ni ces chiffres ni les résultats de fixtures ne valent certification de
  la release. #39/#41–44/#86/#198 restent ouverts.

Version technique inchangée, droits réservés pour le moment, LICENSE vide.
Pas d'installateur final, licence libre, tag ou publication approuvés.

## Non publié — candidat de validation P07 (0.1.0), état au 25/12/2026

- S5 / V0.5 Jeux : détection locale limitée aux manifestes Steam/Epic choisis,
  politique d'aide officielle, distinction conservatrice dossier/application,
  comparaison de dossiers en lecture seule. #30–34 intégrés et clos après preuves historiques de quatre scénarios
  natifs. Pas de migration arbitraire. Aucun déplacement autonome.
- S6 / Livraison : fixtures de supports, droits et chemins, benchmark scanner,
  export minimal JSON/CSV et restauration d'une sauvegarde vérifiée dans un
  dossier vide ; packaging NSIS x64/ARM64 non signé. #35–38 clos pour leurs critères propres ; CI #529 vérifie permissions ACL
  Windows sur fixture, chemins longs et cas d'erreur. Le run historique
  51473779895 fournit benchmark et smoke NSIS x64/ARM64 hébergés, pas de test
  sur Windows vierge/compte standard ni sur les installateurs actuels.
  #39 demeure NO-GO : rapport/copie ne sont pas preuve d'un déplacement.
- S7 / Validation finale : scénarios E2E, refus et audit de confidentialité,
  prévol/installation propre, documentation et grille GO/NO-GO. #40 clos (parcours doublon/copie natif historique).
  #41–44 ouverts au relevé. PR #532 intégrée, deux smoke NSIS x64/ARM64 verts (runs 51844881239 et 51852592651),
  sans assertion de validation d'installation propre. Modules Ultimate
  candidats OFF ; aucun tag ni release.

Tous droits réservés pour le moment, LICENSE vide ; aucun tag, diffusion
stable ou signature n'est déduit de cette préparation. Version technique
inchangée à 0.1.0. Voir [état de préparation](docs/versioning-release-v1.md).

## Socle V0.4 — transfert vérifié

- Sélection native d'un fichier et d'un sous-dossier NTFS local Windows,
  précontrôles espace/collision, copie par blocs et progression.
- Vérification indépendante taille et SHA-256, conservation de la source,
  publication par handle sans remplacement, journal SQLite.
- Test de publication Windows corrigé après un échec WinError 17 (#201,
  correctif #202). Tests automatisés Linux et Windows ARM64 verts sur
  #203, dev et la PR de livraison #204.
- Test manuel Windows ARM64 : copie native d'un fichier synthétique de
  65 octets C: vers D:, empreintes source/cible identiques et collision
  refusée sans modification des deux fichiers. Déconnexion **simulée**
  uniquement, jamais débranchement physique.
- Limites : copie d'un fichier ordinaire, NTFS local, non d'une installation
  ou d'un dossier complet, pas de suppression, écrasement, reprise automatique,
  copie d'ACL ou flux NTFS secondaires. Aucun installateur final attesté.
- [Preuve du ticket #29](https://github.com/LylianMichel/DiskForge/issues/29),
  [livraison #204](https://github.com/LylianMichel/DiskForge/pull/204) et
  [CI main](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280).

## Socle V0.3 — doublons

- Préfiltrage par taille, lecture SHA-256 en streaming uniquement des candidats.
- Présentation paginée des groupes et chemins, choix de conservation par groupe.
- Lecture seule, aucune suppression automatique ou action de déplacement
  induite par une sélection. [Rapport V0.3](docs/verification-v0.3.md).

## Socle V0.2 — visualisation et cache

- Agrégats dossier/type, treemap, gros fichiers, recherche extension/date.
- Cache scan local, ancienneté, rechargement et rafraîchissement.
  [Rapport V0.2](docs/verification-v0.2.md).

## Socle V0.1 — scanner

- Volumes, scan de dossier choisi par sélection native, annulation, refus de
  liens/droits et résultats partiels explicites.
- Tailles logiques et allocations lorsqu'elles sont mesurables ;
  tailles inconnues distinguées. [Rapport V0.1](docs/verification-v0.1.md).

## Maintenance de la CI (non publié)

- PR #206 intégrée sur dev : cache npm et cache Rust séparés selon
  architecture, toolchain et lockfiles ; aucune suppression de contrôle
  obligatoire. [CI dev avec cache intégré](https://github.com/LylianMichel/DiskForge/actions/runs/51457759604)
  verte au moment de la préparation. Gain à mesurer sur cache chaud ;
  aucune économie de temps garantie.
