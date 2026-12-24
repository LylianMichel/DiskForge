# P14-027 / DFU-021 — Comparateur visuel natif (tranche non destructive)

## Couverture des tickets existants

Inventaire GitHub du moment : 222 tickets uniques (179 ouverts, 43 clos ; deux tris inverses des ouverts se recoupent). Les références de roadmap et leurs critères sont conservés.

| Besoin | Ticket(s) exact(s) | Suite |
|---|---|---|
| Deux panneaux FileForge et glisser-déposer | #105 P11-018, #108 P11-020, #109 P11-021, #113 DFU-014 | Intention visuelle seulement, aucune autorité déduite d'un drop ou d'une ligne. Sélection fichier/dossier et confirmation natives indépendantes. |
| File de tâches, progression, annulation | #110 P11-022 + #26 P07-026, #113 DFU-014 | Réutiliser propriétaire et journal communs ; commencer par intentions en attente distinctes de jobs réels, démarrage volontaire et sélection native. |
| Pause/reprise effective de transfert | Extension #110 P11-022 | Nécessite worker coopératif et preuves de continuité/identité/partiel ; ne pas présenter la pause d'attente planifiée #170 P14-030 comme pause de transfert. |
| Vérifier avant déplacement inter-volume | #111 P11-023, #27 P07-027, #28 P07-028, #108 P11-020 | Réutiliser SHA/publication et preuve exacte ; aucune suppression ni déplacement ici. Une future suppression séparée demanderait confirmation et revalidation. |
| Comparaison gauche/droite, version modifiée, aperçu avant décision | #164 P14-025, #166 P14-027, #169 DFU-021 | Cette tranche : projection pure des observations natives validées, sans nouveau protocole. |
| Récupération simple | #173 P14-033 + #172 P14-032, #165 P14-026 | Le journal commun et récupération mono-fichier vérifiée existent ; sélection native et confirmation séparée continuent. L'aperçu de conflit n'est pas preuve de récupération. |
| Suppression/tombstones | #167 P14-028 | Hors tranche ; ne pas déduire une suppression d'une absence. |

## Tranche effectivement réalisée

Après choix/confirmation natifs de deux dossiers, le même manifeste validé alimente deux colonnes relatives source/destination. Présence d’un seul côté, différence de contenu sans sens établi, version modifiée relativement à une base commune, conflit structurel/concurrent et état indéterminé disposent de traitements visuels et de libellés distincts. Absence affichée « Non observé » ; rien ne permet d'affirmer une suppression. Le mode conflit affiche la révision commune uniquement si le rapport natif l'a prouvée, et un aperçu gauche/droite de l'écart sélectionné avant les choix humains existants.

Aucun nouvel IPC, aucune lecture de fichier au clic, aucun chemin absolu, aucun hash brut dans cette vue, aucun drop, aucune copie initiée automatiquement. L'aperçu est celui des métadonnées relatives/états observés, pas le contenu du document ou un snapshot de sauvegarde. Les boutons de décision préexistants, leurs autorisations natives et le moteur de copie/restauration restent inchangés. La liste reste bornée aux 100 observations natives et respecte la troncature.

## Tests et validation

Vérifier comparaison source/destination, libellés/contrastes associés, cas absence/indéterminé, sélection et aperçu de preuve sans bouton d'action ; conserver les tests de comparaison, de conflits et de restauration existants. Validation humaine Windows et contraste manuelle UI à faire sur les vrais dossiers choisis.
