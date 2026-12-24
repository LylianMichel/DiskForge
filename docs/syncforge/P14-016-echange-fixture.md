# #153 — P14-016 échange strict en mémoire (préparation)

Réemploie `FixtureShareScope/FixtureObservation` exacts #145 et `FixturePair` #141, pas d'identité/racine physique ni nouveau service. Le contexte de fixture est construit explicitement hors wire : pair, deux appareils/racines opaques distincts, direction, consentement aux échanges metadata, permission de **prévisualiser** l'intention send/receive, étiquettes fingerprint et nonces attendus distincts, générations d'autorisation/index et révision de politique. Ces valeurs sont des corrélations artificielles et jamais une autorisation réelle.

`accept_fixture` ne reçoit que des octets de fixture ; la version, forme, scope, ID, destinataire, fingerprint/nonce attendus, génération et politique doivent correspondre. Manifeste incomplet, refus, scope étranger, données périmées, mauvais nonce et doublon/replay dans la session sont refusés avant mutation d'état. Une observation acceptée ne peut être remplacée. `finish` exige les deux côtés complets. Aucun ACK, réseau, stockage, cryptographie ou transfert ; capacité `can_apply=false`.

Le replay est bloqué dans ce contexte mémoire uniquement ; génération cryptographique des nonces, authenticité/expiration/révocation durables et TLS reconnus relèvent du futur #158–163 et de la revue. Les permissions synthétiques n'autorisent ni lecture ni mutation. Tests harness pur : échanges deux sens d'arrivée, scope/nonce/replay/fingerprint/stale/partial, permissions et direction, préservation de l'état. Gates #151 et #157 PENDING.

## Périmètre de branche préparatoire

La copie de projet est exclusivement test-only sous `crates/diskforge-native/tests/support/syncforge_protocol/`, via `tests/syncforge_protocol_preparation.rs`. Les preuves historiques du harness privé sont distinctes de la validation de cette branche. Rejeu ciblé : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Aucun module runtime, nouveau crate, transport, TLS, IPC, consentement ou autorité. Les gates restent PENDING.
