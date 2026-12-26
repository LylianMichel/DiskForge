# P11-013 (#100) — Candidat lecteur texte dédié (non activé)

Le propriétaire retient la préparation d'un lecteur dédié sécurisé. Cette
recette est indépendante des commandes Tauri et de l'ouverture OS actuelle.
Le fichier `examples/controlled_text_reader_candidate.rs` est une cible
exemple distincte, non distribuée, non installée et non signée. Son point
d'entrée refuse systématiquement sans consulter arguments, chemins, fichiers,
entrée standard ou réseau. Seule la recette d'intégration appelle le parseur.

## Comportement réellement implémenté et testé

- Trame versionnée fixe : magie DFTXT001 (8 octets), nonce (16), longueur
  big-endian (4), SHA-256 (32), puis exactement 0 à 256 Kio d'octets UTF-8.
  Aucun champ chemin, option, commande, URI, identifiant d'association.
- Une attente distincte issue d'un fixture (nonce non nul, taille, digest)
  est obligatoire avant lecture du contenu. Concordance nonce, tailles
  et SHA avec l'attente, y compris si une autre trame recalculée est
  cohérente avec elle-même. Le SHA ne constitue pas un MAC, un droit
  d'accès ni une signature.
- Refus de troncature, concaténation, octets supplémentaires, mauvais
  format, UTF-8 invalide, contrôles et caractères bidi. Tabulation, CR/LF
  ordinaires permis. Quelques invisibles supplémentaires sont refusés.
- Snapshot texte possédé immuable, aucune interprétation de balises,
  URI ou scripts. Aucun rendu n'est connecté ; futur affichage exclusivement
  texte natif non interactif, jamais HTML, terminal ou navigation.
- Une session consommée au premier essai, même erroné. ACK exact (nonce,
  taille, SHA) prouve l'acceptation et copie des octets par le parseur dans
  ce processus seulement. Il ne prouve ni affichage, ni consommation par
  un autre processus, ni accord réel. L'unicité intersessions, l'origine
  indépendante de l'attente et l'expiration restent à assurer côté hôte.
- Aucun accès aux données personnelles, aucun chemin à résoudre ; les
  règles NTFS (liens, reparse, alias, ADS, ACL) restent des contrôles
  amont indispensables du service natif et ne sont pas simulées par
  ce parseur. Le modèle `DEFAULT_ALLOWLIST` existant reste vide.

Recette (Linux/Windows, aucune ouverture d'exécutable externe) :

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_013_dedicated_reader_candidate
cargo check --locked --manifest-path crates/diskforge-native/Cargo.toml --example controlled_text_reader_candidate
```

Cinq tests ciblés attendus, avec données fictives. La CI habituelle
`cargo test` compile l'exemple et exécute la suite d'intégration ; le
résultat doit être constaté sur le SHA réellement vérifié avant toute
fusion. Aucune signature, exécution de lecteur autonome ou lecture de
fichier utilisateur revendiquée.

## Avant toute activation : gates non satisfaits

1. Définir un vrai canal hérité explicitement limité (lecture d'un
   snapshot figé consenti, fermeture bornée, ACK exact et authentifié par
   contexte, aucun chemin utilisateur, arguments libres ou résolution
   d'association non fiable), démontrer en fixture les cas cancellation,
   timeout, relecture et corruption. Le transport doit borner l'entrée
   **avant allocation** et ne jamais permettre un autre canal.
2. Implémenter une vue texte native non interprétante et non navigable,
   isolée, sans plugin, réseau, écriture, descendants, élévation ou
   dépendance chargée depuis un dossier mutable. Démontrer les ACL et
   l'identité de code réellement chargé, l'héritage des seuls handles
   autorisés, et le confinement/arrêt.
3. Produire les binaires x64 et ARM64 dans une construction revue ; le
   propriétaire choisit le signataire et le manifeste de confiance via
   une autorité pré-existante indépendante. Aucun certificat créé/importé
   pour faire passer un test, aucune clef stockée dans ce dépôt.
4. Signer et vérifier chaque artefact réel puis calculer son SHA-256
   complet après signature. Manifeste signé de version, architecture,
   SHA et identité exacte du signataire, clé de manifeste ancrée
   indépendamment, fraîcheur et révocation. Accord distinct du
   propriétaire ; pas d'acceptation automatique d'un hash observé.
5. Tests natifs en compte normal x64 et ARM64 sur fixtures fictives :
   identité de fichier/processus, remplacement, droits, DLL, concurrence,
   cycle de vie, refus des entrées invalides, preuve de rendu/consommation
   et absence d'accès hors périmètre. Revue indépendante avant toute
   ouverture OS. Ne pas élargir le registre ou associer ce candidat
   au système avant choix et preuve.

Ce candidat ne satisfait pas le critère métier d'ouverture via association
OS #100 et ne débloque pas #101. Le résultat de la politique native reste
`BlockedUntilNativeAssociationProof`. Aucun droit de production,
changement de configuration, lancement, signature, installation ni
clôture n'est demandé par cette PR.
