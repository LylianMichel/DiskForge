# DFU-004 (#79) — Rapport de référence : stabiliser DiskForge V1.0

**Brouillon de validation : PAS DE GO STABLE.** Le rapport distingue le
socle déjà livré, la préparation des sprints 5–7, les preuves cloud désormais observées
du candidat **intégré** et les validations humaines restantes. Il n'est ni un tag, ni une release,
ni une décision de publication. Sprint 8, V1.1 — Socle Ultimate ; le
ticket #79 dépend de #78 (périmètre/design) et de P07-044 (#44).

Relevé de GitHub et des preuves de test du 24/12/2026 vers 01 h 05
(Europe/Paris), puis actualisation via l’API GitHub après le run final de #212. Le PC et le HDD du développeur n'ont pas été consultés ou
modifiés pour ce rapport. Aucun document utilisateur, base personnelle,
bibliothèque de jeux ou chemin privé n'est inclus.

## 1. Références et état réel du dépôt

Le plan `32-diskforge-ultimate.md` du 23/12/2026, sections 2–3 et DFU-004,
impose de stabiliser P07 avant V1.1. Les 44 issues P07 sont conservées.
Contrôle GitHub au moment du relevé : **29/44 fermées (#1–29), 15 ouvertes
(#30–44)**. Une branche préparée ou une PR verte n'équivaut pas à la
fermeture du ticket, en particulier les portes manuelles.

| Référence distante | SHA à la date du relevé | État observé |
|---|---|---|
| `main` | `57d74451956d5aa176ef2cc7685ddf7b95cd157f` | Livraison V0.4, PR #204 fusionnée ; CI verte |
| `dev` | `5dd922892360d66cbf673e3ac6f73b128aed1eeb` | P07-030 à 033 intégrés ; S5, preuves manuelles en attente |
| PR #211 / P07-034 | `6bbb09da70629112340d16fde42f8786903b2950` | Brouillon ouvert, CI verte ; validation développeur non consignée |
| Candidat cloud intégré S5–S7 / [PR #212](https://github.com/LylianMichel/DiskForge/pull/212) | `0a12c73106d57e2f24c681d149afa36fe0db3a27` | 8/8 jobs cloud réussis ; PR ouverte en brouillon non fusionnée ; GO humain en attente |
| Version technique | `0.1.0` au socle et document de version #43 | Ne pas relabeliser sans décision |
| Version publique | `1.0.0-rc.1` proposée dans #43 (document seulement) | Version/GO/artefacts/signature non approuvés ; aucune affirmation de release stable |

La branche de validation cloud doit être identifiée par son SHA exact
et ses résultats observés, pas uniquement par une branche en mouvement.
Avant toute publication, revérifier refs, issues, résultats CI et version
dans le manifeste réel ; le présent relevé est daté et ne remplace pas
un contrôle final. Aucun nouveau tag ni version publique n'a été créé
par cette préparation.

## 2. Socle validé avant S5 — preuve distincte

- PR [#204 dev→main](https://github.com/LylianMichel/DiskForge/pull/204)
  fusionnée ; [CI push main 51457654280](https://github.com/LylianMichel/DiskForge/actions/runs/51457654280)
  Linux et compilation Tauri Windows ARM64 : jobs réussis. P07-025 à 029
  réellement clôturés avec preuves.
- [Issue #29](https://github.com/LylianMichel/DiskForge/issues/29) :
  copie réelle d'une fixture artificielle C→C puis C→D sous Windows ARM64
  validée par le développeur le 23/12, 65 octets identiques SHA-256 sur
  C→D, sources intactes, journal publié. Nouvelle tentative : collision
  refusée, empreintes inchangées. Ce test prouve le transfert V0.4,
  pas le candidat V1.0 ultérieur.
- [CI PR #203](https://github.com/LylianMichel/DiskForge/actions/runs/51442933804)
  et [CI dev 51445224454](https://github.com/LylianMichel/DiskForge/actions/runs/51445224454) :
  Linux/ARM64 vertes ; pannes de destination injectées par tests et source
  préservée. Aucun débranchement physique.
- Limites du périmètre : un fichier ordinaire sur volume local NTFS,
  sous-dossier sélectionné, pas d'écrasement, ACL/ADS non copiés, pas de
  reprise automatique ni suppression source. Ces limites restent visibles
  tant qu'une implémentation ultérieure n'est pas prouvée.
- #206 optimise les caches npm/Rust de CI sans supprimer les tests ; ce
  temps de compilation ne mesure pas les performances de l'application.

## 3. Sprint 5 — état intégré et contrôles automatisés constatés

| Ticket | PR / head | Run vérifié | Preuve et limite |
|---|---|---|---|
| #30 | [#207](https://github.com/LylianMichel/DiskForge/pull/207), `babeb375` | [51461398874](https://github.com/LylianMichel/DiskForge/actions/runs/51461398874) | Fusionnée ; Linux et Windows ARM64 verts, fixture vraie de sélection Windows après correction du chemin court. Manifestes Steam/Epic en lecture seule ; autres clients non pris en charge. |
| #31 | [#208](https://github.com/LylianMichel/DiskForge/pull/208), `2faf6b67` | [51462695492](https://github.com/LylianMichel/DiskForge/actions/runs/51462695492) | Fusionnée ; politique d'assistance client et refus si droits/protections inconnus, aucune migration automatique. |
| #32 | [#209](https://github.com/LylianMichel/DiskForge/pull/209), `9be62459` | [51463963558](https://github.com/LylianMichel/DiskForge/actions/runs/51463963558) | Fusionnée ; classification conservatrice, types absents/incohérents traités comme inconnu. Préparation locale : 54 Rust natif et 8 DOM, build/fmt verts. |
| #33 | [#210](https://github.com/LylianMichel/DiskForge/pull/210), `19b2a9ac` | [51466562257](https://github.com/LylianMichel/DiskForge/actions/runs/51466562257) | Fusionnée ; contrôle de deux arbres en lecture seule, chemins/tailles/SHA-256/dossiers vides, fail-closed sur divergence/lien/racine/ambiguïté. |
| #34 | [#211](https://github.com/LylianMichel/DiskForge/pull/211), `6bbb09da` | [51467999171](https://github.com/LylianMichel/DiskForge/actions/runs/51467999171) | CI Linux et Windows ARM64 terminée avec succès ; PR brouillon, scénario manuel et décision développeur à consigner. |

La CI des cinq PR a été relue pour les **deux jobs** (Linux et Windows
ARM64), chacun terminé avec succès. Détail documenté dans
`docs/verification-v0.5.md` (branche #34) pour le run intégré #210 :
100 tests Rust Linux (65 natifs, 20 scanner, 13 domaine, 2 exercice),
9 frontend, build et formatage ; Windows ARM64 63 natifs + 18 scanner,
Tauri/PE/SHA-256 réussis. Les tests Windows CI valident les services sur
fixtures, pas les installations personnelles.

Les maquettes Jeux ont été reprises en conservant la DA. Aucune saisie
arbitraire de chemin IPC, ouverture d'URL ou commande de migration depuis
une donnée de maquette. La taille de manifeste n'est pas une mesure
vérifiée du disque ; présence et protection restent inconnues si non
prouvées. Le développeur doit observer le parcours natif sur fixtures
avant clôture #34 : détecter, lire provenance/refus, comparer deux arbres
artificiels, constater divergence et absence de modification source.
Pas de déplacement de véritable jeu.

## 4. Sprint 6 — preuves de préparation, régression intégrée à refaire

Ces branches sont distinctes et ne sont **pas** réputées fusionnées à la
date du relevé. Les résultats locaux proviennent des versions préparées
et ne peuvent pas être additionnés comme un test global de V1.0.

| Ticket | Branche / commit | Preuve observée | Ce qui reste à faire |
|---|---|---|---|
| #35 | `test/P07-035-supports-permissions-chemins` / `4d5a56ddebb7ac9c4b8c199975dda006749b00e7` | 2 nouveaux tests Linux + 12 scanner existants réussis ; chemin Unicode >260, racine absente, refus réel POSIX mode 000 reproduit. Fixture PS7 synthétique préparée. | CI Windows intégrée, exécution script, ACL et matrice SSD/HDD/USB autorisés. |
| #36 | `test/P07-036-benchmark` / `d4acb217a768b0cd917890da7a90bb37c406a7a0` | Build release Linux, cross-check ARM64 Windows sans édition de liens, 6 scans complets, cas partiel et deux refus. Mesures détaillées ci-dessous. | Rejouer au candidat final, mesures Windows x64/ARM64 et matériel réel ; pas de seuil arbitraire. |
| #37 | `feat/P07-037-rapports-restauration` / `fc951cc4eefc5987c502e85b6266c37552bd4412` | Préparation : 34 tests Rust, cross-check types ARM64, build frontend et scénario DOM réels avec IPC injecté réussis. | Câblage final après les autres tickets, CI Windows et essais natifs sur source/cible artificielles. |
| #38 | `ci/package-P07-038-installateur` / `1937fc9a87556fc73e9eae14b134636eff553579` | Packaging initial sur socle V0.4, deux jobs NSIS x64/ARM64 verts au run `51458868772`. | Rebuild candidat intégré, relire SHA-256 et fiche de provenance ; installer/désinstaller/tester sur environnement autorisé propre. |
| #39 | `docs/P07-039-validation-v0.9` / `7bf9b008121b7fcefdea2d50451aefc228e3d407` | Matrice de validation préparée ; résultats en attente. | Rapport et copie vérifiés, aucune suppression système, décision explicite. |

### Mesures #36 déjà obtenues (Linux cloud uniquement)

`docs/benchmark-scan-v0.9.md`, test du 24/12 sur Linux x86_64, Rust
1.100.1, mode release verrouillé, 9 CPU logiques visibles, système de
fichiers signalé ext2/ext3 (type physique inconnu), charge concurrente.
Les fichiers sont artificiels ; création et compilation exclues du temps
de scan. Le pic mémoire est le processus benchmark, pas toute la WebView.

| Workload | Répétitions | Temps scan médian | Temps agrégats médian | Pic résident médian |
|---|---:|---:|---:|---:|
| 1 000 fichiers / 10 sous-dossiers / 256 000 o | 3/3 complets | 88,336 ms | 62,277 ms | 1 708 032 o |
| 25 000 fichiers / 250 sous-dossiers / 6 400 000 o | 3/3 complets | 1 214,950 ms | 1 497,508 ms | 9 342 976 o (~8,91 Mio) |
| Limite 100 entrées sur grande fixture | 1 cas partiel conforme | 0,538 ms | 0,208 ms | 1 347 584 o |

Cas partiel : 99 fichiers, un dossier, 25 344 octets observés,
`complete=false`, une issue EntryLimit et total logique inconnu.
Préparation 0 et dossier non-fixture refusés. Ces chiffres ne prédisent
ni performances SSD/HDD/USB physiques ni RAM Windows/Tauri. Le candidat
cloud doit fournir ses propres mesures fraîches, et une mesure
matérielle éventuelle doit être séparée.

### Packaging initial #38

[Run 51458868772](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772),
commit testé `da318ddf0230a4404f04f9e268a67ec29501ce3e` ; le head actuel
de la branche diffère d'une mise à jour documentaire unique. Jobs NSIS
Windows ARM64/x64 terminés avec succès, artefacts candidats non signés :

| Artefact initial | Taille archive | Digest SHA-256 de l'archive GitHub |
|---|---:|---|
| [ARM64, ID 17716372524](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772/artifacts/17716372524) | 2 219 280 o | `99dbd8e0ed9921cc65f377b669418cbc2d39f2d015018183a1fda97d759d7c38` |
| [x64, ID 17714873947](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772/artifacts/17714873947) | 2 570 441 o | `7f99a1bfb1d99f83b41b564e975cf7e3b7a35d1edd7f0f4c73dc7461ba0549b8` |

Digest issu des métadonnées Actions de l'archive, **pas** empreinte
individuelle de l'installateur, ni vérification indépendante des fichiers
ici. La CI #38 produit la fiche de provenance et les checksums individuels ;
les retrouver au run final. Le succès de la compilation signifie seulement
un package généré, pas une installation ou signature validée.

### Rapport/restauration #37 : limites à conserver

Le journal décrit des copies historiques ; une ligne publiée ne prouve
pas l'état actuel du fichier. Export JSON/CSV limité aux champs versionnés,
ID, tailles, dates/statuts ; pas de chemins, noms, contenus, erreurs brutes
ou empreintes personnelles. Taille/date peuvent rester sensibles,
aucun envoi réseau. La restauration est une **nouvelle copie** vers dossier
NTFS vide et choisi nativement, d'une sauvegarde explicitement sélectionnée
et revalidée par SHA-256 historique, bornée à 1 Gio. Aucun import de rapport
comme commande, écrasement, suppression, retour automatique au chemin
historique ni modification de données personnelles. Le candidat doit
prouver ces gardes par les tests du commit final, pas par l'interface.

## 5. Sprint 7 — préparation et condition de publication

| Ticket | Branche / commit | Preuve observée | Limite |
|---|---|---|---|
| #40 | `test/P07-040-parcours-final` / `37542718ba3e760bdd0f32ab1ac55b193dea05c1` | Rust 1/1 : doublons, vérification et conservation, et React DOM 1/1 à IPC injecté sur socle V0.4. | Rejouer services Windows et parcours dans l'app installée du candidat, pas seulement JSDOM. |
| #41 | `test/P07-041-frontieres-confidentialite` / `0081de1fd7ba08701d3fc8a64b852c042c034803` | Rust 3/3 et garde statique réussis sur socle V0.4. | Relire nouvelles commandes #30–37, redaction/export/restauration, audit dépendances actuel et limites. Pas d'audit historique des secrets exhaustif. |
| #42 | `docs/P07-042-installation-propre` / `5360f460ed002d9aec6135c08cbb95cc11018f00` | Prévol PE/OLE et SHA-256 vérifié sur fixtures synthétiques, plan VM. | Tester install/launch/stop/uninstall/réinstall sur candidat réel x64 et ARM64, comportement WebView2 et journal. |
| #43 | `docs/P07-043-release-docs` / `3cf0660ad67d6f6c460131b675b493ded7eb6d85` | README, CHANGELOG, versioning et `release-candidate.json` préparés, version technique 0.1.0 et proposition 1.0.0-rc.1. | Renseigner SHA/run/artefacts/version validés et limitations, aucun changement de version sans décision. |
| #44 | `docs/P07-044-decision-release` / `e470afcff7712e3dd3f886f2dcd8255f4a033bae` | Grille GO/NO-GO préparée. | Décision développeur explicite, licence, signature/absence de signature, validation finale. Pas de tag. |

Les preuves #40–42 portaient sur l'ancienne base et les futures procédures,
pas encore une installation propre finale. Les branches #43/#44 n'attribuent
aucune version publique approuvée. Le dépôt public seul n'est pas une
autorisation de distribution ; la licence et le texte de release sont des
décisions à part.

## 6. Candidat cloud S5–S7 — résultats réels, GO humain distinct

La [PR #212](https://github.com/LylianMichel/DiskForge/pull/212) ouverte en
brouillon, non fusionnée, documente le head candidat
`0a12c73106d57e2f24c681d149afa36fe0db3a27`, sur la base dev
`5dd922892360d66cbf673e3ac6f73b128aed1eeb` et les 11 heads #34–44.
Merge synthétique du run : `f66c9c43b642e3097d40a423f5fb6d0ca84206b8`.
Les deux runs et leurs huit conclusions success ont été relus dans
GitHub Actions ; les détails des tests, mesures et SHA de fichiers
proviennent du rapport de preuves de #212 (ne pas les attribuer à
une nouvelle exécution locale de #79).

| Preuve au SHA exact | Résultat observé |
|---|---|
| [Vérifications DiskForge 51473779891](https://github.com/LylianMichel/DiskForge/actions/runs/51473779891) | 2/2 jobs réussis : Linux 111 tests Rust portables, 11/11 scénarios frontend, build/garde-fous ; Windows ARM64 compile Tauri et lockfiles, 20 scanner et 76 natifs (73 unitaires, parcours et 2 frontières). |
| [Installateurs Windows / QA 51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895) | 6/6 jobs réussis : NSIS, benchmark et smoke installation pour x64 et ARM64. Suites Rust Windows rejouées sur les deux architectures. |
| #35 | Fixture PS7 de chemin long, 17 octets, trois empreintes intactes et tests scanner réussis. Pas de matrice physique SSD/HDD/USB. |
| #36 | Benchmark 1 000/25 000 fichiers de 256 octets, trois répétitions, cas limité à 100 entrées incomplet signalé ; voir tableau ci-dessous. |
| #37 | Suite rapports ciblée 9/9, déjà comptée dans les suites, export/restauration, collisions tardives et refus de liens symboliques réels sur partiel/cible. |
| #40 et #41 | Parcours DOM à IPC injecté, garde-fous statiques et tests natifs rejoués ; pas un parcours graphique complet sur machine propriétaire. |
| #42 | Jobs installation ARM64 et x64 : provenance du même run, payload SHA indépendant et PE attendu, installation currentUser, fenêtre principale observée/fermeture gracieuse, désinstallation et registre supprimés, réinstallation/désinstallation finale, sentinelles synthétiques conservées. |
| Anomalies corrigées | Entrée traversante littérale conservée dans la fixture Windows ; référence SHA du payload NSIS dérivée indépendamment du build selon Tauri CLI 2.13.1 (marqueur unique, certificat vide). Ne pas apprendre la référence attendue du programme installé. |

Jobs smoke : [ARM64 159072811396](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/job/159072811396)
et [x64 159072811436](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/job/159072811436).

| Architecture | SHA-256 build brut (binaire) | SHA-256 payload NSIS installé attendu et observé |
|---|---|---|
| ARM64 | `0D677E70F39F4D5658F044D698362C73ED8075E664CAE978E291E4344BBC5B02` | `7147E5285A53D891CEEF0725AD4E3A7662B53AF1DC84862887C728D07B04E8AB` |
| x64 | `631645FE68D0AB4BEC666AE53F99F944F893652087027FC61974B5671BD1D260` | `DAD77D4D8D1C93369B25EDEFDA4D450B2A443E978375C30BE45E71A6055183AE` |

Les artefacts suivants sont présents et non expirés lors du relevé
(expiration annoncée le 31/12/2026). Les SHA des setup.exe extraits,
distincts du digest de l'archive GitHub, sont repris de #212.

| Architecture | Setup candidat non signé | SHA-256 setup.exe | Preuves |
|---|---|---|---|
| ARM64 | [17721074705](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17721074705) | `76E4A22BE3B40AE82EE90EF58C088751E019A3A8700288E1DE99BA4E3E38F8D1` | [smoke JSON](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17723450250), [benchmark](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17721258193) |
| x64 | [17722686439](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17722686439) | `FB2CA417A14B9AB8372CA8FD06C6A9715177DD927BD576295B502C521F19483C` | [smoke JSON](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17721279619), [benchmark](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895/artifacts/17722576370) |

Digests d'archives GitHub Actions relus par API :
ARM64 `bec96cc9a316ce1ce04e5488136d5c15fc79bb1f0309110b01720f940ae223af`,
x64 `ab4e22747546b5fb35bd6c53f214ebe3c084bc9dbec058f88815418cd1866c9b`.
Aucune GitHub Release ni signature n'a été créée.

| Runner | Scan 1 000 fichiers | Scan 25 000 | Agrégats 25 000 | Pic résident 25 000 |
|---|---:|---:|---:|---:|
| x64 | 24,2–47,8 ms | 585,7–622,1 ms | 379,0–407,8 ms | 11,43 Mio |
| ARM64 | 32,8–35,2 ms | 779,4–816,4 ms | 298,6–307,5 ms | 12,88 Mio |

Ces mesures sont des fixtures scanner/agrégats sur runners, matériel
et cache inconnus, pas des performances SSD/HDD/USB physiques, de
transfert ou de l'interface. Elles complètent, sans les confondre, les
mesures Linux des branches préparatoires.

**Limites restantes :** runners Windows éphémères prééquipés et comptes
avec jeton admin. Une fenêtre principale observée est une preuve de
lancement/fermeture, non de parcours graphique détaillé. Une installation
currentUser réussie n'est pas une VM propre ou un compte réellement
standard. Les sentinelles ne prouvent pas à elles seules la persistance du
journal réel. Les essais physiques, comptes standard, ACL interactives,
jeux réellement installés, installation propre et validations humaines
restent ouverts. Les installateurs sont non signés : ne pas contourner
SmartScreen ni politique de sécurité. Aucun PC/HDD utilisateur n'a été
utilisé. Ne pas fermer #34–44 ni #79, ni fusionner #212 sur la seule base
de cette preuve cloud.

## 7. Contrôles finaux à l'autorisation du développeur

Exécuter sur **app native** du candidat exact, uniquement dans fixtures
neuves et environnement explicitement autorisé. Le PC/HDD est hors
périmètre de cette préparation. Aucun déplacement de données personnelles,
aucune élévation permanente, aucune inspection de jeu installé, aucune
suppression de fichier système ou déconnexion physique.

1. Rejouer #34 : manifestes Steam/Epic artificielles, erreurs et
   inconnus, absence de guide autonome, contrôle des deux dossiers
   synthétiques par hashes et divergences.
2. Rejouer #35 : SSD/HDD/USB réellement identifiés et autorisés si
   disponibles, ACL NTFS restaurée et chemins longs Unicode. Ne pas
   attribuer un type physique d'après une simple lettre ou un runner.
3. Rejouer #36 et consigner temps/RAM avec environnement et limites,
   indépendamment du temps de compilation.
4. Rejouer #37 : export versionné et redaction, annulation/refus de
   collision, sauvegarde altérée refusée, restauration uniquement vers
   cible vide, hashes source/sauvegarde/copie identiques.
5. Parcours #40 : 2 doublons exacts + fichier de même taille différent,
   décision sans suppression, copie séparée, annulation avant
   confirmation, collision et journal après redémarrage. #41 : entrées
   invalides, permissions, liens, pannes simulées, contrôle de secrets,
   nouvelles commandes IPC. Un audit non exécuté/indisponible reste inconnu.
6. Installer sur VM/cible Windows propre et autorisée par architecture
   (x64/ARM64), relever compte standard, WebView2, version, SHA,
   app démarre/ferme hors Vite, état persistant, désinstalle sans effacer
   fichiers utilisateurs puis réinstalle. Si une architecture n'a pas
   été exécutée, annoncer explicitement cette limitation.
7. Répondre aux décisions #43/#44 : version, licence, distribution,
   signature réellement vérifiée ou non signée, notes de limitations,
   anomalies critique/bloquante et tag/release seulement si autorisé.

### Sauvegarde avant V1.1 — preuve non acquise

Le plan DFU-004 demande de sauvegarder et mesurer le socle. À partir du
candidat intégré, préparer une **base de fixture** SQLite et configuration
de test neuves : consigner version du schéma, empreinte de la copie,
inventaire sans chemins privés, relecture après réouverture et restauration
sur copie séparée, état intact si erreur. Ne jamais copier ou lire la base
app-local personnelle pour fabriquer une preuve cloud. La sauvegarde
réelle de l'utilisateur et toute migration V1.1 exigent autorisation
distincte, destination approuvée, preuve d'intégrité et test rollback
(DFU-009). Ne pas confondre un export de rapport avec une sauvegarde de
base ou de fichier. État de cette étape : à vérifier.

## 8. Décision finale et sortie de #79

| Condition | Statut |
|---|---|
| #78 : périmètre/design V1–V3 approuvés et maquettes nouvelles acceptées | En attente |
| P07-030–044 : candidat intégré et preuves automatisées de la même version | #212, head 0a12c731, 8/8 jobs réussis ; revue humaine ouverte |
| Preuve native sur cible, matrice réelle, installateurs réellement testés | Smoke cloud x64/ARM64 réussi ; machine propre, compte standard, matériel et parcours humain à valider |
| Sauvegarde/mesure du socle et limites documentées | Preuves partielles, à compléter |
| #44 : décision explicite du développeur (stable ou candidat bêta) | Non prise |
| Tag / publication V1.0 | Non autorisés par ce rapport |

**Recommandation provisoire : conserver un candidat/bêta documenté, ne pas
appeler V1.0 stable en l'état.** Une validation cloud réussie permet de
préparer le candidat et d'avancer sur les travaux indépendants autorisés,
pas de prétendre une validation physique ou manuelle. Le développeur doit
décider le périmètre revendiqué, reporter les limitations et décider
explicitement la bêta ou le GO stable au regard des preuves finales.
Le résultat cloud intégré est fourni ; tant que les validations humaines et la décision #44 manquent, #79 reste ouvert.
Aucune fusion, clôture, publication ou tag par cette préparation.
