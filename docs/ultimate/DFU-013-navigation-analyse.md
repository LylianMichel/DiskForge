# DFU-013 (#107) — Relier analyse et navigation (préparation)

**État : préparatoire, aucun bridge natif ou UI actif, gates #101/#106 non
validées, pas de release V2.0.** Source [#107](https://github.com/LylianMichel/DiskForge/issues/107),
Sprint 10 ; priorité P0, responsable IA. Dépendances explicites #96 et #97–106.
Critères : ouvrir depuis treemap, doublons et résultats dans un onglet
explorateur ; fil d'Ariane cohérent, double panneau, chemin indisponible géré.
Recette réelle ergonomie clavier et dossiers par développeur.

## Actuel vs cible

Sur le code DiskForge courant, la treemap produit des agrégats de dossiers
(chemins de présentation), les doublons exposent un job ID, group_index et
page de chemins, les résultats du scan/index exposent des chemins. Aucun de
ces champs n'est un identifiant FileForge ou une autorité de navigation.
Un rapport sauvegardé ne prouve ni contenu actuel ni accessibilité ; cache
et historique sont des métadonnées. Les maquettes Stitch sont fictives.

#98 prépare NativeCatalog, sélection native explicite, root_id, list et
metadata. Les IDs sont locaux à une génération et réémis après nouvelle
sélection. #99 prépare inspect et breadcrumb sur références scoped. #102
prépare Location::Root/Directory et Navigator::open_tab, list avant changement.
#105 prépare l'isolation des deux panneaux ; ne pas créer un second catalogue.
Le bridge pur proposé dépend des interfaces #92/#102. Base de préparation #106 3a6c53d06b414d04fc7f44587acdd56f6b204f39 (recette PENDING), #105 4bcb85b11e041dcbdb8e5d871cefbdd85e3887b4. Aucun Go. Il ne contient pas de mapping réel #98 ↔ #82/scan.

## Design

1. Une action UI explicite « Voir dans l'explorateur » porte un identifiant
   d'observation native typé : origine treemap directory bucket, membre
   d'un job doublons ou ligne de résultat, scan/job/row ID et génération.
   Aucun chemin, libellé, index de tableau seul ou ID de rapport.
2. Le registre natif à créer retrouve **uniquement** l'observation courante
   live, complète, non historique, du service correspondant. Il vérifie
   génération, job→scan association, appartenance et présence actuellement
   constatée, racine autorisée par le picker et identité de volume/objet.
   Ne pas générer EntryRef depuis un path affiché, ni rouvrir implicitement
   une racine ; les références #80 ou #92 sont des corrélations.
3. Pour un dossier treemap concret, le registre associe seulement une
   référence de dossier du catalogue déjà sélectionné. Pour un fichier
   résultat ou membre doublon, il doit fournir le dossier parent
   **effectivement observé** dans ce catalogue (pas Path::parent sur chaîne).
   Dossier absent, hors racine, changé, lien, protégé ou mapping absent :
   refus explicite ; possibilité ultérieure de sélectionner à nouveau le
   dossier nativement, jamais pré-remplir une autorité à partir du rapport.
4. Le bridge pur appelle resolve_current_directory. Même avec résolution
   positive, vérifie égalité de la référence source, métadonnées de dossier
   et identifiant, puis réutilise Navigator::open_tab qui revalide list.
   Le type Location::Root est réservé à la racine déjà autorisée du catalogue.
   Une erreur ne change pas l'onglet. Le catalogue et le registre doivent
   être natifs et de même scope, passés par le panneau actif ; fixture
   admise uniquement en tests clairement indiqués. Pas d'IPC ou accès OS ici.
5. Pour le double panneau, open_analysis_tab_active utilise DualPane #105,
   panel_mut(active_pane()) et le catalogue correspondant ; conserver
   intégralement l'autre panneau et le focus. Une autre root_id que celle
   du tab actif est refusée : nouvelle sélection native requise. #99
   construit le fil d'Ariane à partir des parents observés, pas du path.
   Préserver clavier/focus : focus de retour à l'action en cas d'erreur ;
   focus cohérent sur nouvel onglet et breadcrumb après succès vérifié.

## Cas non navigables

| Origine/condition | Résultat |
|---|---|
| Cache rechargé, historique/rapport | Donnée informative ; aucune ouverture |
| Maquette ou absence de binding natif | Indisponible ; pas de résultat fictif positif |
| Scan en cours, annulé, partiel, doublons incomplets | Pas de navigation depuis résultat non exhaustif |
| Bloc agrégé sans dossier concret / groupe doublons sans membre | Demander une sélection d'observation concrète, pas de dossier synthétique |
| ID/génération/scan/job inconnu ou incohérent | Refus stale/unknown, état inchangé |
| Lien, répertoire protégé/hors racine, volume changé/refusé | Refus explicite, aucune extension de droits |
| Entrée/parent disparu, absence de volume, échec de metadata/list | Indisponible, onglet existant préservé |
| Limite onglets atteinte, catalogue autre root | Erreur du Navigator conservée ; pas de substitution |

## Tests et intégration à faire

Patch pure : tests fixture et faux registre sur les trois sources, résolution
mismatched/stale refusée, agrégats/cache/historique/démo/partiel sans consultation,
fichier/lien/hors racine/absent refusés, parent issu du registre, isolation
des deux instances Navigator et du DualPane #105 réel (modèle pur), refus
de changement de racine active. Aucun test de mapping natif réel ni ouverture
de fichiers. Ne pas annoncer #107 réalisé tant que le registre natif n'est
pas implémenté et vérifié sur les gates #101/#106.

Après publication des dépendances : rebaser le patch sur leurs SHA exacts,
réutiliser FileCatalog et l'API double panneau effective, ajouter des
adapters natifs conservateurs et composants UI (pending), vérifier tous
les refus et état vide/chargement. Tests DOM clavier et breadcrumb, test
injection IPC hostile sans chemin libre, tests stale/cancel/volume changé
avec fixtures native, non-régression S5–S7 et approbation DEV. Les anciens
endpoints, capacités et routes restent inchangés durant cette préparation.
