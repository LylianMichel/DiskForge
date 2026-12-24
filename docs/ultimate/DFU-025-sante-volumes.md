# DFU-025 • Santé et volumes (Sprint 22, #188)

**Statut : préparation de l'option, OFF ; aucune sonde ou route activée.**
Dépend de #187. La maquette et les tests n'écrivent rien sur le disque, ne commandent pas le matériel et n'exécutent pas d'IPC.

## Liaison et histoire bornée

`link_volume` reçoit le volume de la session, ses associations attestées par le futur adaptateur natif et ses mesures. Une unique association doit relier le volume à un disque dans la même session, avec une seule observation correspondante. Plusieurs volumes distincts peuvent partager le même disque ; aucune somme globale ou inférence de santé n'est calculée.

`VolumeHistory` stocke au maximum 16 observations par instance en mémoire et conserve l'identité du volume, du disque et de la source. Une association perdue, un changement d'identité ou une date invalide efface les anciennes valeurs et invalide définitivement l'instance. Les retours reçus hors ordre sont rejetés ; l'horloge future et une mesure de plus de 15 minutes ne sont pas courantes. Une nouvelle observation inconnue remplace l'état courant (pas de réutilisation d'un ancien sain). Une nouvelle session impose une nouvelle instance ; la future orchestration devra borner aussi le nombre de volumes.

La carte maquette `src/stitch/storageHealth/VolumeHealthCard.tsx` suit les composants/tokens Stitch. Elle est réservée aux fixtures et non montée dans `NativeScreens` : elle affiche la date UTC, °C, pourcentage d'usure consommée, distinction inconnue/obsolète et alertes informatives. Aucune action, notification, réparation ou copie. La santé fournisseur n'est pas une garantie. L'histoire est en mémoire, non persistée et non exportée.

## Points d'intégration ultérieurs

- L'adaptateur doit construire des tokens éphémères à partir d'une association native disque/volume prouvée, pas de lettre, taille ou label. Les espaces dynamiques/virtuels ou multi-disques restent inconnus avant support explicite.
- L'utilisateur sélectionne son périmètre et approuve la collecte ; aucun poll automatique ni élévation de privilèges.
- Le seuil de température d'alerte est le maximum nominal communiqué par le fournisseur, s'il existe ; 100 % d'usure est une indication du fournisseur. Aucune extrapolation ni diagnostic de panne.
- Carte UI à comparer à la DA sur Windows x64/ARM64 après gate. Dispositif absent, refus ACL, changement de lettre et disque replacé, Date UTC, comparaison valeurs réellement mesurées. #187 non validé physiquement = #188 non activable.
- Pas de modification de `FEATURE_FLAGS`, contrats IPC actifs, permissions Tauri, stockage, registre ou données natives.

## Tests

- `cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test dfu_025_volume_health`
- `node --test tests/frontend/volume-health-fixture.test.mjs` après installation npm verrouillée ; données synthétiques seulement.

## Projection préparée du contrat pilote

La nouvelle projection `card_snapshot` ne contient ni token de volume/disque, ni chemin, ni série, ni droit. Elle conserve l'historique borné de 16 observations et distingue courant/ancien/invalide. Elle ne réattribue aucune mesure à un autre volume ou à une autre source. Le pilote Windows IOCTL ne peut produire ici que « inconnu » ou « prédiction de panne déclarée » ; pas d'usure extrapolée. Le seuil nominal est seulement informatif. Une prédiction explicite peut être présentée même sans capteur de température.

`PreparedNativeVolumeHealthCard` reste une **maquette non montée** avec badge « aperçu fictif, option inactive », tests synthétiques uniquement. Aucune commande, capacité, actualisation automatique ou persistance. Le composant historique `VolumeHealthCard` reste limité aux fixtures. Ne pas monter la carte ni annoncer de SMART fonctionnel avant la preuve d'association physique + deadline/annulation + recette standard Windows du #187.
