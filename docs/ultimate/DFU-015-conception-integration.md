# DFU-015 (#119) — Unifier index et recherche

**Conception uniquement / PENDING**. Document reconstruit après rollback
cloud. Dépend #113 + #114–118 ; #113 modèle non opérationnel seulement et
gate #118 ouverte. Aucun code de liaison, IPC, permission ou DB ajouté.
Critère : réutiliser index autorisé, recherche récursive/exclusions,
cohérence avec analyse et suppression effective.

1. Lire le registre réellement intégré de #82 ainsi que le catalogue live
   #98/#107. Réutiliser un seul NativeScanState/scanner, une projection
   metadata/pagination, le cache historique. Adapter DTO/filtres #80
   selon contrat révisé, sans nouvelle autorité, pas de crawler partagé
   par path libre. N'introduire un index FileForge persistant que sous
   forme logique app-owned dans migration #84 approuvée, pas de
   deuxième DB/engine ou stockage de handles.
2. Scope native choisi + opt-in explicite pour dossier ; identité, volume,
   génération et révision exclusions. Brancheur commun de pruning avant
   toute descente ; annulation owner, résultat partiel/stale visible.
   Le même filtre n'ouvre aucun fichier. Pas d'indexation de démarrage,
   rescan implicite ou watcher forcé. Une row cache ne confère pas d'accès.
3. Réutiliser #113 événements **authentiques et observés** de rename
   publié pour mise à jour atomique metadata/scoped generation ; effet
   OS+DB non atomique, si échec marquer stale et réconcilier avec
   consentement. Une intention/notification renderer ne suffit pas.
   Destination exclue retire visibilité sans inspection ; parent ou
   identité non vérifiée invalide. Les préparations #116 ne prouvent
   qu'une transition mémoire sur fixtures fichiers, pas rename dossier réel.
4. Supprimer uniquement l'index FileForge ciblé et révoquer opt-in ; barrières
   de génération contre callbacks, retrait mémoire et DB transactionnel,
   contrôle reopen, pas de résurrection via cache historique. Si erreur,
   garder indisponible et exposer échec. Pas d'effacement fichiers, journal,
   backup tiers ou cache historique sans décision spécifique.
5. Intégrer la page recherche validée par maquette #78 ; afficher mêmes
   agrégats/compteurs si scope, instantané, exclusions et filtres égaux.
   Un écart justifié (scope, stale, partial, exclusions) reste visible,
   pas forcer une égalité dangereuse. Navigation via bridge natif #107
   uniquement avec référence live revalidée.

Validation future : SHA exact des parents #113 + #114–118, test de
pruning avant I/O, purge/reload/late callbacks, rename même identité,
scope/volume/ref périmés, 0/unknown/partial, 10 queries golden et
pagination stable, mesures mémoire/latence/annulation sur fixtures,
Windows x64/ARM64 et développeur sur dossier de test explicitement
autorisé. Tests purs préparatoires ne sont pas preuve opérationnelle.
Aucune clôture/merge/release avant validation humaine réelle.

**Vérification ciblée sur parent exact** `e12a48052cabd074b294d02b25e175db730c9ba1` : compilation Rust 1.100.1 du harnais test-only avec les rlibs serde/serde_json déjà compilées du projet et exécution Linux **20/20 PASS**, 0 échec/ignoré. Le transport cloud a interrompu le premier Cargo exact après #114 ; aucune preuve perdue n’est revendiquée. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native, rename/prune/purge réels, consentement et décision DEV PENDING.
