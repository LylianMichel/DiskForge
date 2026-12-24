# #171 P14-031 — fichiers volumineux et quota (préparation)
Dépend #170 + #169 ; IA P0 S20. Pure calcul sur observations fictives ; taille
8 Go sans allocation, zéro ≠ inconnue, JS safe/checked sums, pending inclus,
quota de versions et marge P07 64 Kio, mémoire bloc bornée. Approximations :
octets logiques, pas allocation réelle, overhead DB ou métadonnées. Résultat
positif = recheck propriétaire natif, jamais réservation ou droit. Disque plein,
quota, espace inconnu/overflow : refuser/suspendre, aucune purge ou suppression.
Réutiliser quota/offset/blocks #160 et journal #28/#37, politique retention #173
à valider. Aucun nouveau gestionnaire de quota concurrent. La vraie allocation
et le contrôle concurrent du volume restent à prouver.
