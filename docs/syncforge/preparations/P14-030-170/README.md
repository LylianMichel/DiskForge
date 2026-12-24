# #170 P14-030 — planification, pause, débit (préparation)
Source #170, Sprint 20 P0 IA. Dépend #168 et #169. Gate DEV #174/non intégré.
Pure proposition sur ticks fictifs monotones et intervalle borné ; OFF permanent,
due = revue, pas une exécution. Pause, veille/coupure/timeout → revalidation
requise ; aucun permis/session/job, aucun rattrapage automatique. Budget bloc
64 Kio cohérent P07, fenêtre bornée ; zéro = attendre, jamais débit illimité.
La limitation réelle doit être appliquée par le propriétaire natif commun
(#83/#113), quotas #171 et limites transferts #160, pas une seconde queue.
P07 #28 journal/source préservée et #37 export/restaure sont à réutiliser.
Tests pure rustc --test, aucun timer, réseau, service, horloge ou transport.
