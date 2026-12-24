# #156 — P14-019 recette V0.2 — **PENDING / aucun GO**

Responsable DEV. Dépend de #155 et porte #151 (non validées réellement). Le critère officiel est « deux arbres identiques produisent zéro transfert; messages invalides rejetés ». Le test pur démontre zéro **intention de transfert** pour deux manifestes artificiels égaux, pas un transfert natif ni une synchronisation.

## Preuves préparatoires

- Commit **local** de préparation #155 : `40f510a7e1a689f9b78b2ac194b5112d5a04ff86` (pas une branche GitHub ni un candidat intégré). Harness séparé hors produit importe les sources préparatoires #141 (SHA-256 `310e7f587beeb56bc638c5d0d008e679a25a4593442faacd46f32ca8aa9ef8fe`) et #145 (SHA-256 `4a06a75f49dae9dacee972621e483dc37dbf7c4713bee35853bad4982671854b`) ; Rust 1.100.1, Linux x86_64. Aucun IPC ou permission ajouté.
- Commandes réellement exécutées : `cargo test --locked --offline --manifest-path harness/Cargo.toml` à chaque lot #152–155 (harness isolé ; logs conservés). Résultat final #155 : **18/18** tests réussis, dont 3 tests source #145 et 15 S17, zéro échec. Aucun accès disque réel du module ni transport ; seuls compilation/tests de données artificielles en mémoire.
- #152 JSON version 1 strict, malformed/unknown/version/refus de preuves, blocs bornés ; #153 pair/share/device/folder/direction/nonce/gen/policy/fingerprint fictifs, replay/stale/partial/permission refusés ; #154 égalité zéro, blocs estimés, quota, direction, conflit base et version contradictoires ; #155 traversées, alias/préfixes et hiérarchie croisée rejetés avant plan. Aucune action, relecture ou suppression distante, ni ACK de publication.
- Pas de vrai hash de fichier, fingerprint de clé, preuve de TLS/authentification, réseau, appareil ou dossier utilisateur. La syntaxe Unicode prudente n'est pas une validation Windows exhaustive ; les handles/identités/ACL/réanalyses, index/watcher #151, révocation durable et consentements réels restent non prouvés.

## Recette DEV nécessaire

- [ ] Confirmer intégration exacte #151, versions des contrats et politique scope/direction.
- [ ] Relire les menaces, limitations noms/casse/Unicode, messages hostiles, quotas, lineage et nonces.
- [ ] Rejouer les tests sur arbre GitHub exact et l'environnement cible autorisé (données de test exclusivement fictives) ; prouver zéro intention identiques et refus des invalides, aucune E/S non autorisée.
- [ ] Décider Go/No-go explicite et documenter les preuves/limites. Ne pas taguer/fermer #156 ni autoriser #157/#158 avant confirmation développeur.

**PENDING**. Aucun tag, push, PR, fusion ou clôture dans cette préparation.

## Périmètre de branche préparatoire

La copie de projet est exclusivement test-only sous `crates/diskforge-native/tests/support/syncforge_protocol/`, via `tests/syncforge_protocol_preparation.rs`. Les preuves historiques du harness privé sont distinctes de la validation de cette branche. Rejeu ciblé : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Aucun module runtime, nouveau crate, transport, TLS, IPC, consentement ou autorité. Les gates restent PENDING.

### Rejeu exact préparatoire sur la chaîne S16→S18

Arbre local parent de préparation #155, tree `25abeca33fe9c68364fded2c2680402481bb2ff1` : 15/15 tests du runner unique `syncforge_protocol_preparation` réussis, Linux x86_64 Cargo verrouillé/hors ligne. Documentation seule à ce stade, sans nouveau build ni validation native réelle. Gates PENDING, aucun GO.
