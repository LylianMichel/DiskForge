# P14-024 — Contrat expérimental de reprise côté propriétaire (#162)

## Périmètre

Spécification exécutable isolée, sans dépendance externe ni modification de l'application. La reprise n'accorde aucun droit à partir du seul état du récepteur. Un propriétaire indépendant doit conserver un état monotone, vérifier l'identité, les droits et la version de la source, puis autoriser une nouvelle tentative explicitement et atomiquement.

Le modèle distingue la génération de reçu et le nombre de blocs (blocs natifs de 64 Kio). Il n'assimile pas ce contrat au découpage du protocole TLS de #593.

## Contrat testé

- Le transfert, le périmètre propriétaire, les empreintes des pairs, la version de source, le plan et l'époque d'autorisation forment la liaison.
- Le propriétaire confirme la liaison et le préfixe durable observé indépendamment ; la preuve du récepteur seule ne suffit pas.
- Un challenge puis une tentative sont consommés une seule fois ; un CAS exact, une clôture d'incertitude et un compteur de clôture monotone empêchent la réutilisation d'une tentative.
- Toute tentative courante refusée consomme son autorisation ; aucun rattrapage avec le même jeton. L'état confirmé du préfixe ne change pas sur refus.
- Un écart entre les deux observations, une indisponibilité, une révocation, une autorisation insuffisante ou un débordement entraînent un refus sûr. Aucun effacement ni troncature automatique.

## Résultat reproductible

Windows ARM64, Rust 1.100.1, MSVC ARM64, révision de référence `b16f8899002b573561cc7bbcc5666517fbf76c9e`. Formatage rustfmt vérifié ; compilation autonome réussie ; 5 tests réussis, 0 échec, 0 ignoré. SHA-256 du fichier Rust formaté : `f544741569e8e297eb0a732208e815b93586fcc38bdada5a9aaa89d0aa70c6f6`.

```text
p14_024_owner_contract_competing_claims_and_fence_replay ... ok
p14_024_owner_contract_lost_ack_and_receiver_restore_fail_closed ... ok
p14_024_owner_contract_lost_claim_response_and_restart_fences ... ok
p14_024_owner_contract_mismatch_decline_and_overflow ... ok
p14_024_owner_contract_revoke_unavailable_and_binding_changes ... ok
```

Commande de reproduction à la racine du dépôt : `cargo test --locked -p diskforge-homecloud --test sync_owner_anchor_contract`. Le harnais a aussi été exécuté directement avec `rustc --edition=2021 --test`. La CI GitHub reste requise.

## Limites / NO-GO du jalon

Le CAS, les empreintes, la synchronisation durable et l'authentification sont **modélisés**, non implémentés par ce harnais. Les interleavings sont séquentiels et symboliques : ils ne prouvent ni concurrence réelle, ni durabilité indépendante après redémarrage, ni transport, ni authenticité d'une autorisation, ni publication native. Une restauration cohérente de l'état propriétaire et récepteur reste hors de l'hypothèse de confiance. La perte d'une réponse impose une nouvelle observation, sans reprise automatique ni destruction du préfixe.

À démontrer avant clôture : stockage propriétaire indépendant protégé contre restauration, preuve de préfixe depuis une source authentifiée, remplacement/relance des processus et révocation réelle, reprise sur la cible sans corruption, et intégration native. Aucun accès réseau, fichier utilisateur, changement IPC, permission ou activation du transport dans cette PR. #162 reste ouvert ; aucun tag ni décision GO.
