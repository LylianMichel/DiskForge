# DFU-034 (#197) — Contrats d’intégration facultatifs, désactivés

Sprint 26, dépendance #196 (conseils locaux). Cette tranche reprend le contrat de préparation, le ferme aux champs imprévus et vérifie les refus. Elle reste **hors ligne, non activée** : ni transport, ni fournisseur, ni clé, ni requête, ni export effectif, ni connexion IPC. Aucune UI ne promet une intégration indisponible. `FEATURE_FLAGS.optional_integrations` et `OPTIONAL_HANDOFF_ENABLED` sont OFF ; `previewHandoff` refuse inconditionnellement sans lire ses arguments.

## Schéma v1 futur (simulation seulement)

`{version:1,target,summary:{large_folder_count,duplicate_group_count,migration_candidate}}`

- Cibles fermées : MediaForge, WinRestore et AIHub, applications indépendantes. Les deux premières sont des handoffs locaux futurs, jamais un lancement d'exécutable ni une intervention système ; AIHub est la seule cible future pour un éventuel service IA. PCForge et AIHub ne deviennent ni dépendances ni services embarqués.
- Agrégats bornés (0 à 3 dossiers candidats, 0 à 250 000 groupes, booléen). Objet JSON fermé, aucune valeur textuelle libre. Un champ inconnu, y compris chemin, nom de fichier, contenu, identifiant utilisateur, adresse, secret ou empreinte, entraîne un refus, non une tentative de redaction. Pas de valeur refusée dans l'erreur. L'identifiant de proposition sert à lier le consentement, n'est pas transmis.
- Consentement exact à la cible, proposition et agrégats, explicite, durée maximale de 300 secondes. Le modèle simule ces contrôles ; il ne rend pas les entrées renderer authentiques. `evaluateHandoffFixture` ne confère aucune autorité, ne sérialise ni ne transmet le paquet retourné ; il est réservé au harnais synthétique.
- Handoffs locaux sans coût ; budget absent et plafond 0. Pour AIHub (même estimation 0), prix vérifié, devise EUR, estimation maximale entière, plafond de demande, plafond accepté et budget disponible ; tout inconnu, dépassement ou valeur invalide est refusé. Aucun fournisseur choisi, aucun appel payant ni réservation.
- Une réponse externe (texte, JSON, instruction, URI, commande) est classée non fiable, sans action ni conservation. Ni suppression, ni écriture, ni lancement, ni modification du disque ou des permissions ne découle de ce contrat.

## Conditions indispensables avant toute activation

1. Approbation du DEV des contrats réels par application, du périmètre, du traitement des données, des coûts, des licences et des limites, avec analyse de menace. Ne pas importer une intégration d'une application séparée sans demande.
2. Autorité native hors renderer : consentement par opération lié à un nonce opaque, contrôle de fraîcheur et usage unique, revocation immédiate, contrôle du scope/agrégats authentiques, cache/stale/partial jamais considérés comme preuve. Aucun texte libre ni donnée personnelle.
3. Vérification des fournisseurs et prix officiels, réservation/débit atomique dans un registre de budget réel, annulation et refus fail-closed. Le booléen de la fixture ne prouve aucun tarif.
4. Cloisonnement réseau et destination explicite, aucune capacité réseau/Tauri ajoutée ici ; réponse non fiable sans autorité d'outil. Un éventuel export futur nécessiterait un nouveau contrat et validation de bout en bout. L'utilisateur doit pouvoir désactiver intégralement l'intégration.

## Validation

Tests synthétiques `node --test tests/frontend/dfu-034-integration.test.mjs` : activation refusée, agrégats minimaux, refus PII/champs supplémentaires, consentement et durée, budgets, applications locales à coût nul, valeurs non JSON et getters, réponse hostile. Aucun fichier utilisateur, fournisseur réel, connexion réseau ni coût. Validation développeur, intégration effective de l'opt-in et consentement/budget natifs restent **PENDING** ; ne pas fermer #197 sur la seule preuve de ce contrat.
