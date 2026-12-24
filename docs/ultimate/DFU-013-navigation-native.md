# DFU-013 (#107) — Branchement natif FileForge, lecture seule

Complément de [la préparation DFU-013](DFU-013-navigation-analyse.md), dans le dépôt
DiskForge existant. Cette branche a pour base dev a63145517b702c6a83f6e6f44e45ab8e6fd016be.
Elle ne constitue pas un GO de livraison V2 (#135).

## Parcours utilisable

1. Dans l'application native Tauri (pas la démo Vite web), ouvrir **Explorateur**.
   La carte FileForge propose de choisir explicitement un dossier, via le
   dialogue Rust du système. La racine du disque et les volumes non pris en
   charge sont refusés (Windows NTFS local), sans chemin libre dans l'IPC.
2. Le catalogue natif partagé affiche une page de 50 éléments, taille
   logique connue (zéro distinct d'indisponible), dossiers navigables,
   fil d'Ariane et métadonnées. Le timestamp reste indisponible lorsque
   le catalogue ne le fournit pas. Les liens ne sont pas suivis ; aucune
   ouverture de contenu, copie, déplacement, suppression, ni corbeille.
3. Les onglets de gauche (8 maximum) et le panneau droit ont des pages et
   sélections indépendantes dans **une seule** racine autorisée. En choisissant
   une nouvelle racine, l'ancienne session est révoquée avec tous ses IDs.
4. Depuis un bloc dossier de treemap, une ligne de résultat ou un membre
   d'un doublon complet : le bouton ouvre un nouveau dialogue natif.
   Sélectionnez exactement la racine du scan courant. La passerelle Rust
   retrouve une observation par scan + index, page/tri/filtres + ligne,
   ou job/groupe/membre de doublon. Elle refuse les anciennes générations,
   données partielles, cache et volumes/racines différents. Le résultat
   ouvre un onglet FileForge sur le dossier ou le parent constaté d'un
   fichier, jamais le fichier lui-même. Une sélection refusée/annulée ne
   remplace pas l'ancienne racine.
5. Le bouton Fermer la racine révoque la sélection. Les pages sont des
   observations bornées de la session ; choisir de nouveau la racine pour
   actualiser les listes. Au maximum 4096 observations / profondeur 64.
   La navigation hors racine, les chemins ambigus, les identités de dossier
   modifiées et la racine remplacée ou indisponible sont refusés.

## Architecture / frontières

- 5 commandes : choose_fileforge_root, fileforge_list, fileforge_inspect,
  fileforge_breadcrumb, fileforge_close. Les quatre dernières ne reçoivent
  que des références de catalogue ou une pagination. Le dialogue de la
  première est le seul emplacement qui obtient un chemin sélectionné.
- NativeFileForgeState réserve une sélection par session. NativeCatalog
  utilise le moteur de validation existant, des handles no-follow,
  l'identité de racine/dossier et la liste des parents observés.
- Les chemins affichés restent des métadonnées de présentation. Les
  coordonnées de rapport ne confèrent aucune autorité de fichier et sont
  re-résolues après le dialogue dans la racine fraîchement sélectionnée.
  Le parent réobservé est un dossier courant ; cela ne prouve pas l'identité
  d'un fichier historique ni son contenu. Aucune action sur le fichier.
- Aucun nouveau plugin, capacité Tauri, accès réseau, stockage persistant,
  modification de paramètres ou dépendance. Le panneau utilise la DA
  Stitch existante dans l'onglet Explorateur. Les flags de release FileForge,
  recherche, corbeille, SyncForge restent désactivés et les routes futures
  non montées. Le panneau est explicitement une intégration partielle.
- L'adapter DOM natif ne bascule jamais sur les données de démonstration
  à la suite d'une erreur. Les réponses aux anciens filtres/pages et les
  vieux IDs sont ignorés/refusés.

## Vérifications réellement effectuées sur Linux cloud x86_64

- Rust : 173 tests diskforge-native, 67 domaine, 22 scanner (262 au total),
  dont 5 nouvelles intégrations réelles sur dossiers temporaires. Vérifiés :
  pagination/Unicode/vide, annulation et révocation, saut depuis treemap,
  résultat et doublon réels, autre racine, membre/job invalide, cache,
  disparition/remplacement de dossier à la racine ou en profondeur et
  format IPC refusant les champs inconnus.
- TypeScript/Vite build réussi. Suite DOM complète 18 tests réussis, puis
  les deux tests ciblés FileForge réussis après ajout du parcours des trois
  sources (19 tests distincts). Le DOM simule la frontière Tauri ; il
  vérifie l'entrée App, le double panneau, l'absence de fixture et les
  coordonnées des trois sauts sans transmettre de chemin.
- Formatage Rust src-tauri et crates, contrôle intégrations Python,
  garde-fous IPC/confidentialité et git diff --check réussis.
- Avertissements de code mort déjà présents dans les modules jeux et
  protocole ; aucun échec. Aucun accès aux données du PC de l’utilisateur.

## Reste à valider

- La compilation Tauri et exécution Windows ARM64 réelle doivent être
  confirmées par CI et sur le PC de développement (la machine cloud Linux
  ne possède pas WebKitGTK/SDK Windows). Tests physiques : USB et
  débranchement, ACL et accès refusé réel, clavier, focus et ergonomie.
- #101/#106 et la recette de #107 restent ouvertes. Le panneau ne réalise
  pas le modèle complet de gestion de fichiers (historique/favoris,
  aperçu de contenu, associations, journal et opérations). #113 doit
  brancher le moteur commun de copie vérifiée après sélection/confirmation ;
  #119 doit relier l'index/recherche ; #135 reste le GO de release.
- Pas de fusion / activation complète / clôture de ticket ici. Ne pas
  publier d'installateur final ni promettre une release V2 avant validation.
