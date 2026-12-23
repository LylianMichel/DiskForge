# P07-027 — Vérifier taille et SHA-256

Après `copy_to_partial`, le module natif `verify_partial` relit **un fichier source et le fichier partiel déjà ouverts**. La taille attendue est celle de `PartialCopy.bytes`. Aucune réouverture par chemin, aucun accès supplémentaire autorisé par le renderer.

1. Contrôler que les deux handles correspondent à des fichiers ordinaires de la taille attendue.
2. Revenir au début de chaque handle, relire par blocs bornés et calculer SHA-256 indépendamment sur chacun (y compris les fichiers vides). Refuser un EOF trop tôt, un octet en plus ou une erreur d'I/O.
3. Comparer les tailles, les empreintes et les métadonnées taille/date avant et après lecture. Une annulation ou modification détectée n'est jamais un succès.
4. Rendre un résultat `VerificationReport` (octets et empreinte), conserver source et partiel. Aucune publication, suppression, écriture de journal ou IPC dans ce ticket. La preuve correspond aux deux handles et à ce contrôle ponctuel ; elle ne protège pas de toutes les modifications concurrentes. Le ticket P07-028 doit recontrôler leur identité, stabilité et la destination avant toute publication sans remplacement.

Les tests utilisent uniquement des fichiers fictifs et des vecteurs SHA-256 connus (vide, `abc`), y compris différences de contenu de même taille au-delà du premier bloc, taille divergente et annulation. Aucun test sur données personnelles. Le test Windows ARM64 et la validation de la chaîne intégrée restent nécessaires avant une annonce utilisateur.
