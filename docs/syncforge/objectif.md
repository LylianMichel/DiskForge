# P14-001 (#136) — Objectif du module SyncForge

**Proposition pédagogique, validation DEV PENDING.** SyncForge V1.0 est le module V3.0 de DiskForge Ultimate, sans nouveau dépôt, installateur ou service séparé. Ce document ne donne aucun accès, ne démarre aucun réseau et ne vaut pas validation #135 (gate FileForge) ni #145 (contrat de partage). Références : [P14-001](https://github.com/LylianMichel/DiskForge/issues/136), [P07-001](https://github.com/LylianMichel/DiskForge/issues/1), roadmap P14 d'origine et matrice S15–21.

## Problème utilisateur

Une personne travaille sur deux appareils et veut savoir quels documents ont divergé, éviter les doublons et conserver chaque modification sans écraser un fichier plus récent ni perdre une version. Elle doit pouvoir comprendre ce que l'application proposera **avant tout effet**. La copie vérifiée locale de DiskForge aide, mais n'est pas une synchronisation distribuée.

## Cible V1.0 du module (fonctionnalités futures, non livrées)

- Deux dossiers choisis explicitement sur deux appareils LAN approuvés, autorisations send/receive distinctes par dossier/appareil et révocation ; consentement bilatéral.
- Scan/hash streaming et index commun, version de base partagée, métadonnées et watcher réconcilié ; liens sortants refusés, accès natif revalidé.
- Manifeste et comparaison d'abord en mémoire ; définir direction A→B/B→A ou bidirectionnelle explicitement, dry-run par défaut. Un même contenu connu ne demande aucun transfert.
- Canal chiffré authentifié et appairage validés seulement après les gates prévus (#157, #163) ; transfert par blocs, quota, taille et hash vérifiés, publication sûre sans écrasement automatique.
- Conflits : garder les deux versions par défaut, pas de choix arbitraire par date ; suppression locale explicite représentée séparément, **aucune propagation de suppression active**.
- Pause, limite du débit, journal, récupération/restauration vers une cible distincte, sauvegarde opt-in ; arrêt ou état inconnu en cas d'erreur, stockage plein, révocation ou hibernation.
- UI Stitch partagée, états fictifs/natifs distincts, navigation prévue seulement après validation design. Les flags `syncforge`, `sync_pairing`, `sync_remote_delete`, `backup_versions` restent OFF.

Les étapes P14-010 à P14-044 et DFU-018 à DFU-023 détaillent ces objectifs. La préparation S15 ne les implémente pas.

## Exclusions

Pas de WAN/NAT/UPnP/relais/cloud ni de découverte réseau, service ou synchronisation en arrière-plan, auto-appairage, credentials, accès fichiers réels, IPC, écrasement/suppression à distance automatique, adaptation du pare-feu, transfert sans autorisation, modification des associations Windows, ni solution maison de chiffrement. Pas d'installation de bibliothèque TLS à ce stade. Une base de données, un hash ou un ID ne confèrent jamais une autorisation de lecture.

## Cas pédagogique : deux manifestes artificiels

Deux appareils fictifs A et B et deux dossiers conceptuels, **sans chemin système, aucune machine contactée**. Trois identifiants abstraits avec taille et numéro de version fictifs (un numéro n'est pas une preuve cryptographique) :

| ID | Version commune connue | Observation A | Observation B | Résultat dry-run attendu |
|---|---|---|---|---|
| 1 | v1, 12 octets | v1, 12 octets | v1, 12 octets | Identique ; aucun transfert |
| 2 | v1, 18 octets | v2, 20 octets | v3, 21 octets | Conflit ; conserver les deux |
| 3 | v1, 30 octets | v2, 31 octets | v1, 30 octets | Changement unilatéral à examiner ; aucune action |

Un manifeste partiel, doublon d'identifiant ou version contradictoire provoque un refus de conclusion. Une entrée manquante n'autorise jamais une suppression. Le mini-exercice #139 compare ces valeurs en mémoire ; il n'émet aucune opération de copie, partage, réseau ou écriture.

## Critères proposés à valider par DEV

- L'identique produit zéro transfert, le conflit conserve les deux et le changement unilatéral nécessite une revue.
- Le mode dry-run indique explicitement « aucun effet » ; aucun scan, hash réel, accès partagé ou transfert n'est déclenché.
- Une permission manquante, observation incomplète ou identité ambiguë est bloquante ; plan et opération restent distincts.
- Les futures preuves d'intégration LAN et de restauration seront faites uniquement sur environnement isolé autorisé après #145 et les gates suivants.

**Choix définitif de besoin, périmètre et scénario : EN ATTENTE DEV.** Aucune issue clôturée ni synchronisation activée.
