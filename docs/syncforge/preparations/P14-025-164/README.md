# P14-025 (#164) — Détecter des éditions concurrentes par versions de base

**Préparation pure, aucune intégration.** Critère GitHub : données de test valides, entrée invalide rejetée, modèle/contraintes, persistance ou réimport si pertinent. Dépend de #162 et gate #163, PENDING.

Le module conflict_review.rs utilise réellement les types FixturePair, FileVersion, RelativeName, Digest de #141 et FixtureShareScope, Side de #145 ; pas de second scanner, index, transport ou base de données. Le harnais compile les modules S15 existants. La version stockée peut être propre à un appareil (#147), ne jamais assimiler les IDs A et B. Les digest sont des labels fictifs SHA256-shaped, pas des hash calculés ni une preuve de contenu réel.

- Base commune : deux observations complètes, même contenu connu, ACK explicites fictifs des deux côtés, même share/endpoint/dossier et révision, génération non future. La base en mémoire ne constitue pas un grant et aucune reprise automatique.
- Deux contenus connus identiques : IdenticalContent, aucun transfert. Deux versions différentes et toutes deux modifiées depuis leur base locale directement corroborée : ConcurrentConflict. Une seule modifiée : revue, pas remplacement. Date/mtime ignorées pour établir l'autorité.
- Base manquante, lignée plus longue non corroborée, observation partielle, entrée absente ou nom ambigu : inconnu/revue, jamais supposer suppression. Cette fixture conservatrice refuse la comparaison de noms non ASCII ; aucune normalisation/validation OS remplacée.
- Contrôle share, endpoints, génération, direction et révision ; ID local identique mais contenu contradictoire ou même digest/taille différente rejeté. État de preuve artificiel, pas droit de lire ou écrire.

**Preuve cloud Linux Rust 1.100.1 : 8/8 tests ciblés réellement réussis** au harnais commun. Cas : conflit malgré IDs locaux égaux sur deux appareils, même contenu sans base, changement A/B symétrique, base/lignée inconnue, partiel/absence/alias, version contradictoire, scope/révision/direction, ACK incomplet. Tests DB/réimport et persistance réels restent non effectués : aucune DB créée. En future intégration corroborer la base depuis l'historique commun et rejouer les contrôles de scope natif, sans remplacer #147/#152–163.
