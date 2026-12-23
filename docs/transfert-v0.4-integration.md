# P07-028 — Copie vérifiée, publication exclusive et journal

## Parcours natif

Sur Windows, l’écran **Transfert** permet de choisir **un fichier ordinaire** puis un dossier existant. Les deux sélecteurs et la confirmation finale sont natifs ; React n’envoie ni chemin, ni nom de destination arbitraire. Rien n’est écrit avant la confirmation. Le fichier porte son nom source dans le dossier cible. Seuls les volumes NTFS locaux sont acceptés par cette V0.4 ; les autres systèmes et volumes sont explicitement refusés. Aucun client de jeux, fichier système ou dossier d’application n’est migré.

Après ouverture sans suivi de liens, le moteur conserve les handles natifs. La source est ouverte en lecture seule et, sur Windows, les partages permettant d'autres écritures/suppressions sont refusés pendant l’opération. Il réévalue identité, taille et espace libre pour l’utilisateur, puis crée un partiel de façon exclusive, copie par blocs, synchronise et relit les deux handles pour comparer taille et SHA-256. Le fichier source n'est jamais supprimé, y compris si tout réussit. La copie du flux principal ne conserve pas les ACL, flux secondaires NTFS ou autres métadonnées étendues : la confirmation l’indique.

Publication Windows : renommage du **handle du partiel** par `NtSetInformationFile(FileRenameInformation)`, même dossier, nom simple, `ReplaceIfExists=false`, sans remplacement. Le wrapper Win32 `SetFileInformationByHandle` a produit l’erreur 17 lors du test ARM64 de la PR #201, car le nom relatif a été résolu depuis le répertoire courant. L’API native respecte le contrat de renommage dans le parent du handle, sans chemin ambiant. Le droit DELETE n'est demandé que sur le nouveau partiel pour son renommage, jamais sur la source. Aucun `rename` par chemin susceptible d'écraser une cible. Si la primitive échoue, l’état `verified_unpublished` signale que le partiel a été vérifié mais n'a pas été publié ; aucune méthode de secours non sûre. Le résultat ne garantit pas la persistance du support après un débranchement physique. Une annulation concurrente avec le renommage ne peut pas annuler une publication déjà terminée ; aucun effacement n’est tenté.

## Journal local

Base dédiée `transfer-journal.sqlite3` dans les données locales de l’application, SQLite transactionnel, `synchronous=FULL`, version 1. Un identifiant autoincrémenté, un plan, les chemins sélectionnés, nombre d’octets, état, nom du partiel, empreinte vérifiée, erreur et horodatage. Écriture avant copie puis avant publication ; si le journal ne peut être persisté avant publication, le moteur ne publie pas. Si l’état final n'a pu être persisté, le résultat est incertain : vérifier manuellement, sans reprise automatique. Pas de contenu de fichier, pas de télémétrie. Historique des 100 dernières opérations ; les entrées non terminales peuvent être des travaux interrompus après arrêt du programme. Le journal conserve les preuves au lieu de supprimer les anciennes entrées automatiquement.

## Tests et limites

- Moteur journal : succès sur fixture, conservation de source, interruption simulée, collision tardive injectée, persistance/relecture et noms refusés.
- Publication Windows : test spécifique sur fixture du renommage par handle et de la collision sans écrasement ; à exécuter dans la CI Windows ARM64.
- React : sélection native injectée, annulation et journal sans résultat fictif. La version web reste la démonstration ; aucune action système dans ce mode.
- Compilation de type Rust ARM64 vérifiée avec `cargo check --tests` en cross-check (pas de lien ni d'exécution Windows). La CI native Windows et le test réel autorisé de #29 sont nécessaires pour conclure sur l'application.

Sources officielles : [Microsoft — FILE_RENAME_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info), [FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information), [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle), [GetDiskFreeSpaceExW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw), [cap-std 4.0.3 — OpenOptions](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.OpenOptions.html).

Correctif #28 : [Microsoft — NtSetInformationFile](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/nf-ntifs-ntsetinformationfile), [FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information). Le test Windows existant reste obligatoire.
