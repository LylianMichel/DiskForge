# P11-020 — Premier raccordement natif : création et renommage

Ce lot complète la navigation locale #107, sans remplacer le moteur de transfert.
Il propose deux opérations dans l'explorateur natif FileForge, après choix
explicite de la racine : créer un dossier vide dans le répertoire courant,
renommer un fichier ou un dossier déjà observé dans son même parent.

Le catalogue reste en lecture seule. Pas de suppression, remplacement, copie,
déplacement vers un autre parent, corbeille ni ouverture de fichier dans ce lot.
Les tickets d'intégration correspondants restent nécessaires ; #108 n'est pas
une validation complète du sprint 11. Les autres plateformes restent en refus
explicite : aucune mutation ni confirmation système sur Linux/macOS.

## Contrat et flux

1. Choisir la racine via le dialogue natif #107.
2. Saisir un nom simple pour le dossier, ou choisir les détails d'une entrée
   observée puis saisir son nouveau nom. IPC unique `fileforge_edit_native`.
   Le renderer transmet uniquement le root_id, une référence opaque liée à
   la sélection, l'opération et le composant de nom. Pas de chemin absolu,
   de destination libre ni de booléen d'approbation.
3. Rust réserve la sélection, reconstruit les parents depuis les observations,
   ouvre les objets sans suivre les liens et contrôle l'identité, les
   attributs, le volume, la collision et le nom.
4. Le dialogue **natif** présente les chemins de source et cible exacts
   (création : cible uniquement). Une annulation ne modifie pas les fichiers
   et conserve la sélection.
5. Après confirmation, Rust vérifie à nouveau les identités et l'absence de
   cible, tout en conservant les handles. Les opérations utilisent les
   primitives exclusives du système, pas une vérification d'existence suivie
   d'un renommage avec remplacement.
6. Publication vérifiée ou effet non confirmé : la sélection complète est
   révoquée après toute tentative noyau. Aucun nouvel essai automatique, ni
   retour en arrière par un chemin potentiellement remplacé. L'utilisateur
   doit choisir à nouveau la racine pour vérifier et actualiser les deux
   panneaux.

Les opérations exigent NTFS local. Une racine de lecteur, une racine/entrée
étrangère, absente, modifiée ou d'identité inconnue, un lien, hardlink de
fichier, point de réanalyse, objet système, attribut protégé, nom ambigu,
collision ou renommage uniquement de casse sont refusés. Les handles des
ancêtres excluent le partage d'écriture/suppression ; une source déjà occupée
peut être refusée. Le plan ne reçoit aucune autorisation provenant du cache.

## Primitives Windows

- Création relative : `NtCreateFile`, `RootDirectory` = handle parent,
  disposition `FILE_CREATE`, option `FILE_DIRECTORY_FILE` et
  `FILE_OPEN_REPARSE_POINT`. Une destination existante ne doit jamais être
  écrasée ; le handle obtenu est vérifié.
- Renommage par handle source : réutilise le moteur de publication NTFS
  existant, `NtSetInformationFile` / `FileRenameInformation`, sans
  `ReplaceIfExists`, et nouveau nom simple dans le même parent.
  `CompareStringOrdinal` refuse les changements de casse seuls.
- Sources Microsoft :
  [NtCreateFile](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/content/ntifs/nf-ntifs-ntcreatefile),
  [FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/content/ntifs/ns-ntifs-_file_rename_information),
  [CreateFileW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew).

## Validation et limites

Fixtures isolées uniquement ; aucun disque personnel ni dossier utilisateur.
Les tests Windows préparent création et renommage attestés, répertoires
imbriqués, annulation avant effet, collision, casse, référence étrangère,
source remplacée et verrouillage concurrent. Les tests Linux vérifient le
refus de mutation sans dialogue et le contrat strict. Le test DOM traverse
l'entrée App/Explorateur et simule le transport IPC afin de vérifier les
payloads, l'annulation et la révocation (ce n'est pas une exécution NTFS).
Le contrôle de types ARM64 MSVC de la crate native et des tests utilise les
bindings SQLite préexistants, sans lier ni exécuter l'application Windows.
Les effets NTFS et le dialogue Tauri restent à valider sur Windows réel par
CI/fixtures puis sur le portable avant GO. Aucun GO de FileForge complet ni
activation générale du module n'est déclaré.
