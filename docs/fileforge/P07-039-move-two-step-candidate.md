# P07-039 — déplacement vérifié en deux étapes : expérimentation

**État : candidate de test, aucune activation ni clôture.** Le diagnostic précédent de renommage direct inter-dossiers (#418 / #506) demeure un refus.

L'accord du propriétaire porte sur un déplacement en deux étapes, pas sur un retrait automatique après une copie.

1. Confirmation de copie : fichier synthétique ordinaire, identité connue (numéro de volume et identifiant fichier), parent NTFS, nom unique ; copie avant publication sur fichier partiel exclusif avec le moteur existant, relecture SHA-256 avant publication, publication sans écrasement par renommage au sein du dossier destination, relecture indépendante de la copie publiée sur un autre handle. Le reçu privé ne donne aucun droit de retrait.
2. Préparation distincte du retrait : relecture des deux fichiers, validation SHA et identités sauvegardées, vérification des parents détenus, expiration du reçu. Handles source et destination ouverts sans suivi de liens, partage lecture seule, source seule avec DELETE.
3. Confirmation séparée du retrait : un refus consomme le reçu et conserve les deux copies. En cas d'accord, revalidation des deux preuves sous les handles, puis disposition par le handle exact de la source (pas de suppression par chemin, pas de réessai ni de fallback). Seul un contrôle d'absence et de la copie intacte retourne le résultat positif.

Les quatre tests Windows synthétiques sont ignorés par défaut et la CI les sélectionne uniquement sur la branche candidate, sur runner GitHub-hébergé. Les fichiers sont générés sous un répertoire temporaire exclusivement créé. Tests : confirmation et annulations, refus de collision, modifications des octets et substitutions à contenu identique de chaque côté, contrôle de lien physique et attribut SYSTEM simulé, refus de nouveaux handles d'écriture ou de retrait pendant la préparation, refus des écrivains déjà ouverts, refus d’un véritable ADS avant copie ou ajouté sur l’un des deux fichiers après copie, réponses de liste de flux tronquées/ambiguës. Aucun fichier système réel, aucune modification du niveau d'accès, aucun test sur PC utilisateur.

## Barrière de refus métadonnées (candidate de test seulement)

À chaque relecture par handle, avant et après le hachage du flux principal, `GetFileInformationByHandleEx(FileStreamInfo)` interroge la liste NTFS dans un tampon initialisé, aligné et borné. Seul un enregistrement exact nommé `::$DATA`, de taille cohérente, sans enregistrement suivant, est admis. Toute erreur d’API, flux absent, inconnu ou supplémentaire, taille incohérente, résultat tronqué/ambigu, attribut différent de NORMAL/ARCHIVE, reparse ou lien physique supplémentaire bloque. Aucune lecture des ADS par l’opération candidate, aucun changement de partage, aucune suppression sur refus. Un nom ADS n'est construit que dans le test synthétique pour générer la preuve adverse et vérifier qu'elle reste intacte.

**Ce contrôle est une observation, pas une barrière atomique contre la création d'ADS**. La documentation NTFS indique que le partage et les oplocks sont maintenus par flux ; le verrou du flux principal ne garantit donc pas l’absence d’un nouveau flux au moment du retrait. La preuve de refus d’un ADS observé n’est pas une preuve d’exclusion de tous les ADS concurrents.

Selon la documentation CreateFile, une ouverture excluant `FILE_SHARE_WRITE` échoue lorsqu’il existe une ouverture/section de mappage en écriture incompatible. Cela soutient l’usage strict existant, mais aucun scénario de section préexistante avec vue survivant aux handles, aucun mappage d’un flux distinct ni toutes les interactions avec les filtres/écritures noyau n’ont été vérifiés ici. Nous ne changeons pas le partage et ne testons pas un contournement. Aucun constat d’absence générale de TOCTOU.

## Limites — pas de preuve générale, no-go runtime

- Le flux principal d'un petit fichier de test est le seul contenu copié et vérifié ; les ADS détectés sont refusés, pas copiés. ACL, propriétaires, attributs étendus, dates, autres métadonnées complexes et sémantique complète de déplacement ne sont ni transférés ni démontrés. Les vues mappées préexistantes, tous les modes de mutation concurrente et les races sur l'ensemble d'une chaîne de parents utilisateur ne sont pas prouvés.
- Seul un même volume NTFS synthétique est utilisé. Aucun transfert inter-volume, périphérique USB, fichier utilisateur, redémarrage, reprise persistante, crash ou comportement de l'interface graphique validé.
- Le retrait NTFS peut être différé jusqu'à la fermeture des autres handles. Un résultat incertain doit rester incertain, sans retenter par chemin.
- Le consentement est **simulé** dans ce test. Il n'existe aucun IPC, route, commande Tauri, drapeau de lancement, droit d'écriture élargi ou activation production.
- Pas de rapprochement à 100 % ni de fermeture du ticket #39 sur ce diagnostic. Une intégration native séparée doit démontrer tous les invariants manquants et obtenir un accord explicite.

Documentation Microsoft :
- [SetFileInformationByHandle](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle)
- [FILE_DISPOSITION_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_disposition_info)
- [FileDispositionInformation](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-fscc/12c3dd1c-14f6-4229-9d29-75fb2cb392f6)
- [FILE_STREAM_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_stream_info)
- [GetFileInformationByHandleEx](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex)
- [File streams — partage par flux](https://learn.microsoft.com/en-us/windows/win32/fileio/file-streams)
- [CreateFile — restrictions de partage](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea)
- [Création d’une section de mappage](https://learn.microsoft.com/en-us/windows/win32/memory/creating-a-file-mapping-object)
