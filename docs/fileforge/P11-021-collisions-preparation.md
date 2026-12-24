# #109 P11-021 — Table collisions (prototype pur, PENDING)

Dépend #108 et #107 ; aucun support de remplacement natif dans #83
(no-replace strict). Cette table couvre les 60 combinaisons 4 demandes ×
3 scopes × 5 observations. Le résultat le plus permissif signifie
« recontrôle natif exigé », jamais une autorisation, un handle ou une I/O.

| Demande | Scope | Observation | Décision |
|---|---|---|---|
| Annuler | tout | toute | Aucun effet |
| Autre cible/nom | tout | toute | Nouveau plan, revalidation et confirmation native requises |
| Remplacer | tout | toute | Indisponible ; ne jamais supprimer puis copier |
| No-replace | périmé | toute | Refuser stale |
| No-replace | inconnu | toute | Refuser inconnu |
| No-replace | live sélectionné | cible inconnue | Refuser inconnu |
| No-replace | live sélectionné | fichier/dossier/autre objet existant | Refuser collision |
| No-replace | live sélectionné | absence constatée | Réévaluer le plan par mécanisme natif exclusivement no-replace ; une collision tardive refuse |

Le scope et l'observation sont des valeurs de fixture, pas des claims
renderer. Avant effet, service de confiance doit vérifier identité,
génération, handles no-follow, absence réelle par primitive exclusive,
volume, permissions, plan/confirmation native. Aucun objet ne doit être
substitué à la cible. Un futur overwrite exige conservation et
récupération du contenu antérieur, décision explicite et tests
interruption/identité ; cette table **ne satisfait pas** ce cas autorisé
réel du ticket. #109 et #112 restent ouverts.

Le modèle est délibérément placé dans `crates/diskforge-domain/tests/p11_021_collision_policy.rs` (test-only), non raccordé à une API de production ou IPC.
Rejeu : `cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test p11_021_collision_policy`. Rien n'est écrit dans les fixtures
de données ni dans un chemin utilisateur.

## Résultat de préparation local

Linux x86_64, Rust stable 1.100.1 : **4/4 réussis**, formatage vérifié. 4 tests couvrant notamment toutes les combinaisons scope/demande/cible ; aucun effet natif. Les gates et l'intégration restent PENDING.
