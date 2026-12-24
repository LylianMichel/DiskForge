# DFU-024 • Étudier et normaliser la santé disque (Sprint 22, #187)

**Statut : préparation de l'option, OFF ; aucune sonde native active.**
Dépend de #186 (GO DEV en attente). Ce ticket ne remplace ni le scan P07 ni les informations de capacité du volume.

## Sources et choix

Documentation Microsoft Learn vérifiée le 24/12/2026 :

- [MSFT_Disk](https://learn.microsoft.com/en-us/windows-hardware/drivers/storage/msft-disk) : code d'état de santé du disque ; un disque peut aussi être virtuel.
- [MSFT_DiskToStorageReliabilityCounter](https://learn.microsoft.com/en-us/windows-hardware/drivers/storage/msft-disktostoragereliabilitycounter) : association CIM explicite entre un disque et son compteur.
- [MSFT_StorageReliabilityCounter](https://learn.microsoft.com/en-us/windows-hardware/drivers/storage/msft-storagereliabilitycounter) : température actuelle et plafond nominal en °C, usure en % consommé, données dynamiques. Un DeviceId associé à MSFT_Disk correspond à son numéro courant, pas à une identité durable.
- [Get-StorageReliabilityCounter](https://learn.microsoft.com/en-us/powershell/module/storage/get-storagereliabilitycounter) : possibilité de référence manuelle, en lecture, via l'objet Disk/PhysicalDisk.
- [Get-PhysicalDisk](https://learn.microsoft.com/en-us/powershell/module/storage/get-physicaldisk) : inventaire des fournisseurs de stockage.

Le futur adaptateur doit lire localement le fournisseur de stockage Windows, namespace Root\Microsoft\Windows\Storage, par une association CIM attestée, sans methode de modification. Le résultat est **l'état déclaré par le fournisseur**, pas une certification SMART exhaustive ni une prédiction de panne. Le fournisseur peut ne rien retourner pour un NVMe/SATA/USB, un contrôleur RAID, un disque virtuel ou sans permission ; ces cas restent inconnus. La disponibilité sous compte standard n'est pas établie sur les machines physiques.

Ne pas installer de pilote, démarrer une tâche, demander l'élévation, appeler les APIs ATA/NVMe brutes, ni changer les permissions. Ne jamais envoyer de numéro série, chemin matériel, nom d'hôte ni erreur brute. Aucun mécanisme de maintenance, réparation, remise à zéro ou action automatique. Limiter les données à un token éphémère, date UTC, provenance, état et compteurs documentés.

## Contrat préparé

`diskforge_domain::storage_health::normalize_read` consomme exclusivement une observation typée. L'adaptateur doit prouver l'association à l'objet physique dans la session ; un numéro de disque, une lettre et un label isolés ne suffisent pas. Aucun système n'est sondé par ce module.

- 0 : sain déclaré seulement avec observation horodatée, association vérifiée et compteur exploitable.
- 1/2 : avertissement/mauvais état déclarés dans les mêmes conditions.
- Tout autre état, permission refusée, disque absent, source inconnue ou valeurs non exploitables : inconnu, jamais « sain ».
- Température 1–125 °C (filtre de plausibilité conservateur propre à DiskForge, pas seuil de panne officiel). Le zéro ambigu, 255 et valeurs extrêmes sont omis.
- Usure 0–100 %, aucune conversion en durée de vie restante. 0 % n'est pas une preuve suffisante seule ; 100 % signifie limite d'usure estimée atteinte. Température max n'est pas une mesure courante.
- Ne pas inférer un état de santé global à partir de la seule température ou de l'utilisation du volume.

## Gate développeur à venir

1. Autoriser la lecture native en distinguant compte standard de compte admin ; relever disponibilité (sans réélever en cas d'accès refusé).
2. Sur les disques physiques choisis, comparer des mesures avec la référence Microsoft en lecture uniquement. Tester SSD SATA, NVMe, HDD, périphérique USB qui ne remonte pas les compteurs ; absence de matériel = non vérifié.
3. Vérifier association disque/compteur et invalidation après disparition/réapparition. Jamais de rapprochement à partir de la taille seule ou d'un numéro réutilisé.
4. Captures/valeurs expurgées et datées : comparer mesures, unités, réponse aux erreurs, provenance.
5. Le vrai adaptateur Windows, ses délais, annulation et sécurisation restent à implémenter après preuve ; aucune activation dans cette branche.

Tests purement synthétiques : `cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test dfu_024_health_normalization`.

## Tranche native expérimentale non activée

Les contrats CIM ci-dessus sont conservés sans branchement. Le prototype `storage_health_probe` est compilé exclusivement avec `cfg(test)` (Windows compris) et utilise les [requêtes de propriétés de stockage](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-ioctl_storage_query_property), [descripteur de température](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-storage_temperature_data_descriptor), [informations de capteur](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-storage_temperature_info) et [prédiction de panne](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntddstor/ni-ntddstor-ioctl_storage_predict_failure) documentés par Microsoft. Source distincte `WindowsStorageIoctl`, pas un résultat CIM.

- Le type de handle physique attesté reste scellé (aucun constructeur, aucune invocation). Pas d'ouverture de périphérique, de sondage, de scan, de commande brute fournisseur, d'écriture, de changement de seuil, d'élévation, de service ou IPC. Aucune lecture physique dans CI.
- Le descripteur est lu comme des octets bornés (au plus 16 capteurs, taille/version/longueur exactes), un seul index 0 accepté. Les valeurs 0/invalides sont écartées. La température est celle du capteur déclaré ; pas de moyenne, pas de diagnostic global.
- `PredictFailure` non nul est un avertissement explicite ; zéro ne signifie **jamais** sain. Erreur, absence, permission refusée, taille invalide, absence de preuve ou horodatage invalide ne deviennent jamais sains. Les octets privés du pilote ne sont ni décodés ni exportés. Aucun compteur d'usure n'est déduit de ces IOCTL.
- La liaison physique et une durée maximale d'I/O annulable ne sont pas prouvées. Le code de requête synchrone est **intentionnellement inatteignable** et ne doit pas être activé avant résolution de ces deux gates ; aucune mesure réelle n'est annoncée. Comparaison PC standard, SSD/HDD/USB et comportement pilote requis par DEV.
