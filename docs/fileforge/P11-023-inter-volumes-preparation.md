# #111 P11-023 — Manifestes et scénarios de panne synthétiques

Dépend #110 et #107 ; PENDING. Réutiliser P07 #25–29 et #83 : sélection et
confirmation natives, partiel exclusif, progression par blocs 64 Kio,
comparaison taille/hash, journal, source intacte. Aucune opération
réelle dans ce prototype. Les aliases de volumes et les empreintes des
recettes sont fictifs/déterministes ; SHA réellement calculés en mémoire
pour les recettes, pas lus depuis fichiers ou disques.

`tests/fixtures/p11_023_manifest_synthetic.json` contient 5 recettes (vide, « abc », un bloc
0x5a, un bloc+1 octet 0xa5, sentinelle ASCII « existing »). Les tests
réels à venir doivent recréer uniquement fixtures temporaires autorisées
et mesurer hashes des fichiers effectivement créés avant/après, pas croire
les seules valeurs du manifeste. Deux alias de fixture ne démontrent
pas l'existence de deux volumes physiques.

| Injection future | Conservation / résultat exigés |
|---|---|
| Même volume, identité inconnue ou incohérente | Refus de preuve inter-volume |
| Cible existe avant plan, ou cible initiale indisponible | Refus, aucune substitution |
| Source change mais même longueur / hash différent | Refus, ne pas annoncer source préservée |
| Espace insuffisant avant copie ou erreur d'écriture après un bloc | Aucun résultat publié, source et cible préexistante intactes, partiel sous contrôle |
| Annulation avant ou pendant copie | Idempotence/refus, partiel non final, état explicite |
| Empreinte partiel différente après copie | Ne pas publier |
| Nouvelle collision après vérification | Partiel vérifié non publié, cible concurrente intacte |
| Crash/erreur journal avant ou après publication | Résultat ambigu nécessitant revue ; aucune relance automatique |
| Publication réussie | Distinction publication + preuve du hash attendu de la cible + source intacte + journal durable, copie ≠ déplacement |

`crates/diskforge-native/tests/p11_023_copy_evidence.rs` est un test-only de classification de preuves injectées, avec vérification SHA-256 des recettes en mémoire.
Elle ne produit aucune preuve native ; même `PublishedCopyObserved` n'est
qu'une conclusion logique sous hypothèses de fixture. Une cible observée
sur une branche non publiée ou un journal incohérent mène à revue. Le
moteur natif doit mesurer identité du volume/objet et empreinte depuis
handles, revalider permissions/collision/état et obtenir consentement
indépendamment du manifeste. Une collision tardive sera testée via
sentinelle sans écrasement dans la future fixture : sa présence ne
prouve pas l'absence de publication par elle-même.

Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_023_copy_evidence`. Aucun test matériel, débranchement, écriture
de données ni suppression réel. L'exécution Windows x64/ARM64 sur
deux volumes distingués et la recette développeur sur support dédié
autorisées restent indispensables. Pas d'usage du D: projet.

## Résultat de préparation local

Linux x86_64, Rust stable 1.100.1 : **6/6 réussis**, formatage vérifié. 6 tests du classificateur, dont cible finale inconnue ; aucune preuve de copie réelle. Les gates et l'intégration restent PENDING.
