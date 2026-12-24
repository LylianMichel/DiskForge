# P29-030 (#343) — matrice IDOR

Fixture Linux, deux propriétaires, trois fichiers distincts. Un grant
exact ne permet pas de lire le fichier frère du même propriétaire,
un fichier étranger, ni un identifiant inexistant ; réponse identique,
zéro octet. Identifiants traversée Unix/Windows et codage percent
refusés par le contrat. Le bearer de partage est rejeté pour racines,
liste de dossiers, métadonnées, versions, corbeille, download privé,
mutation et audit. Lecture autorisée exacte, puis renommage et nouvelle
révision : ancien grant refusé. Pas d'API de liste globale.
34/34 tests Rust réels Linux. #155/#176.
Pas de réseau HTTP ni TLS, tests d'intégration API et cible DEV PENDING.
