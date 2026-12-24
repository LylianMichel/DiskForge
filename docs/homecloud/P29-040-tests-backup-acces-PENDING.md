# P29-040 (#353) — tests backup et accès

Fixture 2 comptes, 2 fichiers, 1 grant. Capture puis restauration
de la base et des blobs sur instance neuve. Attendu/observé : compte
A avec password B et inversement refusés ; jeton session/grant
ancien refusé ; compte A ne liste/charge pas B et inversement ; chaque
propriétaire lit son octet exact ; audit des grants vide à la reprise.
Zéro output pour refus. Test d'intégration direct réel Linux ajouté
au corpus : 44/44 tests Rust réussis, commande cargo test --release
--offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml.
Les preuves #345–349 demeurent : corruption, version/trash, quota,
nouvelle racine et espace. Aucune exposition de l'archive à un client ;
adaptateur maintenance privé uniquement, pas de test d'un endpoint
admin prétendument sécurisé. #177/#180/#181/#195.
Service LAN/TLS, persistance comptes/chiffrement, matériel réel et
recette UI restent PENDING DEV, pas de serveur ni donnée réelle.
