# Cas obligatoires §6 — aucun cas réel exécuté
| Cas | Entrée fictive | Résultat requis sur cible | Statut réel |
|---|---|---|---|
| Conflit simultané | Deux versions divergentes d'une base | Deux contenus préservés, pas d'écrasement | NOT_RUN |
| Suppression | Fichier absent / tombstone explicite | Pas de suppression distante | NOT_RUN |
| Hash différent | Bloc/ensemble incohérent | Refus, source préservée, pas de publication | NOT_RUN |
| Lien | Reparse point ou lien externe | Refus avant lecture/écriture externe | NOT_RUN |
| Appareil révoqué | Grant révoqué pendant plan/reprise | Refus et plus aucun accès | NOT_RUN |
| Crash | Interruption avant/après publication | Reprise après revalidation, jamais double application | NOT_RUN |
| Disque plein | Quota ou espace insuffisant | Suspendre/refuser sans purge ni destruction | NOT_RUN |
| Fichier verrouillé | Refus d'accès OS | Erreur explicite, pas de contournement | NOT_RUN |
