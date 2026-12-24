# P29-014 (#327) — recette V0.1 : PENDING / aucun tag

Critère original : **un utilisateur ne voit pas le dossier d'un autre**.
La preuve automatisée en appels directs est réelle sur deux comptes
artificiels, SQLite isolé et session cryptographique ; ce n'est pas
une recette serveur LAN ou PostgreSQL réelle.

## Résultats effectivement rejoués, Linux x86_64, Rust 1.100.1, 24/12/2026

| Ticket | Preuve |
|---|---|
| #323 P29-010 | 3 tests Argon2id : salage aléatoire, deux comptes, refus générique, pas d'écrasement |
| #324 P29-011 | 3 tests sessions : bearer CSPRNG hashé, horloge monotone, expiration, logout/révocation/restart |
| #325 P29-012 | 3 tests SQLite : réouverture et taille inconnue, FK propriétaire, transaction/collision, schéma inconnu ; PostgreSQL PROPOSED non exécuté |
| #326 P29-013 | 2 tests service local : deux comptes/session/ACL réels, IDOR refusé, propre vide, ACL et recréation de session ; 1 test React SSR d'état et masquage |

**11/11 tests crate HomeCloud release offline, 74/74 domaine, 1/1
frontend SSR ciblé**. Build React/TypeScript/Vite (2 277 modules) passé
au ticket #326 ; fmt Rust deux crates passé. Dépendances publiques
verrouillées, aucun test distant GitHub déclenché. Aucun port ouvert,
aucune base réelle ni donnée de personne. Ajout du test du crate au CI
commun Linux/Windows ARM64 proposé sur cette branche, aucun nouveau
déclencheur et aucun workflow lancé. Build desktop complet Windows et
installateur non exécutés.

## Gate DEV attendue (NO-GO publication)

- Choisir environnement VM test, DB PostgreSQL officielle et rôle minimal,
  appliquer migration versionnée puis réellement vérifier persistance,
  intégrité ACL/transaction et concurrence. Identité/compte réel de test
  uniquement après autorisation.
- Définir provisionnement/rotation des comptes, stockage auth durable,
  limites bruteforce/concurrence, TLS LAN avec identité vérifiée, CSRF et
  protection bearer. Ne pas exposer de port public ni connexion automatique.
- Tester via serveur LAN explicitement autorisé et client FileForge (deux
  comptes de test, propriétaire voit sa racine ; ID étranger et absent
  refus identiques ; révocation/expiration immédiates ; pas de données
  obsolètes, pas d'URL/token/chemin privé dans logs).
- Valider interface cible et accessibilité clavier, erreurs, Windows x64/
  ARM64, droits, module encore OFF tant que ce gate est incomplet.
- Revue de sécurité/lockfiles et licence, exécuter CI réelle, décision
  GO/NO-GO par le développeur. Ne pas fermer tickets, créer PR/tag/release
  ou activer serveur via cette recette.

#162/#163/#193 historiques restent indépendants. Prochains P29-015..020
devront traiter flux et quota après cette gate.
