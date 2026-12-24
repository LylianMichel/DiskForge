# DFU-033 — Conseils explicables locaux (préparation, désactivée)

Ticket #196, sprint 26, dépendance #186. Une projection TypeScript pure exploite les DTOs déjà présents du scan natif, pas un second moteur ni un modèle distant. Aucun IPC ou écran actif ne la consomme. `LOCAL_ADVICE_ENABLED` reste faux. Les résultats sont des suggestions et non des plans de transfert ou autorisations.

| Conseil | Preuve locale | Refus |
|---|---|---|
| Revoir les trois dossiers les plus lourds | analyse complète, datée de moins de 24 h, taille logique connue ≥ 1 Go, maximum trois | cache, résultat partiel, échec, erreurs, mesure absente ou incohérente |
| Revoir les doublons détectés | job terminé de la même analyse, nombre de groupes > 0, aucune erreur | job incomplet, autre analyse, échec, aucune preuve; aucune promesse de gain |
| Étudier la migration du plus gros dossier | deux identités de volumes distinctes, capacité libre observée dans les cinq dernières minutes ≥ taille logique | capacité inconnue/insuffisante, identité manquante ou identique, observation périmée |

Chaque conseil conserve le numéro et la date du scan; le conseil de migration ajoute la date de mesure de capacité. La taille n'est ni l'espace récupérable ni une garantie de copie (ACL, métadonnées, réserves, collisions et identité doivent être revérifiées dans le moteur existant lors d'une action explicite). Aucune suppression, modification ou transmission. Les étiquettes sont destinées à l'affichage local uniquement. Les mesures doivent provenir du backend de confiance; la projection n'est pas une frontière de sécurité ni une autorisation IPC.

Tests : `node --test tests/frontend/dfu-033-advice.test.mjs` (fixtures synthétiques, cinq scénarios). `npm run build` valide les types et la compilation quand les dépendances verrouillées sont disponibles. La pertinence sur les vrais rapports du PC, la validation de la DA Stitch et le raccordement natif restent à effectuer avant activation. Ni le ticket ni le sprint ne sont clos.
