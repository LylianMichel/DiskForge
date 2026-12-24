# Guide administrateur HomeCloud — P29-041 (#354)

**État : laboratoire, pas de serveur prêt à ouvrir.** HomeCloud fait partie
de DiskForge Ultimate ; aucun nouveau desktop installé. Aucun port LAN,
public, pare-feu, NAT, UPnP ou service automatique à configurer maintenant.

## Vérification de développement autorisée

Sur le cloud de développement Linux seulement, depuis le dépôt et avec le
cache Cargo verrouillé déjà présent :

    bash scripts/homecloud-reproduce-fixtures.sh
    bash scripts/homecloud-restore-fixture.sh

Les scripts n'acceptent aucun chemin ni argument ; ils construisent et
testent des fixtures synthétiques privées et ne démarrent pas de réseau.
Si Cargo/lib ou cache est absent, arrêter et noter le diagnostic.
Ne pas déplacer ni effacer des fichiers personnels pour dégager de l'espace.

## Configuration future (à approuver après intégration)

1. Sélection explicite de la machine serveur et d'une racine locale dédiée,
   privée (Linux 0700, fichiers 0600 ; ACL Windows à valider). Aucun
   dossier utilisateur générique, volume système ou partage public.
2. Préparer identité d'admin et comptes par provisionnement de confiance,
   mots de passe jamais dans argument CLI, fichier config, capture ou log.
   Séparer rôle de maintenance et session de membre. L'authentification
   d'admin réelle n'est pas encore présente dans cet adaptateur dormant.
3. Revue de l'adresse privée exacte et du port ; validation TLS 1.3,
   identité SAN / chaîne / expiry, CA approuvée hors canal non authentifié.
   Jamais de bypass certificat, de port auto ou redirection routeur.
   Accès distant facultatif : autre décision et revue distinctes.
4. Mettre en place contraintes espace/quotas, limites de requêtes et
   tailles, timeouts, audit minimal, mises à jour signées. Vérifier
   droits, lecture/écriture et refus croisés avec deux comptes de test.
5. Avant le GO LAN, confirmer arrêt propre, stockage persistant,
   sauvegarde/restauration après crash, procédure de mise à jour et
   restauration sur VM séparée. Aucun démarrage ni publication ici.

## Sauvegarde/restauration (preuve fixture actuelle)

- Arrêter les mutations ou prendre un snapshot cohérent autorisé ;
  réservation/pending ou fichier inattendu = refus, pas de suppression.
- Nouvelle racine privée et disponible, recevoir le reçu indépendamment
  de l'archive ; archive fixture 16 Mio maximum, non chiffrée, contient
  métadonnées et blobs privés, ne jamais la partager publiquement.
- Contrôler SHA/manifestes + schéma/FK et intégrité ; rétablir les
  identités de confiance, comptes exacts, pas de récupération de mots
  de passe ni de sessions/grants anciens depuis l'archive.
- Restaurer uniquement vers nouvelle racine vide, confirmer avant
  opération, aucun écrasement. En cas d'échec, isoler la cible
  incertaine ; ne pas effacer automatiquement, reprendre ailleurs.
- Comparer lecture autorisée, refus étrangers, corpus de versions,
  corbeille, quotas, puis autoriser reprise (DEV). Le snapshot prouvé
  ici recrée la DB mémoire ; persistance et journal durable restent
  à valider avant utilisation réelle.

## Incident et arrêt

| Signal | Réaction |
|---|---|
| Refused | recontrôler autorisation/révision/scope ; ne pas contourner |
| Limit | vérifier capacité/quota et réduire/séparer la tâche |
| Integrity | mettre la copie en quarantaine ; préserver original et preuve |
| Unavailable | arrêter la mutation, conserver fichiers incertains, diagnostiquer |
| TLS/identité/certificat invalide | ne pas connecter ni transmettre de bearer |
| Compte ou grant compromis | arrêter le service, révoquer par canal admin fiable ; rotation contrôlée, analyse audit sans secrets |

Pas d'auto-update ni d'ouverture de port en cas d'erreur. Consigner date
de test, version, résultat et limites sans identifiants secrets.
Procédures opérationnelles finales et UI admin, Windows/PostgreSQL,
TLS LAN, persistance, clés/identités et journal durable = PENDING DEV.
Références : #180/#184, contrats #351–353 et preuves #345–349.

Preuve de rédaction : commande restauration exécutée 1/1 sur cette branche ; suite précédente 44/44, aucun changement Rust ici.
