# P29-017 (#330) — publication NTFS même parent, **expérience sans activation**

Base isolée du staging Windows #440 : `6e29bfd187db26be3f2a5afe5beaf9f760e706d3`.
La CI réelle [51625336940](https://github.com/LylianMichel/DiskForge/actions/runs/51625336940/job/159571093365) a exécuté 13 tests HomeCloud existants et 3 tests de staging NTFS ARM64 (tous réussis) sur le tree `58a445625f004457b170c1a1a369edf9697726e3`. Cela prouve des fixtures SID courant, pas un service déployable.

Le prototype de publication reste uniquement dans le fichier de test Windows existant. Aucun fichier `src/`, ni dépendance, lockfile, IPC, serveur, configuration, droit ou installation modifié.

## Invariants et scénarios

- La capacité privée et les tests #440 ne sont pas affaiblis. Le fichier part est détenu via le handle créé en mode exclusif (pas de partage écriture/suppression), nom interne canonique, taille bornée 16 Mio, revalidation volume, FileIdInfo, nombre de liens, reparse/attributs et DACL. Le hash SHA-256 du flux accepté est comparé à la preuve fournie et à une relecture indépendante, longueur exacte (0 octet inclus). En cas de refus avant publication, le part demeure non publié.
- FlushFileBuffers avant publication ; nom final .blob dans le **même parent**. Vérification absence ; un callback uniquement dans le test permet de créer un fichier de collision entre la vérification et le syscall. Le noyau reçoit la primitive P07 `NtSetInformationFile` / `FileRenameInformation`, RootDirectory NULL et ReplaceIfExists false sur le handle part, aucun chemin ambiant, aucun #418 cross-parent, ni remplacement ni fallback ni copy-delete.
- Réobservation de la cible par handle, même identité, taille, volume, DACL, nlink=1, pas de reparse ni delete pending ; ancien nom absent. Flush du fichier final par le même handle, nouvelle relecture SHA-256 et nouvelle observation du nom, dernière vérification racine/absence part. En cas d'erreur après rename : résultat non confirmé, aucune inversion/suppression par nom. Il n'existe dans ce test aucune métadonnée DB publiant le blob.
- Tests positifs : payload écrit en tranches et fichier vide, preuve SHA, identité conservée, ancien nom absent et octets exacts. Refus : hash erroné, altération même taille et part court ; stage préservé, cible absente. Deux collisions : destination déjà présente puis création effective après le précheck et refus noyau ; les deux identités et contenus sont conservés. Le seeding final est strictement un mécanisme de fixture, jamais appelé par la publication.
- Le helper de renommage dans le test reproduit la primitive NTFS P07 déjà éprouvée pour établir la preuve de ce nouveau cas. Avant toute intégration réelle, factoriser le helper bas niveau partagé avec la copie P07 (aucun second moteur et aucune dépendance circulaire). Les assertions P07 et #440 restent à rejouer.

## Gates

- Contrôle de typage croisé ARM64 réussi en cloud avec `LIBSQLITE3_SYS_USE_PKG_CONFIG=1 PKG_CONFIG_ALLOW_CROSS=1 cargo check --offline --locked --tests --target aarch64-pc-windows-msvc` : métadonnées SQLite uniquement, **pas** de compilation ou exécution native Windows. CI réelle ARM64/x64 doit prouver les tests positifs et négatifs.
- Même un résultat Windows positif ne prouve pas SID de service distinct, ACL/racine de service durable, ADS, journal/pré-réservation PostgreSQL, recovery crash ni durabilité physique du namespace/transaction DB. Des états persistants, une réconciliation vérifiée et une cible VM Windows contrôlée restent requis. Ne pas prétendre avoir activé la fonction, ni fermer #330/#328.
- Aucune suppression de données utilisateur ou test physique sur le PC. Les seuls retraits sont le nettoyage déterministe des fichiers temporaires synthétiques créés par ces tests.

Références : [FILE_RENAME_INFORMATION](https://learn.microsoft.com/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information), [FlushFileBuffers](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers), [CreateFileW write-through](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew).
