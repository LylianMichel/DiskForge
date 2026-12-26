# #160 P14-022 — blocs bornés (simulation)
S18 P0 PARTAGÉ, dépend #159/#157. Géométrie offset/size, labels SHA256 synthétiques, couverture totale, 1MiB et 256 blocs/fichier alignés S17 wire.rs à la date du relevé (futur intégration importer les mêmes constantes/BlockEvidence). Le moteur P07 #26 pourra écrire par 64KiB internes, pas un second moteur; aucune écriture ici. Quota synthétique et checked arithmetic, duplicate identique idempotent, contradiction/refus, pause/reprise plan/génération et nouvelle observation fixture. 3/3 tests ciblés. Aucun payload, vrai hash, fichier, socket, transport, permission ou capacité. Résultat EligibleFixtureOnly est un signal mock, jamais un droit. Une reprise réelle requiert révocation/identité/politique/partiel/racine/volume revalidés, acceptation bytes et journal vérifiés.


Préparation test-only : `crates/diskforge-native/tests/support/syncforge_transport_mock/` dans le même runner fixture S17/18. Contrats S15 réutilisés, limites S17 importées, aucune nouvelle permission, socket, transport ou crypto. Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Les résultats historiques du harness privé ne sont pas une preuve native Windows ni une validation de cette branche. PENDING.


## Preuve additive des octets (toujours test-only)

`block_payload_fixture.rs`, enregistré uniquement dans le harness de tests S18,
réutilise `BlockPlan` et `ReceiptLedger`, les limites S17 importées et la taille
du buffer du moteur partagé (`diskforge_native::transfer::BLOCK_BYTES`, 64 KiB).
Les octets sont lus par un véritable trait Read de mémoire synthétique, avec
lectures courtes observables. Les empreintes SHA-256 sont calculées sur les
octets réels ; le plan et l'empreinte finale attendue proviennent d'une fixture
indépendante. Le hash cumulatif ne progresse qu'après vérification du bloc
et de son reçu ; le résultat final exige tous les blocs, EOF exact et le hash
indépendant. Les identifiants/générations/scope restent des fixtures, jamais
une authentification. Une erreur rend le vérificateur terminal ; aucune
reprise automatique, donnée persistée ni effet.

Cinq tests ciblent : >1 MiB et lectures courtes bornées, quota et trame
inadéquate/rejeu/fixture non éligible sans lecture, troncature/corruption/
suffixe/hash final indépendant, annulation avant et pendant la lecture,
interruption synthétique et fichier vide. Le moteur partagé P07 possède
déjà ses propres tests d'écriture/annulation/partiels ; ce candidat ne
duplique aucune écriture ou publication et ne fait aucun appel vers un chemin,
fichier, transport, socket, IPC, cache ou capability. Aucune opération réelle.

Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
--test syncforge_protocol_preparation p14_022_`. Les portes #157/#158/#159 et la
revalidation native de chaque effet restent bloquantes ; pas de GO #160.
