# P11-006 / #92 — Contrats et modèles (préparation)

Le module métier pur ne dépend pas du crate natif. Il partage `EntryKind` existant ; `Identifier`, `EntryRef {root_id,id}`, `FileItem {entry_ref,display_path,kind,size_bytes,modified_unix_seconds}` reprennent la sémantique du contrat DFU-005 #80. L'adaptateur natif futur devra convertir ces objets sous contrôle du backend, y compris les références optionnelles (cache, observation inconnue) et `RootOrigin`. Les IDs de fixture ne sont pas des capacités et ne doivent jamais être réutilisés comme autorisation réelle. Ni sérialisation IPC ni nouvelle API Tauri dans ce ticket.

| Entité | Modèle | Invariants |
|---|---|---|
| Tab | ID, référence courante, historique | historique borné (64), même racine |
| Bookmark | référence, libellé | libellé non vide, borné, sans contrôles/bidi |
| FileItem | référence, chemin d'affichage, type, taille/date optionnelles | données inconnues = None, taille zéro distincte, UTC secondes, borne JS |
| OperationIntent | ID, références source/destination optionnelles, type | structure vérifiée, toutes actions indisponibles, aucune exécution |
| SearchIndexRecord | référence, termes | mémoire pure, 64 termes maximum, aucun index ni scan persistant |

`FileCatalog::list` / `metadata` sont les interfaces de lecture. `ListRequest` exige une racine cohérente, offset borné et limite 1–200 ; `FileError` distingue entrées invalides, racine étrangère, absent, non-dossier, indisponibilité, permission, annulation. Aucun effet de bord. Aucun accès utilisateur, OS, SQLite, réseau ou privilège. La fixture est uniquement une racine virtuelle X: avec dossiers, fichier vide, mesure inconnue, lien non navigable et fichier Unicode. Le CLI indique explicitement fixture. La pagination n'est qu'une preuve du contrat en mémoire, pas une fonctionnalité native ou UI du futur P11-010.

Architecture cible : façade UI existante → contrat versionné DFU-005 → service de racines/handles DFU-006 + index partagé DFU-007 → opérations sécurisées DFU-008. L'intégration et les choix de périmètre restent à valider avec le développeur avant activation.
