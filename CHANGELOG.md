# Changelog — DiskForge

Les entrées ci-dessous décrivent les jalons de la roadmap, pas des tags Git,
ni des releases publiées. La version technique du socle reste `0.1.0`.

## Non publié — DiskForge Ultimate intégré sur dev (0.1.0)

État documentaire du 24/12/2026, base `44e0e39b04f2c4af4d34732d12b47348e1b6a467`.
[CI de l'arbre #495](https://github.com/LylianMichel/DiskForge/actions/runs/51661236762) : Linux/Windows ARM64 réussies. Aucun tag, artefact final,
signature ou décision stable n'est créé par cette entrée.

- FileForge : catalogue de volumes locaux confirmé, métadonnées bornées,
  double panneau, recherche/tri, création et renommage seulement dans un
  périmètre d'opération autorisé ; copie native via moteur commun. DnD =
  intention, sélections natives et confirmation séparées. Aucun déplacement
  automatique, suppression ni écrasement.
- Transferts : pause/reprise en session, annulation coopérative et barrière
  de publication ; pas de reprise persistante après redémarrage.
- SyncForge local : observations/versionnement, watcher opt-in, comparateur
  de deux dossiers, résolution humaine et copies distinctes, journal/export,
  observation planifiée, sauvegarde/restauration mono-fichier. Aucun transport
  inter-PC, appairage productif ou suppression distante.
- HomeCloud : mécanismes Rust et fixtures HTTPS loopback, préparation hôte
  natif et lecture de CA, récupération logique DFHCBK02 vers cible neuve
  isolée. Aucun service desktop/réseau distant actif, restauration durable v5
  complète ou chiffrement au repos revendiqué.
- Jeux : détection Steam/Epic à la demande et sélection manuelle, provenance
  et taille inconnue/partielle ; aperçu GameForge local. Aucune migration
  automatique. SMART, inventaire applications/désinstallation et intégrations
  facultatives n'ont pas été activés.
- Interface : thème clair/sombre et accessibilité ciblée, tableau de bord
  personnalisable, aide et notifications opt-in. Recette de l'artefact final
  encore requise.

## Non publié — validation S5–S7 intégrée dans dev

- S5 / V0.5 Jeux : détection locale Steam/Epic, politique d'aide officielle,
  distinction conservatrice dossier/application, comparaison de dossiers
  en lecture seule. #30–34 sont administrativement fermés au relevé ; #32
  s'appuie sur tests de classification, pas une migration physique.
- S6 / Livraison : fixtures droits/chemins, benchmark scanner, export
  JSON/CSV et restauration d'une sauvegarde vérifiée dans un dossier vide ;
  packages NSIS x64/ARM64 non signés (candidat historique).
- S7 / Validation : scénario E2E et garde-fous droits/confidentialité,
  installation/désinstallation sur runners, documentation et grille GO/NO-GO.
  [PR #212](https://github.com/LylianMichel/DiskForge/pull/212) **fusionnée** ;
  CI de cet ancien arbre 8/8 jobs ([vérifications](https://github.com/LylianMichel/DiskForge/actions/runs/51473779891),
  [installateurs/QA](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895)). Les fenêtres principales, désinstallations/réinstallations
  et témoins synthétiques ont été vérifiés sur les deux runners Windows,
  prééquipés avec jeton administrateur ; pas une recette d'une VM standard
  ni de l'Ultimate final.

#35, #39, #41–44 et #198 restent ouverts au relevé. Aucune publication,
licence, signature ou décision stable ne découle des tests de ces candidats.
Voir [état de préparation](docs/versioning-release-v1.md).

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
