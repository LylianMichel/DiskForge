# DFU-015 (#119) — recherche FileForge native sur l'index partagé

Branchement réel partiel à la suite de [DFU-013](DFU-013-navigation-native.md).
La préparation d'origine [DFU-015](DFU-015-conception-integration.md) est intacte.
Base exacte : b1d0573fb7aef9317de9124b3011c99a7629b575. Le ticket #119
reste ouvert, ainsi que l'intégration opérations #113 et la recette #135.

## Utilisation

Dans Tauri, ouvrez **Explorateur**, choisissez explicitement une racine
FileForge, puis lancez manuellement une analyse DiskForge de cette même
racine via le dialogue natif. Aucun scan automatique n'est démarré par la
recherche. Après un scan complet, actuel et non chargé depuis le cache,
choisissez Activer la recherche FileForge. La simple activation n'affiche
aucune donnée : soumettez explicitement la recherche.

- Les fichiers observés récursivement dans ce scan sont filtrés par nom /
  chemin, extension et tri (six tris existants). Les pages de 100 réutilisent
  exactement le moteur de filtres et tris de DiskForge. Les tailles inconnues
  ne deviennent pas des zéros. Résultats informatifs, pas une preuve d'accès,
  ni une lecture de contenu, ni une représentation temps réel du disque.
- Le bouton Afficher les dossiers à exclure présente des pages de 50
  dossiers observés dans ce même scan. Un maximum de 64 exclusions est
  accepté ; la racine elle-même ne peut pas être exclue. Un dossier exclu et
  ses descendants disparaissent des nouvelles recherches FileForge, pas les
  dossiers voisins au préfixe similaire. Une nouvelle révision est émise et
  les pages antérieures ne sont pas réutilisées.
- Effacer et désactiver la recherche révoque le scope FileForge, abandonne
  les exclusions en mémoire et masque les résultats et dossiers. L'index
  source DiskForge/son cache éventuellement enregistré à la demande
  restent intacts ; aucun second index n'existe à effacer du disque.
  Changer de racine ou de scan, ou quitter le panneau, invalide ou révoque
  l'accès FileForge. La recherche doit être explicitement réactivée.

## Frontières et réutilisation

NativeFileForgeSearchState conserve en RAM un seul tuple
(root_id FileForge, scan_id natif, révision) et les indices numériques
de dossiers exclus, aucun fichier, contenu, chemin libre ou base
supplémentaire. FileForge revalide sa racine détenue par handle, puis le
service acquiert l'index du scanner déjà observé. Il exige l'égalité de
racine, le même scan complet/live et la révision actuelle. Un rechargement
du cache, nouvelle sélection, nouvelle analyse, index partiel ou scope
ancien n'accorde aucun résultat. Il n'y a pas d'ouverture depuis la
projection ni de conversion d'une ligne de résultat en autorité OS.

Le même code de filtres/pagination (visualization::page_files_scoped)
est partagé avec les résultats historiques, sans changement de leur
comportement. Les exclusions ne sont **pas** des exclusions de parcours
du scanner : le scan initial doit avoir été choisi explicitement, et les
exclusions s'appliquent ensuite à la projection FileForge. Le service ne
recopie pas les métadonnées dans une base de recherche distincte et ne
déclenche pas de réindexation.

Six commandes Tauri de métadonnées uniquement : fileforge_search_enable,
fileforge_search_query, fileforge_search_directories,
fileforge_search_set_exclusion, fileforge_search_clear, fileforge_search_cancel.
L’ID de job lié au scope permet l’annulation coopérative, détaillée dans
[P11-025](../fileforge/P11-025-recherche-fixture.md).
Aucune permission renderer, aucun chemin absolu envoyé comme autorité,
aucun nouveau plugin/dépendance, aucun export/persistance.
Le filtre texte du chemin ne sert qu'à comparer des chaînes de l'index
déjà autorisé. Les flags de release FileForge complet et SyncForge
restent désactivés ; pas de GO.

## Vérifications réellement effectuées

- Tests d'intégration Rust sur dossiers temporaires réels, incluant la
  parité avec le scan source, le refus d'une autre racine, le cache et
  les sélections/générations révoquées, la distinction de préfixes des
  exclusions, l'effacement effectif de la projection et la conservation
  de l'index source, la pagination 150 fichiers/70 dossiers, 64 exclusions
  maximum et le rejet des champs IPC inconnus.
- Test DOM via l'entrée App native injectée : aucune activation/recherche
  implicite, activation explicite, filtre Unicode, exclusion/révision,
  résultat effacé et révocation. L'IPC Windows reste à tester sur la CI et
  par une recette cible.
- Aucun accès au PC du développeur. Aucune validation physique du
  débranchement, ACL, grands répertoires ou installation propre.

Le développeur doit comparer les résultats réels au disque et valider les
grands dossiers (jusqu'à la limite existante du scanner, pas de promesse
d'index temps réel ni de performance non mesurée). Le service réutilise
les bornes du scan, avec tâches bloquantes hors UI. Pas de nouvelle
mutation/suppression de fichiers ni de clôture de ticket ici.
