# P11-015 / #102 — Navigation locale à onglets (préparation S10)

La logique pure `Navigator` conserve au maximum 16 onglets, chacun avec son historique borné (64 visites) et curseur indépendant, et 64 favoris. Elle utilise `FileCatalog` et les références #92, sans demander un chemin système. Une racine et un dossier sont distingués ; un autre volume s'ouvre dans un autre onglet. Le retour/suivant et un favori revalident la cible via le service read-only avant de modifier le curseur. Échec, disque indisponible, lien, cible non-dossier, onglet inconnu ou favori absent restent explicites et l'état est conservé. Une navigation nouvelle tronque l'historique futur ; une visite identique ne le duplique pas.

Le catalogue en mémoire et les mocks sont les seules preuves actuelles. Aucun droit durable, chemin autorisant, IPC, stockage, ouverture OS ou modification native. Les labels Unicode restent des données d'affichage ; la sélection réelle relève de #98 et #101. L'interface Stitch/Explorer historique et les flags restent inchangés.

Tests : `cargo test --locked --offline --manifest-path crates/diskforge-domain/Cargo.toml`, formatage et build du même crate. Gate #101 et #96 non validées à la préparation ; pas de publication, fusion ou V2 annoncée.
