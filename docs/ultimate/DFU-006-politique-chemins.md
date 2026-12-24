# DFU-006 — Politique chemins (incrément préparatoire)

Dépendance : #80 DFU-005 (contrats IPC), lui-même bloqué par stabilisation
#79. Base candidate S7 1dcdf5b7 + patch #80, non intégrée. Pas de release V1.1.

## Mutualisation ciblée, sans modifier la politique actuelle

Module pur diskforge_native::path_policy, sans I/O ni Tauri. Les opérations
natives actuelles réutilisent **exactement** leurs anciens prédicats :

* comparaison et transfert, source après ouverture, manifestes de jeux :
  masque Windows SYSTEM, REPARSE_POINT, OFFLINE, ENCRYPTED, RECALL_ON_OPEN,
  RECALL_ON_DATA_ACCESS identique à l'ancien masque. Les autres attributs et
  checks (types, identités, liens, volumes, exceptions) ne changent pas.
* contrôle/bidi commun au texte des jeux et confirmation de transfert ; la
  confirmation continue à refuser en plus U+2028/U+2029. Les limites UTF-16,
  noms DOS, aliases et autres règles de composants restent spécifiques.
* scanner/index et hash existants : aucune modification. Le scanner est
  métadonnées-first avec un masque distinct ; ne pas lui imposer les refus de
  lecture du contenu par généralisation non prouvée.
* Steam/Epic : exceptions exactes des dossiers de manifestes inchangées.
  Aucun accès général à Program Files ou ProgramData. Aucun déplacement ajouté.
* journaux/rapports : restent app-owned, allowlists et contraintes de chemin
  existantes. Pas de migration SQLite. La protection de tous les ancêtres
  lors de création de dossier app-data et des sidecars doit encore être étudiée.

Les deux nouveaux helpers sont **dormants** : preflight syntaxe native sur
chaîne brute (refus racine/chemin relatif, UNC/périphérique Windows,
dot segments explicites, composant vide, Unicode non représentable ou
contrôle/bidi) et décision sur métadonnées déjà observées. Les parseurs
lexicaux Windows/Unix ont des tests de chaînes indépendants de l'OS.
Le preflight est une vérification minimale syntaxique ; il n'est pas une
validation complète des noms Windows (ADS, DOS réservés, alias 8.3, trailing
space/dot), des permissions, de la présence, des volumes ou des exclusions.
Un chemin absent syntaxiquement valide n'est **pas** un accès valide.
Aucun canonicalize ou exists utilisé dans le helper. Le helper metadata
distingue absence confirmée, échec/absence de données et observation ;
un attribut Windows indisponible est refusé pour la lecture de contenu.
Une réponse positive n'est pas une preuve d'identité ou une autorisation.

## Étapes suivantes après validation native

1. Introduire une bibliothèque neutre diskforge-paths si la mutualisation
   scanner/native est justifiée, sans dépendance Tauri/SQLite/IPC. Conserver
   l'adaptateur natif de sélection et les exceptions métiers. Les primitives
   actuellement mutualisées peuvent migrer alors avec tests de parité.
2. Choisir le but natif (scan metadata, hash, transfer source/dest, compare,
   game manifeste strict, report restore/export) *côté Rust*, jamais via un
   chemin/permission transmis par le renderer. Références DTO #80 corrèlent
   des états uniquement ; aucun identifiant arbitraire ne confère accès.
3. Vérifier la syntaxe brute avant normalisation des composants ; appliquer la
   politique de noms spécifique ; vérifier volume local, exclusion racine et
   système, puis ouvrir tous les ancêtres sans suivre de liens. Revalider
   les métadonnées et identités volume/objet sur les handles ouverts, y compris
   après sélection/changement de volume. Les opérations cross-volume C vers D
   sont distinctes d'une traversée interne qui ne doit pas franchir un montage.
4. Préserver les checks avant/après ouverture, création exclusive des partiels,
   publication sans écrasement par handle et vérification de contenu. Aucun
   transfert/suppression ne peut se baser sur un rapport, cache ou chaîne.
5. Tests adverses par objectif : alias DOS, ADS, noms Unicode/collisions,
   remplacement d'ancêtre, lien/jonction/reparse, racines système, volume
   distant/SUBST/absent, partage de fichier, NTFS et comparaison. Les vrais
   tests Windows ARM64 et HDD/SSD avec fixtures consenties restent nécessaires.

## Validation

Tests de parité masque (32 bits), distinction Unicode/contrôle/bidi,
raw dot segments dans les deux dialectes, refus metadata link/reparse,
absence, erreur de lookup, type incorrect et attributs indisponibles. Les
tests existants de sélection/comparaison sur fixtures vérifient les liens et
dossiers absents ; ils ne prouvent pas les jonctions Windows sur Linux. Ce
patch ne transforme pas les helpers dormants en contrôle de production.
