# P14-024 / #162 — recette isolée de reprise durable

Base : `9e2ce8737175144795608491bce95db6e027e299`.

## Harnais Rust (à exécuter en CI)
Trois tests parents, et un test enfant volontairement ignoré hors lancement exact :
- Deux processus distincts revendiquent un challenge identique : un seul succès, un refus métier Stale.
- Arrêt avant commit avec vérification prévue de pages SQLite modifiées et du journal ; ancien état conservé, récepteur avancé refusé.
- Arrêt après commit avant réponse ; nouvelle ancre observée avant rejeu, récepteur restauré refusé, consentement frais et révocation persistante.

Source formatée, SHA-256 `8379b86cc13d7147c0b8d85a0dc6705245edd3d351ec7fb1bcd67d9c9fd1d953`.
Rust : NOT_RUN avant CI. Exécuter sur Linux et Windows ARM64 :
```sh
cargo test --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --test sync_owner_anchor_durable -- --nocapture
```

## Expérience de référence distincte
Quatre tests Python/SQLite 3.55.0 sur données fictives ont réussi deux fois dans le cloud : CAS concurrent à deux processus, arrêt avant COMMIT, arrêt après COMMIT avant réponse, restauration cohérente du récepteur avec refus exact de retard et trois empreintes inchangées. Ce résultat ne prouve pas l'implémentation Rust. SHA-256 de la référence : `f4fb3a1ba8af32dd25b821fd6b973e89c6bd6ed5ebf48332ec812f6a5a38c28b`.

## Limites / NO-GO
Aucun transport, droit réel, activation, publication de fichier ni fermeture de #162. Révocation séquentielle seulement. Pas de preuve de résistance au rollback simultané de l'ancre et du récepteur, absence/corruption de l'ancre ou panne électrique. Un autre processus sur le même hôte n'est pas un appareil de confiance indépendant.

- [SQLite transactions](https://www.sqlite.org/lang_transaction.html)
- [SQLite synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous)
- [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html)
