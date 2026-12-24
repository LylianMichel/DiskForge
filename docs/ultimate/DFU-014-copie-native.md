# DFU-014 — Opérations et tâches communes : copie FileForge (#113)

**Périmètre** : première copie de fichier déclenchable depuis l'explorateur natif,
sans nouveau moteur. La navigation elle-même demeure en lecture seule.
La branche ne valide pas les opérations P11 de déplacement, renommage, corbeille
ou suppression. Leur conception et leurs autorisations restent ouvertes.

## Parcours réel

1. Dans l'application native, ouvrir l'explorateur FileForge. La navigation et
   ses observations ne confèrent aucune autorisation de copie.
2. Appuyer sur « Copier un fichier (sélection native) ». Le frontend appelle
   exclusivement `choose_and_start_transfer` (sans aucun chemin, identifiant
   d'entrée ou booléen d'autorisation fourni par le renderer).
3. Le moteur DiskForge existant ouvre le dialogue Windows de choix d'un fichier
   source, puis celui du dossier cible existant ; confirmer le chemin cible
   complet et le fichier source dans le dialogue de confirmation.
4. Le permis exclusif et les handles validés du moteur P07 restent l'autorité.
   Le même journal SQLite, le même identifiant de tâche, la même progression,
   le même SHA-256 et la même annulation sont utilisés dans FileForge et
   Transferts. Chaque vue affiche le même résultat et le journal natif existant.
   Changer de vue ne relance pas la sélection et ne crée pas une seconde tâche.
5. Le moteur relit, vérifie par SHA-256 puis publie sans remplacement ;
   l'original est conservé. Une progression à 100 % ne vaut pas publication.
   Seul l'état terminal confirmé par le moteur est affiché comme résultat.

Le crochet `useTransfer` appartient à l'état natif commun (`useNative`),
hors des routes. L'observation est amorcée en visitant l'une des deux cartes
de copie ; aucune sélection automatique ni nouvel IPC sur la navigation
initiale des autres modules. Les réponses d'un ancien sondage sont écartées
pendant la sélection. La visite d'une carte actualise également le statut natif.
Une nouvelle tentative annulée/refusée est distinguée de la dernière tâche
déjà enregistrée. Après une annulation demandée, on attend le statut réel.
La comparaison de dossiers conserve son blocage front jusqu'à résolution même
en cas de navigation. Les verrous front sont ergonomiques, pas une autorité :
les contrôles et les permissions natifs existants demeurent nécessaires.

## Limites et refus

- Windows NTFS local uniquement, fichier ordinaire, droits et chemin validés.
  Les lecteurs réseau, liens, attributs protégés, espace insuffisant, collisions
  et changements de cible/source sont refusés par le moteur existant.
- Aucun préremplissage de source depuis un chemin FileForge ou une référence
  observée ; l'utilisateur doit sélectionner de nouveau le fichier.
- Aucun remplacement, transfert destructif, suppression, déplacement, renommage,
  corbeille, reprise automatique ni recopie des ACL, flux secondaires ou
  métadonnées étendues dans cette étape.
- Aucune nouvelle commande Tauri, capacité, dépendance ou permission. Aucun
  changement du moteur natif P07 ni du stockage du journal.

## Recette à exécuter

- Frontend : `node --test tests/frontend/fileforge-native-copy.test.mjs`,
  puis régressions `directory-comparison`, `fileforge-live`, `p07_040_journey`,
  `stitch` et `module-shell`. Les adaptateurs injectés ne sont pas un
  véritable dialogue Windows ou une copie physique.
- Rust : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p07_040_journey`,
  ainsi que les tests unitaires existants de copie, journal, collisions, espace
  et refus. Sous Linux, la copie partielle et le hash sont vérifiés sur fixtures,
  sans publication native Windows.
- DEV sur Windows x64/ARM64 après intégration et CI : dossier de test distinct
  (aucun fichier réel), cliquer depuis FileForge ; annuler source, cible puis
  confirmation séparément et vérifier qu'aucune nouvelle tâche ni cible
  publiée n'apparaît. Copier un petit fichier vers un dossier vide ; changer de
  vue pendant la copie et confirmer le même numéro de tâche ; comparer SHA-256
  source/cible, octets et journal. Refaire vers la destination occupée, refuser
  la collision et confirmer source/cible inchangées. Demander l'annulation
  pendant un fichier de test assez grand ; attendre l'état moteur sans toucher
  automatiquement à un partiel. Rejouer sur SSD/HDD local pris en charge.
  Aucun GO natif ou clôture du ticket sans cette preuve.

### Résultats cloud (24/12/2026)

- Première integration : compilation TypeScript/Vite (2 278 modules) et 14
  tests DOM ciblés et de régression réussis. Pas un test de l'interface Windows.
- Les sources `crates/` et `src-tauri/` du parent sont inchangées (comparaison
  des fichiers du checkout et diff Git). Rejeu des binaires Linux du parent
  compilés sur ces mêmes sources : 1 parcours P07-040, 3 frontières P07-041,
  50 tests `transfer::` réussis, dont copie/empreinte, collision, journal,
  annulation et refus. Les tests simulent explicitement les interruptions ;
  ils ne publient pas un fichier par le mécanisme Windows.
- Garde-fous statiques P07-041 réussis ; aucun audit Windows réel implicite.
