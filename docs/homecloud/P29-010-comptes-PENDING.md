# P29-010 (#323) — comptes locaux et Argon2id

Sous-crate bibliothèque `crates/diskforge-homecloud` dans le même dépôt,
sans service réseau ni second desktop. Authentification réelle par appels
directs et deux identités artificielles ; le store est mémoire et limité,
pas de persistance ni compte utilisateur réel.

RustCrypto [argon2 0.5.3](https://docs.rs/crate/argon2/0.5.3) verrouillé,
Argon2id v19 ; sel 16 octets CSPRNG (rand_core OsRng), tag 32 octets,
m=19 456 Kio, t=2, p=1 (baseline [OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)).
[RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html) décrit aussi des
profils plus coûteux ; calibrer sur matériel cible et limiter concurrence
avant tout serveur. Hash PHC privé, aucune exposition Debug/JSON,
aucun log mot de passe, aucune création implicite de compte. Inconnu ou
mauvais mot de passe retournent la même erreur et utilisent un vérificateur.
Pas de promesse de temps strictement identique ; pas de rate-limit réseau
au stade actuel. CSPRNG/erreur interne échoue sans fallback faible.

Commandes cloud :
```sh
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml
cargo fmt --manifest-path crates/diskforge-homecloud/Cargo.toml -- --check
```

Dépendances publiques officielles non présentes initialement hors ligne ;
récupérées via crates.io, lockfile conservé. Aucune destination utilisateur
ou réseau applicatif contacté. PENDING : persistance sûre, politique de
création des comptes et des mots de passe, anti-bruteforce/concurrence,
revue sécurité, mémoire transitoire et tests Windows. Les mots de passe
des tests sont uniquement fictifs.
#158/#193 références historiques, #322 gate socle ; ne pas fermer ni activer.
