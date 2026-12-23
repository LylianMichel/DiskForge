# Changelog — DiskForge

Les entrées ci-dessous décrivent les jalons de la roadmap, pas des tags Git,
ni des releases publiées. La version technique du socle reste `0.1.0`.

## Non publié — candidat V1.0 en préparation

- S5 / V0.5 Jeux : détection des bibliothèques locales, migration guidée
  par client officiel, distinction dossier/application, vérification
  de répertoire. À renseigner selon les fonctionnalités effectivement
  intégrées et les validations #30–34. Aucun mouvement de jeu géré par DRM
  ou client ne doit être réalisé arbitrairement.
- S6 / V0.9 à V1.0 Livraison : essais SSD/HDD/USB, permissions, chemins longs,
  mesures RAM/temps, rapports/export/restauration, installateur x64 et ARM64.
  À renseigner d'après tests #35–39 et résultats réels, avec limites.
- S7 / Validation finale : parcours E2E, sécurité/confidentialité,
  installation propre, documentation et décision de publication #40–44.
  Les preuves doivent concerner le commit final, pas seulement V0.4.

Les fonctionnalités non livrées ou non vérifiées seront explicitement
exclues de la release. Voir [état de préparation](docs/versioning-release-v1.md).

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
