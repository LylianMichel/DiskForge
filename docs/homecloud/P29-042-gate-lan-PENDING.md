# P29-042 (#355) — gate V0.9 à V1.0

| Critère | Preuve / état |
|---|---|
| Installation locale reproductible | #350 script fmt/build lib/test réellement exécuté |
| Transport TLS LAN | #351 contrat fail closed ; handshake et LAN réels séparés PENDING |
| Rate limiting | #352 moteur borné testé ; intégration middleware PENDING |
| Tests de permissions | #353 droits croisés, tokens anciens refusés ; 44/44 Rust |
| Restauration documentée | #354 guide et scénario 1/1 ; DB mémoire, tests cible PENDING |
| Cloud LAN utilisable | NON DÉMONTRÉ sur cette branche |

Rejeu complet **bash scripts/homecloud-reproduce-fixtures.sh** : Rust/Cargo
1.100.1, format et build release lib réussis, **44/44 tests Rust**.
Tests synthétiques appel direct, aucun socket ouvert. Les résultats
de l'adaptateur réseau/persistance ou Windows travaillés séparément
ne sont pas attribués à ce SHA sans intégration et rejeu.

Décision préliminaire : **NO-GO stable, laboratoire uniquement** tant
que stockage persistant, identities/admin, TLS authentifié, LAN,
permissions physiques, migration et reprise crash ne sont pas
démontrés sur cible DEV. Aucun tag, port public, clôture ni diffusion.
#180/#186. Le DEV décide après intégration et recette cible.

## Complément de recette : rejeu d'un bearer après redémarrage réel

Les lignes de la matrice ci-dessus sont un instantané historique, pas
une mesure de l'intégration actuelle. Installation locale Linux #350
validée en préfixes synthétiques, sans service lancé ; middleware HTTPS
#498/#534 et vérification de mise à jour signée offline #518 intégrés ;
plan de restauration #354 et recettes #353/#356 disponibles. Le
[run 51958245916](https://github.com/LylianMichel/DiskForge/actions/runs/51958245916)
sur dev `ab87b1e916443fd68f559a1c2f33780849c6d3be` a réussi Linux et
Windows ARM64, dont les recettes TLS loopback, ACL, restauration et
PostgreSQL de fixture. L'export/restauration natif Windows #571 est
une preuve locale distincte, pas une preuve LAN HomeCloud.

Nouvelle recette **test-only Linux** :

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server --test loopback_https actual_service_restart_refuses_unrevoked_bearers_over_tls
```

Deux processus successifs du vrai binaire `homecloud-service` sont
lancés uniquement par le harnais de recette, chacun en HTTPS TLS 1.3
sur 127.0.0.1 et port éphémère. Le garde commun des tests de binaire
limite le démarrage et l'arrêt ; seul le processus enfant explicitement
créé reçoit SIGINT. Aucun service système ou accès externe.
Deux comptes artificiels A/B disposent de racines privées distinctes ;
A seul publie un objet synthétique. Le premier processus vérifie
l'accès d'A, son empreinte indépendante et le refus de B. Les deux
bearers sont conservés en mémoire de la fixture **sans logout**.

Après arrêt du premier processus (code retour contrôlé), le blob
physique unique est contrôlé. Un second processus distinct rouvre le
même store. Des requêtes HTTP brutes avec les anciens bearers doivent
obtenir 403, corps vide et aucune empreinte de téléchargement sur les
racines, dossiers précédemment autorisés, preuve et octets de fichier
(également sa révision exacte). Ce n'est pas le cache du client qui
produit le refus. Une authentification neuve d'A et B rétablit leurs
propres droits ; B reste refusé sur les objets d'A. A lit exactement
l'objet et son empreinte source ; le blob reste unique et inchangé
après l'arrêt. Aucune nouvelle fonction, permission, dépendance,
publication utilisateur, port LAN ou route.

Le résultat de cette nouvelle recette ne doit être déclaré qu'après
CI réussie du SHA exact. Cela renforce la preuve de confidentialité
et d'accès après redémarrage local ; ce n'est pas une validation
Windows, d'un NAS, d'un vrai LAN, d'un profil administrateur, de mise
à jour ou de restauration après coupure d'alimentation. Le cloud LAN
utilisable reste non démontré (#351) et le jalon #355 reste NO-GO,
sans tag ni diffusion.
