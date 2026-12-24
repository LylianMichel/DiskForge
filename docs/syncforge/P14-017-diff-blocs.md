# #154 — P14-017 diff et blocs manquants (dry-run fixture)

Le diff consomme uniquement `ExchangeResult` #153 (deux manifestes complets, même share, contexte/méta consentement fictif). `PreviewPlan` expose pair/générations/révision, candidats, conflits, refus, estimation et `no_effect=true/can_apply=false`. Aucune lecture, écriture, réservation d'espace, transfert, suppression ni action OS. Aucun plan n'est exécutable.

- Même type/taille/hash connu = zéro transfert malgré version/date différente. Dossier identique = zéro.
- Nouvelle entrée de la source autorisée → intention d'ajout fictive ; direction opposée → refus, jamais suppression ou déplacement. Deux types différents ou hiérarchie incompatible → conflit.
- Relation de base synthétique unilatérale → **revue de version distincte**, jamais écrasement. Base inconnue/divergente ou ID version contradictoire → conflit. Les deux originaux sont préservés ; aucune mise à jour automatique de base commune.
- Blocs manquants calculés uniquement sur géométrie contiguë et labels synthétiques validés : comparaison offset/taille/label exact. Si destination absente dans manifeste complet, blocs source connus sont manquants ; si index bloc inconnu, `missing_blocks=None` (pas zéro), estimation conservatrice fichier entier. Hash complet différent mais tous blocs identiques → conflit. Le réemploi de blocs d'une autre copie nécessitera preuve/autorisation native, pas promis par ce prototype.
- Quota d'estimation borné, addition vérifiée ; dépassement refus explicite, pas de purge. Alias casse ou hiérarchie incompatibles ne deviennent pas candidats (#155 renforce le refus du message/scope).

Tests sur deux indices synthétiques : égalité zéro, ajout/direction/quota, bloc manquant, divergence et évidence contradictoire. Pas de preuve réseau, cryptographie, écriture/annulation réelle, ni transfert sur la cible.

## Périmètre de branche préparatoire

La copie de projet est exclusivement test-only sous `crates/diskforge-native/tests/support/syncforge_protocol/`, via `tests/syncforge_protocol_preparation.rs`. Les preuves historiques du harness privé sont distinctes de la validation de cette branche. Rejeu ciblé : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Aucun module runtime, nouveau crate, transport, TLS, IPC, consentement ou autorité. Les gates restent PENDING.
