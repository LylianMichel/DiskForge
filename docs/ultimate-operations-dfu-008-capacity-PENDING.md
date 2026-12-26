# DFU-008 (#83) — Couverture des pannes de capacité

État initial audité sur dev `8254883b2269a162c2b37f3e9ac31919fb226488` :

| Critère | Preuve de code déjà présente |
|---|---|
| Réutilisation du moteur de transfert | PR #221 : façade native, permis exclusif, plan et journal existants ; copie vérifiée seule |
| Collision | `insufficient_space_and_preexisting_collision_never_write_or_delete` et `late_collision_is_refused_after_copy_and_retains_verified_part` |
| Préflight espace | Refus avant création ; disponible factice, non une réservation |
| Écriture partielle | `injected_quota_failure_reports_only_accepted_bytes` : erreur déterministe du writer borné, pas un vrai volume plein |
| Crash processus | `abrupt_child_termination_preserves_uncertain_journal_and_source` : arrêt forcé du seul libtest enfant dédié aux points copying/verified, puis relecture du journal et des fixtures |
| Après publication | `successful_verified_copy_and_crash_after_publication_are_distinct` : panic synthétique après publication de fixture, pas une panne OS |
| Tâche récupérable | Relecture conservatrice needs_review/failed/interrupted/verified_unpublished ; jamais relance ou suppression automatique |

Les deux nouveaux tests passent par le moteur de copie et l'orchestration
du journal existants, sans modification de production :

- Injection `StorageFull` à la revalidation de reprise, après un bloc
  réellement écrit (64 Kio). Le reste n'est pas copié, aucun hash complet
  n'est déclaré : failed, partiel conservé, aucun fichier final.
- Injection `StorageFull` par le publisher de fixture après copie et
  réelle relecture SHA-256, journal verified déjà écrit. Aucune
  publication tentée : verified_unpublished, partiel complet conservé.

Dans les deux cas, deux réouvertures du journal durable SQLite reproduisent
l'observation et le nombre exact d'octets connus; examen manuel nécessaire,
origine et sentinel inchangés, pas de réécriture/suppression/reprise.
Les seuls fichiers manipulés appartiennent à des répertoires synthétiques
temporaires créés exclusivement par le test. Aucune modification de volume,
permissions, quota OS, support physique, ni accès aux données utilisateur.

Commande ciblée, exécutée par les suites Rust natives CI Linux/Windows :

```sh
cargo test --release --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::operations::tests::capacity_faults
```

Pas de résultat revendiqué avant observation des logs exacts de la PR.
Ces deux erreurs sont injectées aux frontières de contrôle et publication,
pas des erreurs de disque réellement plein. Un vrai test borné sur volumes
fictifs séparés (dont saturation, crash après publication exclusive native,
récupération manuelle avec vérification d'intégrité) reste à planifier et
autoriser avec le développeur; aucun test de saturation ici. Le raccordement
des opérations, #81 et la validation développeur sont des prérequis distincts.
Le ticket #83 reste ouvert.

## Recette sur deux volumes virtuels NTFS réellement exécutée (26 décembre 2026)

Le scénario précédent injectait `StorageFull` ; il reste utile pour les
frontières déterministes. Depuis, la recette indépendante dédiée au
runner GitHub-hosted Windows ARM64 a reproduit la véritable erreur
Win32 112 sur deux images VHD dynamiques neuves de 128 et 256 Mio,
sans remplir le volume hôte (plafond backing 512 Mio, marge hôte 2 Gio
minimum, écritures et durée bornées). Autorisation explicite du développeur
pour ce périmètre cloud isolé le 26 décembre.

Preuve source : commit `e837dc9a095c7721446d6f195ee269255b88c560`,
[run 51946162637](https://github.com/LylianMichel/DiskForge/actions/runs/51946162637),
job 160607516737, SUCCESS. Les sorties attestent :

- `VHD83_TWO_DISTINCT_ATTESTED_NTFS_IMAGES_128_256_MIB`
- `VHD83_REAL_ENGINE_WIN32_112` et `VHD83_REAL_JOURNAL_WIN32_112`
- `VHD83_REAL_FULL_PREFLIGHT_REFUSED` (deux cas)
- `VHD83_NEW_CONSENT_AFTER_FULL_NATIVE_COPY_SHA_COLLISION_REFUSED`
- `VHD83_NATIVE_PAUSE_RESUME_CANCEL_NEW_CONFIRMED_PLAN`
- `VHD83_REAL_NATIVE_RENAME_CHILD_KILL_UNCERTAIN_RECOVERY`
- test `vhd83_capacity_and_crash` : 1/1 réussi
- `VHD83_ATTESTED_IMAGES_DETACHED_AND_REMOVED_INVENTORY_UNCHANGED`

L'origine et les témoins synthétiques sont préservés, la nouvelle copie
est vérifiée après un nouveau plan et la journalisation historique reste
inchangée. Aucun écrasement, aucune reprise automatique, aucune mutation
d'un disque physique ; seul le processus enfant dédié est terminé après
rename natif et avant écriture terminale du journal. En cas d'identité
incertaine, le script refuse toute initialisation/formatage/détachement
non attesté. Aucun changement de permission, aucune activation de service,
pas d'accès à un PC utilisateur. Il ne s'agit pas d'une coupure électrique
matérielle, d'une qualification disque physique ou d'un test des futures
opérations destructives. La recette est ignorée par défaut, le workflow
est limité à la branche de test exacte et ne tourne pas sur dev/main.
Les preuves de cette recette sur le SHA source ci-dessus et la CI
d'intégration finale sont des observations distinctes.
