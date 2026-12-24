# DFU-014 (#113) — Projection JobRef commune (préparation)

**PENDING :** Sprint 11 V2.0, P0 PARTAGÉ, dépend #107 + #108–112. Critère :
copie lancée dans l'explorateur visible dans Transferts, même JobId,
progression, confirmation, hash, annulation et aucun moteur parallèle.
Parent exact #112 : 44de20ec978b3c861f5efcde68c520a0d000a4c3 (arbre
579b8dcbddd0240eeda8473b6e2832fb03ac28a1), recette V0.3 PENDING ;
#101/#106 toujours PENDING et FileForge OFF. Les preuves automatisées de
#109–111 sont 49 domaine +119 natifs +22 scanner, sans validation réelle.
Ce patch est pure projection, pas une intégration de lancement ni une
preuve UI de bout en bout. Corbeille/retrait source indisponibles, gate #112
et gates humaines restent ouvertes.

## Propriétaire unique et interfaces

Moteur existant P07-025–029, NativeTransferState → selection permit →
prepare_transfer + handles → confirmation native → journal → worker →
SHA-256 → publication no-replace. Façade #83 FileOperationSelection,
FileOperationPlan, active_operation, cancel_operation et
recent_operation_observations partagent ce même owner, journal et verrou.
Aucune duplication. #108 intentions n'autorisent rien ; #109 collision/choix
nouvelle cible, #110 DisplayModel de progression fixture (pas de runtime),
#111 preuve inter-volume et #112 recette PENDING.

Le registre natif *à venir* doit émettre un JobRef #80 live unique scoped
session/kind et une corrélation interne vers le journal_id exact du job
créé par l'owner. Ne jamais fabriquer cet ID à partir du texte, d'un intent,
d'une vue ou d'un journal historique ; ne jamais recréer un token/permission
à la relance. ExistingJobBinding n'est qu'une donnée de corrélation, pas un
registre ni une autorité : appeler la projection uniquement après résolution
native de l'owner courant. Même binding + même OperationSnapshot →
même CommonTransferView pour Explorateur et Transferts. Aucune nouvelle
queue, séquence, event IPC, route, commande ou permission.

Mapping exact #83 → #80 : Running reste running même à 100 % ; CopyPublished
est Completed + complete + Published seulement si mesures et flags cohérents,
VerifiedUnpublished reste Failed + résultat explicite non publié, interruption
et Failed restent non-complets ; NeedsReview est Uncertain/unknown_result.
Refuser type JobKind inapproprié, ID incompatible, mesures dépassant JS_MAX,
publication incohérente. Les statuts ne sont pas inférés d'une progression.
Les erreurs localisées existantes ne sont pas converties heuristiquement en
codes ; UnknownResult pour observation ambiguë uniquement. Préserver indication
de partiel/revue et ne pas exporter hash, nom, chemin ni détail privé. Le
cancel_hint OnlyRequestToOwner est un libellé consultatif, **pas** un token
ou un appel ; l'owner arbitre l'état actif et peut refuser annulation tardive.
Un événement consultatif ne prouve pas publication.

Historique #83 reste separate Observation::Journal, non retransformé en JobRef
live ni cancellable. Pas de relance/rollback automatique. #110 dispose d'un modèle de phase fixture dans le test
p11_022_job_projection.rs, sans queue active. Son adaptation réelle se fera
uniquement à partir d'observations owner disponibles, sans inventer séquence ou vérification à 100 %. Pas de second
DisplayModel/worker dans ce patch.

## Intégration future

Après validation de #107 et #108–112, raccorder l'Explorateur à un **seul**
choix/confirmation natifs approuvés et au workflow #83. Vérifier binding
scoped catalogue et consentement, source/cible, identité et volume revalidés.
Le JobRef émis par owner alimente les deux vues par polling (compatibilité
NativeTransfer actuelle) et indique la même annulation, sans démarrer une
nouvelle tâche en changeant d'écran. Rejouer test DOM avec même JobRef et
changement de route, progression/collision/annulation, journal et hash.
Test Windows vrai avec fixture locale dédiée, source originale préservée,
aucun écrasement ; validation inter-volume et déplacement autorisé seulement
si leur support existe. Ne pas implémenter corbeille en anticipation #122.
Validation développeur de la DA, des refus et du critère de bout en bout,
preuve issue/PR et limites avant clôture.

Tests de cette préparation : projection pure sur OperationSnapshot fictives,
même JobRef des 2 vues, progression complète ≠ succès, publication cohérente,
unpublished/uncertain, wrong ID/kind, historique, bornes et refus, interruption.
N'exécute ni copie ni annulation ni aucun effet filesystem.
