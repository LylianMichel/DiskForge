# DFU-018 (#151) — Premier aperçu SyncForge natif et local

## Périmètre livré

Dans l'assistant de transfert, une section **SyncForge — aperçu local de sauvegarde**
permet de choisir deux sous-dossiers (par exemple un projet sur C: et sa copie
sur D:), puis d'obtenir un aperçu réel de leurs différences. Ce n'est pas le
module SyncForge complet : toutes les routes et fonctions futures conservent
leurs indicateurs désactivés et aucun watcher, planning, stockage de versions,
transport réseau, restauration ou écriture de sauvegarde n'est activé.

Le moteur de transfert existant ne copie qu'un fichier ordinaire explicitement
choisi et confirmé. Cette opération reste indépendante ; l'aperçu ne comporte
aucun bouton d'application du rapport et ne fournit aucun ticket d'autorisation
de transfert. Un chemin relatif observé ne suffit jamais à accorder un accès.

## Parcours et contrôle d'accès

1. Une action dans l'interface native déclenche `choose_and_preview_local_sync`,
   **sans arguments**. Aucun chemin IPC, aucune valeur issue du cache, aucun
   choix par défaut au démarrage.
2. Le code Rust conserve la réservation existante du transfert et de la
   comparaison, et ouvre deux dialogues natifs distincts (source, destination).
   Les dossiers doivent exister ; aucun bouton de création n'est proposé.
3. Les contrôles existants de sélection de dossiers, volume local NTFS,
   politique conservative des noms et ouverture par handles sans suivi de liens
   sont appliqués. Même objet, chemins imbriqués (lexicalement et par identité
   effective des ancêtres), chemins ambiguës, racines de volumes, liens,
   points de montage imbriqués, attributs protégés et hardlinks de fichier
   sont refusés. Aucun contenu n'est lu avant le dialogue natif présentant
   les deux chemins exacts et les limites.
4. Après confirmation, les deux ancrages et leur disjonction sont à nouveau
   vérifiés. Les manifestes existants de DiskForge (P07-033) capturent les noms
   relatifs, types, dossiers vides, tailles et SHA-256 du flux principal, avec
   les mêmes contrôle d'identité, de modifications détectées, d'annulation et
   budgets. Aucun second scanner, index SQLite ou journal de copie n'est créé.
5. Les deux racines sont revérifiées après observation. Toute erreur invalide
   le rapport entier. L'annulation utilise le permis existant, sans réessai.
6. Le rapport calcule les compteurs exhaustifs et présente au plus 100
   différences relatives. Il distingue égalité observée, présent seulement
   côté source, présent seulement côté destination, contenu différent,
   conflits de type et de casse. Une entrée présente sur un seul côté ne veut
   pas dire « copier » ni « supprimer ». En particulier, un parent en conflit
   peut rendre une entrée enfant incompatible.
7. Le résultat est temporaire, en mémoire dans la vue, effaçable. Les chemins
   absolus restent dans le dialogue natif ; ni manifestes, ni hashes ni chemins
   ne sont persistés ou envoyés à un service. La réponse IPC est strictement
   vérifiée avant affichage, y compris les compteurs, noms et limites.

## Limites techniques et futures tranches

Le manifeste actuel est volontairement conservateur : noms ASCII non ambigus,
pas d'alias DOS, de liens ou de fichiers spéciaux ; limite 100 000 entrées,
profondeur 64, 256 Gio et 10 min par dossier (une lecture système bloquée peut
dépasser le délai). Seul Windows NTFS local dispose de l'IPC. Le moteur pur a
été exercé sur dossiers Linux synthétiques, et non sur les fichiers personnels
du développeur. Le rapport n'est pas un snapshot atomique et ne prouve pas
la restauration, la couverture ACL/ADS ni la stabilité au moment d'une
éventuelle copie ultérieure. Le processus doit être relancé sur demande
explicite pour observer un nouveau changement.

Pour la vraie sauvegarde de dossier : état durable avec opt-in, nouvelles
versions immuables, reprise vérifiée/idempotente, plan et quotas, application
journalisée réutilisant le moteur de copie sécurisé (pas de remplacement),
restauration sur destination distincte et vérifiée. Le watcher et la
réconciliation restent à brancher dans #151 ; le planning et les
sauvegardes/restaurations dans #175 ; pas de clôture de ces tickets sur ce lot.

## Tests

- Tests natifs sur deux dossiers isolés : contenu différent de même taille,
  égalité, conflits de casse et type, dossier vide, entrée présente dans chaque
  sens, bornes du rapport, annulation et refus de racines identiques/imbriquées,
  lien refusé et aucun résultat partiel ni effet.
- Test frontend entrée réelle App/Transfert avec transport IPC injecté :
  aucun appel avant clic, arguments vides, autres opérations désactivées
  pendant l'aperçu, résultat borné, refus de chemin malformé, effacement et
  annulation sans affichage tardif. Ce test n'exécute pas de dialogue Tauri.
- Exécution du worker, affichage des dialogues et lecture NTFS Windows à
  vérifier sur CI/fixtures puis sur le PC développeur, sans toucher à ses
  projets personnels pendant les tests. Aucune sauvegarde de production
  ni décision GO annoncée.
