# P29-038 (#351) — preuve d'identité TLS/IP en mémoire (candidat)

Périmètre DEV choisi : LAN privé uniquement. Cette recette **test-only**
ne constitue ni écoute LAN, ni accès distant, ni autorisation de déploiement.
Elle complète la revue pure de la paire IPv4 #591. Le client et le serveur
HomeCloud de production restent limités au loopback et la barrière runtime
reste fermée.

## Référence indépendante réellement exécutée

Dans un répertoire temporaire exclusivement synthétique, Python/OpenSSL
3.5.10 avec MemoryBIO (aucun socket ni port) : **5/5 scénarios PASS**.

| Recette | Résultat observé |
|---|---|
| CA choisie et SAN IP privé exact | Validation TLS réussie |
| Même CA, IP SAN différente | Certificat refusé (64) |
| Même CA, même valeur numérique en SAN DNS seulement | Certificat refusé (64) |
| IP SAN exacte, CA étrangère | Certificat refusé (20) |
| Empreinte SHA-256 indépendante et CA divergentes | Refus avant handshake |

Cette référence prouve le mécanisme de validation sous OpenSSL dans ce
harnais ; ce n'est pas le résultat du test Rust/rustls ni de l'application.

## Recette Rust proposée

Le test `private_lan_tls_duplex` utilise le contrat existant
`review_private_lan_pair` et compare une empreinte de CA SHA-256 attendue,
conservée indépendamment avant la sélection des octets PEM, selon la
convention du dialogue natif loopback. Une CA divergente est refusée avant
tout handshake. Les certificats et clés sont générés uniquement pour la
fixture éphémère Linux, sans modification du magasin de confiance.

Rustls TLS 1.3 échange exclusivement entre deux extrémités
`tokio::io::duplex` en mémoire. L'IP privée synthétique est une **identité
TLS attendue** et aucune connexion réseau n'est effectuée à cette adresse.
Le cas positif doit vérifier TLS 1.3 des deux côtés. Les trois cas négatifs
de handshake exigent explicitement `rustls::Error::InvalidCertificate`,
pas seulement une erreur d'E/S ou un délai dépassé. La sélection de CA
divergente et l'empreinte nulle sont refusées avant handshake.

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client --test private_lan_tls_duplex
```

**Rust : NOT_RUN avant la CI du SHA exact.** Aucun résultat Rust déduit de
la référence OpenSSL. Le harnais ne transmet aucun compte, credential,
fichier, payload HTTP ou données utilisateur. Il ne valide pas de client
TLS mutuel, d'ACL applicative, d'identification d'interface, de port, de
route, de transfert entre machines ou de sécurité du stockage physique.
Aucune route, feature, dépendance, permission, config réseau ou logique
de production modifiée.

## Portes restantes

#351 reste ouvert : validation de l'interface et du pair réellement
autorisés, adaptateur LAN privé authentifié distinctement revu, consentement
natif et permissions par utilisateur/dossier, vraie recette sur deux
cibles autorisées et isolées. #355 reste NO-GO : jalon et validation DEV sur
la cible, permissions, restauration et fonctionnement Cloud LAN encore
distincts. Aucun déploiement, tag, fusion ou clôture automatique.
