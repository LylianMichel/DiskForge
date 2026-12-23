# P07-025 — Précontrôle des transferts V0.4

**23 décembre 2026 — proposition de décision à valider par le développeur.**
Le sprint doit permettre de copier des fichiers personnels vers un autre dossier local sans perdre la source, même si la destination disparaît. Il ne s'agit pas encore d'une migration d'applications, de jeux ou d'un nettoyage automatique.

## Choix techniques et sources

| Besoin | Solution retenue | Alternatives / limite |
|---|---|---|
| Espace libre | Interroger le dossier destination actuel avec `GetDiskFreeSpaceExW`, valeur disponible pour l'utilisateur (u64). Réutiliser la dépendance windows-sys 0.61 et les contrôles de volumes locaux du scanner. | La valeur globale du volume et le cache de scan ne représentent pas nécessairement les quotas ni le nouvel état. Si l'appel échoue ou la capacité est inconnue, refuser. |
| Collisions | Contrôler le chemin par rapport au dossier choisi, puis utiliser une ouverture exclusive `create_new(true)` pour le fichier de travail. Le test d'existence seul ne réserve pas un nom. | Aucun écrasement, fusion de répertoire ou renommage improvisé. Une collision tardive interrompt l'opération. |
| Publication | Écrire un fichier temporaire identifié dans la destination, synchroniser, relire et comparer taille/hash avant publication. Sur Windows, étudier la publication par handle avec `FileRenameInfo`, remplacement désactivé. | `std::fs::rename` peut remplacer le fichier existant : proscrit. Tester la publication sans remplacement sur le système cible ; si la primitive manque, rester en attente avec la copie temporaire identifiée, ne pas annoncer un transfert terminé. |
| Droits et frontières | Dossiers locaux explicitement sélectionnés, handles de répertoires, ouverture sans suivre les liens ; scanner cap-std/cap-fs-ext existant. Source en lecture seule. | Refuser liens/reparse points, alias, chemins réseau, dossiers système, composants ambigus, chemins imbriqués et identités non vérifiables. Ne jamais demander d'élévation. |

Sources officielles consultées le 23/12/2026 :
- [Microsoft — GetDiskFreeSpaceExW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw) : capacité disponible pour l'appelant, y compris les quotas.
- [Rust — OpenOptions](https://doc.rust-lang.org/stable/std/fs/struct.OpenOptions.html) : création exclusive ; ne pas utiliser truncation.
- [Rust — std::fs::rename](https://doc.rust-lang.org/std/fs/fn.rename.html) : opération susceptible de remplacer une destination.
- [Microsoft — FILE_RENAME_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info) et [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) : refus si la destination existe avec remplacement interdit ; vérifier la compatibilité effective sur les systèmes de fichiers concernés.
- [Microsoft — comparaison des systèmes de fichiers](https://learn.microsoft.com/en-us/windows/win32/fileio/filesystem-functionality-comparison) : tailles maximales et fonctionnalités (flux, ACL, etc.) différentes.
- [Microsoft — reparse points](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/reparse-points) : redirections et attributs à exclure.
- [cap-std 4.0.3 — Dir](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html) : opérations relatives au répertoire ouvert.
- [Rust — File::sync_all](https://doc.rust-lang.org/stable/std/fs/struct.File.html#method.sync_all) : synchronisation des données/métadonnées ; erreur à traiter, pas une garantie absolue contre l'arrachement physique.

## Contrat proposé

1. Simulation sans écriture (destination existante choisie ; chemin final affiché, taille logique connue, espace disponible, collisions et refus). Pour le premier lot, un fichier ordinaire à la fois. Ne pas suivre les liens ni copier les dossiers d'applications installées. Vérifier les particularités NTFS (flux secondaires, fichiers chiffrés, etc.) avant de prétendre conserver intégralement un fichier ; si non pris en charge, refuser ou indiquer explicitement la limitation.
2. Calculer le besoin en octets avec addition vérifiée, en tenant compte de la taille logique et d'une marge pour allocation et métadonnées ; ne pas déduire d'économie due à la compression. Exposer les quantités en u64 côté Rust, contrôler la précision côté IPC. Refuser taille inconnue, dépassement, espace inconnu/insuffisant ou limite de taille du système cible (FAT32 notamment).
3. Recontrôler identités et capacité avant ouverture, et refuser si la source/destination est devenue différente, aliasée ou indisponible. Traiter chaque erreur d'écriture (espace consommé depuis le précontrôle, quota, support débranché, droit). Réutiliser la sélection native et l'annulation ; une lecture bloquante peut retarder l'arrêt.
4. Après confirmation explicite, copier par blocs et publier progression en octets, sans ouvrir la source en écriture. Synchroniser avant vérification. Vérifier que source et copie ont même taille et SHA-256 ; signaler changement de source ou état incertain. Aucune présentation du résultat comme migration achevée tant que la copie finale n'a pas été vérifiée.
5. Conserver la source même après vérification : V0.4 n'autorise aucune suppression automatique. Journal local des états planifié, en cours, interrompu, échec, vérifié, avec identifiant/chemins choisis, taille/hash et erreurs utiles ; aucun contenu des fichiers ou secret dans le journal. Reprise V0.4 = nouveau plan et nouvelle copie après contrôle du journal/partiel, non concaténation aveugle. Ne jamais supprimer ou réutiliser un partiel dont l'identité est incertaine.

## Fixtures et contrôles

Le contrat fictif existant est `tests/fixtures/integrations/transfers.json` (espace/quota, collision, refus, erreur d'écriture, déconnexion, interruption, hash). Le contrôle Python valide uniquement le contrat JSON ; il ne valide pas les API Windows. Les tickets 026–029 devront reproduire les cas avec fichiers synthétiques et erreurs injectées.

| Cas | Résultat attendu |
|---|---|
| Espace disponible pour utilisateur inférieur à la taille, même si le volume affiche plus | Refus avant écriture |
| Capacité inconnue ou limite du système cible dépassée | Refus, pas de supposition |
| Nom déjà présent, y compris collision de casse sur NTFS | Refus, fichier existant inchangé |
| Nom créé après l'aperçu | Création/publication exclusive échoue ; ne rien écraser |
| Source/destination identiques ou aliasées, lien/jonction apparu | Refus |
| Débranchement simulé pendant l'écriture ou quota atteint | Échec journalisé, source identique ; pas de succès |
| Taille égale, empreinte différente | Échec de vérification, source identique |
| Copie validée | Source et destination identiques au contrôle, source conservée |

**Limites actuelles :** note de conception, aucun transfert réel ni mesure de capacité du PC effectué. L'estimation ne réserve pas de place ; une vérification finale du contenu ne garantit pas la permanence des supports. Les métadonnées étendues, la copie de dossiers complets, la migration applicative et la suppression de source ne sont pas validées ici. Vérifier la primitive de publication et le parcours Windows ARM64 sur des données de test ; si non prouvés, laisser la fonctionnalité en mode sûr et documenter la restriction.
