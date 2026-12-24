# P29-015 (#328) — expérience NTFS Windows, **aucune activation**

Base isolée du jalon #344, `9b31f1d1b5c04d204d889a08f21f6066648518f5`.
Le prototype est exclusivement dans `crates/diskforge-homecloud/tests/windows_stage_fixture.rs`, non compilé en production. Aucun changement de `src/`, aucun serveur, aucune nouvelle commande ni publication d'un blob. Il utilise la version de windows-sys déjà dans le lockfile (0.61.2), uniquement comme dev-dependency Windows.

## Objet précis

Prouver les primitives candidates avant de les mutualiser : racine NTFS locale avec ACL durable, DACL protégée à propriétaire SID du token courant et un ACE exact (fixture), ouverture no-follow, handle et identité FileIdInfo, taille/liens/delete pending/attributs, génération de noms internes stricts, NtCreateFile relatif FILE_CREATE, pas de partage écriture/suppression, écriture de quelques octets synthétiques avec FlushFileBuffers, réobservation nom/handle et ACL. Le prototype refuse ID invalide, limite > 16 Mio, collision, DACL permissive et hardlink. Il vérifie l'absence de changement d'une sentinelle par un lien symbolique fictif (le runner doit permettre la création du lien ; sinon résultat non démontré).

Les tests créent chacun une racine privée temporaire, au moyen d'un descripteur explicite, et ne suppriment que leurs fixtures connues. Aucun chemin ou fichier du client, aucun compte, service ou ACL système réels ; aucun pilote, élévation ou installation.

## Gates qui demeurent ouverts

- Rust cross-check ARM64 = vérification de typage seulement. Exécution réelle CI Windows ARM64 et x64 nécessaire. Test SID courant ne démontre ni compte service distinct ni refus d'un autre SID OS : VM dédiée et autorisée, DACL et permissions compte service/ancêtres à valider. L'ouverture de racine à partir d'une fixture nouvelle n'est pas le provisionnement sécurisé d'un répertoire de service existant.
- Aucun test de réconciliation durable, flux HTTP, PostgreSQL, TLS LAN, reprise après crash ou publication finale. Le code de stockage de production reste Linux-only et l'UI dormant. Test slice synthétique ne constitue pas un moteur de flux (le moteur existant HomeCloud doit être mutualisé). Validation des flux par SHA-256, ADS, journal, quotas, races et reprise à compléter.
- Ne pas réutiliser le déplacement inter-dossiers #418 bloqué. La publication future est un simple renommage dans le même parent privé via primitive P07 documentée `NtSetInformationFile`, no-replace, avec flush/revalidation. Elle doit être prouvée avant intégration en réutilisant le helper commun, puis journal durable et tests crash séparés. Aucune suppression, copie-suppression, relâchement des partages ou fallback ambigu.
- Toute erreur API/privilège/reparse/ACL/volume entraîne un refus, et une erreur de test doit rester visible. Pas de clôture #328 ni GO production à partir de cette expérience.

Références : [NtCreateFile](https://learn.microsoft.com/windows/win32/api/winternl/nf-winternl-ntcreatefile), [FileIdInfo](https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_id_info), [GetSecurityInfo](https://learn.microsoft.com/windows/win32/api/aclapi/nf-aclapi-getsecurityinfo), [volume handle](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-getvolumeinformationbyhandlew), [FileFsDeviceInformation](https://learn.microsoft.com/openspecs/windows_protocols/ms-fscc/616b66d5-b335-4e1c-8f87-b4a55e8d3e4a), [FlushFileBuffers](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers).
