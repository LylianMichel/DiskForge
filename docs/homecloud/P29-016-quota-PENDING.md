# P29-016 (#329) — admission transactionnelle du quota

Migration SQLite locale v2. Quota explicite par compte, réservations
par ID interne et propriétaire/dossier (FK composite), état
reserved/committed. Transaction BEGIN IMMEDIATE calcule somme des
réservations et objets comptés (y compris les uploads interrompus)
puis insère une réservation. Limites initiales de préparation:
16 Mio/objet, 64 Mio/compte, 256 Mio total, 128 réservations/objets.
Quota absent = refus ; quota inconnu jamais illimité. Zéro octet
reste une réservation comptée. Aucun quota sur un dossier étranger.
Aucune libération automatique si état du disque inconnu ; la future
réconciliation doit prouver l'absence de partie ou blob. Les données
fictives seedées dans la première migration ne sont pas un inventaire
de stockage réel ; migration/backfill production à valider.

Preuve réelle SQLite sur base synthétique : deux connexions et threads
concurrents essaient le même budget, une réussite et un refus, après
réouverture réservation toujours comptée. Autre compte isolé. Limite,
absence de quota, doublon et mauvais propriétaire refusés. Pas de preuve
quota espace physique, PostgreSQL, concurrence réseau ou production ;
pas d'accès à un compte ou stockage réel. #28/#160/#171 références.
