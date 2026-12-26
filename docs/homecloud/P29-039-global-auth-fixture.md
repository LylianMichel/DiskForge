# P29-039 (#352) — global d'authentification observé en TLS loopback

Complément de [la recette d'admission existante](P29-039-rate-limit-PENDING.md).
Sur dev `ab87b1e916443fd68f559a1c2f33780849c6d3be`, le
[run 51958245916](https://github.com/LylianMichel/DiskForge/actions/runs/51958245916)
est vert Linux/Windows ARM64. Les trois tests RateLimiter passent sur les
deux cibles ; trois tests Ed25519 du vérificateur de mises à jour passent
sur Windows ARM64 et Linux avec fonctionnalité TLS. Les intégrations HTTPS
Linux réussissent (4 serveur seul, 11 client+serveur, 11 avec PostgreSQL) ;
la recette existante prouve la limite par pair, le refus avant le corps et
le refus des adresses Forwarded falsifiées. Les contrats de mise à jour
authentifient le manifeste et les octets mais n'installent pas de version.

## Nouvelle recette, test seulement

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server --test loopback_https actual_https_global_auth_budget_from_distinct_loopback_peers
```

La recette ajoute une observation de la limite globale **au vrai middleware
HTTPS**, au-delà du test déterministe du RateLimiter. Cinq sources
IPv4 loopback distinctes (127.0.0.2 à .6), destination littérale
127.0.0.1 et port éphémère attribué par le noyau. Deux connexions au plus
concurrentes, quatre paires par source, en dessous du plafond serveur
de quatre connexions. Les adresses de socket sont contrôlées avant TLS.
La fixture ne possède aucun compte ni credential et le corps de login
est un JSON invalide, sans donnée personnelle. Un en-tête Forwarded et
X-Forwarded-For identique est envoyé par chaque pair, jamais utilisé
pour autoriser le trafic.

Attendre exactement six refus de syntaxe HTTP 400 et deux HTTP 429 par
pair, soit 30 demandes admises avant la validation syntaxique. La
sixième IP (127.0.0.7), jamais utilisée pour une authentification, doit
être refusée de suite (429, Retry-After: 60, Cache-Control: no-store,
corps de réponse vide) avant l'envoi du corps de login déclaré. La classe
contenu /v1/health doit toujours répondre 200 sur deux pairs. La
recette doit se terminer dans une seule fenêtre de 60 secondes ;
aucun blob publié, arrêt de l'instance et fin de fixture.

Aucune modification de socket production, code, permissions, dépendances,
configuration, réseau LAN, ports externes ou PC utilisateur. Il s'agit
de connexions de test sur runner Linux, aucune charge réelle ou
extrapolation de performances. Les résultats nouveaux ne sont acquis
qu'après la CI du SHA exact.

#351 (LAN ou solution distante sécurisée) demeure distinct et non validé.
La signature d'une vraie release, rotation/révocation durable des clés,
anti-rollback persistant, installation/migration/rollback d'une mise à
jour, choix de distribution et GO de production ne sont PAS couverts.
Pas de clôture #352, #355 ou #359 ni de publication.
