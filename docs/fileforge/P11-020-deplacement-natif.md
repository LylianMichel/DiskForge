# P11-020 — déplacement natif local et conservateur

Complément de #108 après création/renommage et copie. Cette étape utilise la commande native existante `fileforge_edit_native`, avec un type supplémentaire `move_file`. Pas d'IPC supplémentaire, permission élargie, nouveau moteur, suppression autonome ou copie suivie de suppression.

## Périmètre

- Fichier ordinaire déjà observé, sous la racine dossier explicitement choisie, NTFS local uniquement. Cible : autre dossier observé sous la **même racine** (ou la racine elle-même), nouveau nom validé, absent. Les racines de volume en lecture seule, autres racines, volumes différents, dossiers à déplacer, noms ambigus, objets protégés ou non ordinaires (hardlinks/reparse, lecture seule) sont refusés.
- Les dossiers ne sont pas déplacés par cette étape : un dossier peut contenir des descendants non observés ou des points de jonction. Le renommage de dossier dans son propre parent préexistant est conservé.
- Le texte de confirmation natif distingue déplacement et renommage et affiche les chemins complets source/cible ; il avertit que le fichier quittera le dossier original. Aucun booléen renderer ne peut autoriser l'effet.
- Le plan réserve la sélection, verrouille les deux chaînes de parents par handles relatifs no-follow, vérifie leurs identités, le volume, le fichier (identité/attributs/taille) et l'absence de destination avant/après confirmation. Un seul appel de renommage atomique NTFS, `NtSetInformationFile` avec `FileRenameInformation`, destination relative au handle tenu et remplacement désactivé. Les droits restent ceux de l'utilisateur ; aucun privilège ajouté. Toute erreur est un refus, jamais un changement de méthode ni un nouvel essai automatique.
- Après tentative native, révoque le catalogue comme les autres opérations. Succès seulement lorsque l'identité exacte et la taille correspondent à la cible et l'ancien nom est absent. Si la vérification échoue : résultat incertain et resélection nécessaire ; aucune inversion automatique par chemin. Un déplacement inverse exige une nouvelle sélection et confirmation.
- L'interface visuelle ne déclenche pas encore ce type. Elle sera intégrée séparément selon la DA validée. Les types renderer restent compatibles avec la commande, sans nouveau contrôle d'effet.

## Preuves à obtenir

Tests automatisés négatifs sur fixtures temporaires Linux (pas d'effet), tests Rust ARM64 Windows natifs sur fixtures temporaires : annulation, déplacement et contenu conservé, collision initiale/tardive, sélection révoquée, dossier interdit, source remplacée/occupée/readonly/hardlink, parent remplacé et racine étrangère. Toute preuve de réussite effective Windows dépend d'une exécution Windows réelle ; le type-check croisé seul n'est pas une validation. Vérifier également médias et permissions ACL sur une cible de test autorisée avant validation finale du ticket.

L'ouverture d'un répertoire avec partage restrictif peut provoquer un refus du noyau lors du déplacement. Ne pas assouplir les protections contre le remplacement d'identité ou la conversion en reparse pour "faire fonctionner" le déplacement ; si le test Windows échoue, garder la fonction fail-closed et analyser cette incompatibilité.

Référence technique : [FILE_RENAME_INFORMATION](https://learn.microsoft.com/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information).


## Résultat Windows observé — BLOQUÉ, NE PAS FUSIONNER

- [Run 51616064405](https://github.com/LylianMichel/DiskForge/actions/runs/51616064405) : Linux vert ; compilation conditionnelle du test Windows échouée E0425, référence source manquante dans le scénario de destination remplacée. Corrigée dans `8fac5d23cd8f39e094b4ecaf9ccf96d59c231e2b`.
- [Run 51616790484](https://github.com/LylianMichel/DiskForge/actions/runs/51616790484) : le code natif compile sur Windows, les refus et les autres opérations passent, mais le test positif du déplacement renvoie `uncertain` plutôt que `applied` (7/8 pour le fichier de tests).
- [Run 51617138145](https://github.com/LylianMichel/DiskForge/actions/runs/51617138145/job/159543573639) : Linux vert, Windows confirme l'erreur système 32 (ERROR_SHARING_VIOLATION). Le programme n'effectue ni copie-suppression, ni nouvel essai. L'API documentée ouvre le dossier cible avec un accès d'écriture interne, incompatible ici avec le partage restrictif. L'assouplissement de ce verrou pourrait ouvrir une fenêtre de mutation des métadonnées/points de reparse et n'est pas accepté sans preuve indépendante.

Le succès du déplacement reste non démontré : **fonction indisponible dans la production, PR draft non fusionnable**, ticket #108 non clôturable au titre de cette fonction. Le test d'effet réel positif est maintenu, pas ignoré ni transformé en test de refus. En cas de retour incertain, les nouvelles assertions vérifient en plus la préservation des fixtures. La création, le renommage et la copie déjà intégrés ne sont pas remis en cause par ce blocage.

Prochain travail : étudier une primitive de déplacement qui garantit une cible scellée par handle, aucun reparse/replacement possible et un accès compatible au noyau ; tester cette preuve sur NTFS réel avant réactivation. Ne jamais contourner par chemin absolu, droits élevés, partage assoupli non démontré, ni mutation destructive.
