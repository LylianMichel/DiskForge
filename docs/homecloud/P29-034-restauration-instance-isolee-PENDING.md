# P29-034 (#347) — restauration sur instance neuve isolée

Script de test seulement : bash scripts/homecloud-restore-fixture.sh
(ne prend aucun chemin/argument, test Rust crée ses propres fixtures).
Adaptateur privé, vérifie intégralement le reçu et manifeste avant
toute écriture, confirmation, nouvelle racine privée vide, séparée
de l'archive, comptes re-provisionnés par maintenance de confiance avec
exactement les IDs attendus. Ne sauvegarde ni récupère password/session
ou secret : identité réelle de re-provisionnement à valider DEV.
Chaque blob restauré via même stage exclusif/NOREPLACE/readback SHA,
inventaire destination final exact. La base reconstituée en mémoire
est rendue disponible uniquement après le succès complet. Si incident
ou collision, aucun service publié, aucun effacement ; racine partielle
conservée et refusée lors d'un nouvel essai. Nouvelle racine requise.
Aucun grant/session/audit historique réactivé.
Test : deux comptes, deux contenus distincts, ACL positives/négatives,
anciens token/session refusés, versions et quotas inchangés, source intacte,
destination non vide, compte manquant, confirmation absente refusés.
Script 1/1 + 38/38 suite Rust Linux exécutés avec succès.
#37/#173/#195. Gate DEV PENDING : persistance réelle DB, journal crash,
chiffrement/coffre/identités, Windows/PostgreSQL/TLS.
