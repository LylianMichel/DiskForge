# DFU-032 (#195) — preuve de restauration locale artificielle

**Gate PENDING.** Dépend de #193, #194 et #186. Pas de sauvegarde distante,
pas d'écriture sur un serveur, pas de suppression, aucun secret réel. Le
test récupère les octets artificiels de la maquette #194, compare taille et
SHA-256 à un manifeste fictif indépendant, et vérifie une publication locale
vers un fichier distinct dans un répertoire temporaire fraîchement créé. Le
contenu de départ n'est jamais remplacé. Une tentative de réécriture du
fichier de restauration est refusée par `create_new`. Les fichiers artificiels
seuls sont nettoyés en fin de test.

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test homecloud_preparation
```

## Critères et limites

- Cas multi-tranches, vérification taille/version et hash complet (vrai
  SHA-256), source identique, restauration distincte, refus de collision.
- Même taille mais contenu différent, version différente, longueur tronquée
  ou allongée, quota, offline, révocation, chemin différent et fichier vide
  testés. Aucun contenu partiel rendu par la fonction de vérification.
- Le manifeste est fourni par le test, pas par le transport. Le SHA-256
  seul n'authentifie pas le manifeste ou le serveur. Le mode temporaire
  n'est pas une procédure de publication atomique face à une panne, ni une
  validation ACL / reparse / USB / Windows réel.
- Aucun chiffrement, service réseau, rétention, nettoyage distant ou
  création de sauvegarde ; aucune suite cryptographique n'est inventée.

## Plan de validation réel (après autorisation)

1. Définir chiffrement authentifié selon modèle de menace (TLS vérifie le
   transport, pas le stockage ; chiffrement côté client si serveur non
   fiable), identité et sauvegarde/récupération des clés, manifest
   authentifié/versionné et politique de rotation. Ne pas dériver une clé
   d'un appareil ou d'une URI ; aucune clé dans logs/export/IPC.
2. Sur serveur dédié choisi par DEV, conserver un objet de test versionné
   avec manifest indépendant et vérification de restauration après
   interruption, reprise et révocation. Tester conflit de version, capacité
   indisponible/en lecture seule, corruption, mauvaise clé/certificat,
   quota et expiration.
3. Vérifier quotas et rétention côté fournisseur. Définir rétention avec
   estimation du coût puis choix explicite : ne jamais appliquer
   automatiquement une suppression ou modifier versionnement/compte.
4. Utiliser la politique DiskForge de publication vérifiée vers un
   répertoire séparé sélectionné explicitement : revalider identité de
   dossier, liens/reparse, ACL, collision, gérer annulation et crash,
   conserver l'original et une preuve SHA-256. Le test présent ne publie
   que dans son espace local artificiel ; il n'est pas l'implémentation
   native de cette étape.
5. Contrôler que version/manifest et cible sont exactes, hash de restauration
   indépendamment recalculé, ancien fichier encore intact, données et clés
   non journalisées. Documenter essais ARM64/x64 et approbation DEV avant
   l'activation du module ou toute publication V7.0.

Aucune modification de la configuration Tauri, des permissions, de la
connectivité ou de l'interface active.
