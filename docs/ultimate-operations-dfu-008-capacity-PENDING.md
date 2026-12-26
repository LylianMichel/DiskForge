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
