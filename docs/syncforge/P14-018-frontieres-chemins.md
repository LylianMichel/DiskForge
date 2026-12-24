# #155 — P14-018 traversées et alias (préparation sécurité partagée)

Le contrôle lexical est répété au destinataire simulé après deux messages complets et avant de construire `ExchangeResult`. Réemploie les noms validés #141 et le scope exact #145 (share/device/folder opaques et génération). Chaque préfixe de noms relatifs est comparé en forme prudente ; un autre littéral de préfixe de même casse normalisée (y compris `Dossiers/a` contre `dossiers/b`) est refusé. Un fichier ancêtre d'un descendant sur l'autre côté est refusé. Le diff #154 conserve ses contrôles défensifs. Aucun chemin wire n'est joint à un root OS, résolu, décodé ou ouvert.

Tests byte boundary : parent, point, absolu/UNC/drive-relative/ADS, séparateurs, noms réservés DOS, alias court ~, formes encodées, trailing dot/espace, caractère directionnel/bidi/contrôle, Unicode combinant et libellé vide refusés ; précomposé latin `épreuve` valide sur fixture. Scope étranger et message hostile ne remplacent pas une observation acceptée, et la session reste capable d'accepter ensuite le vrai jeu fictif. Préfixes ambigus et ancêtre fichier entre deux manifestes empêchent la construction du plan.

Restriction Unicode volontaire (ASCII + latin-1 précomposé conservateur), pas une normalisation NTFS ni preuve d'identité Windows. Les chemins natifs, liens sortants, reparse, hardlinks, volume/ACL et TOCTOU nécessitent le moteur DFU-006/#151, handles locaux et consentements réels réévalués avant effet. Aucune opération réelle autorisée, lecture/suppression/écriture/réseau/IPC ; revue DEVELOPPEUR obligatoire avant #156/#157, PENDING.

## Périmètre de branche préparatoire

La copie de projet est exclusivement test-only sous `crates/diskforge-native/tests/support/syncforge_protocol/`, via `tests/syncforge_protocol_preparation.rs`. Les preuves historiques du harness privé sont distinctes de la validation de cette branche. Rejeu ciblé : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Aucun module runtime, nouveau crate, transport, TLS, IPC, consentement ou autorité. Les gates restent PENDING.
