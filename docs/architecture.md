# P07-006 — Architecture du socle

Proposition : un cœur Rust pur, indépendant de Tauri et SQLite, et un frontend React/TypeScript. Aucun droit système ou réseau requis.

| Couche | Rôle |
|---|---|
| crates/diskforge-domain | Entités, règles sans I/O, contrats Inventory et FixtureInventory |
| src-tauri/src/commands | Frontière IPC ; à ouvrir uniquement au ticket concerné |
| src-tauri/src/domain | Accès au cœur pur |
| src-tauri/src/services | Orchestration des futurs scans et transferts |
| src-tauri/src/adapters | Futurs accès OS et SQLite derrière les contrats |
| src/pages, components, features, lib | Affichage et composition de la fixture |
| migrations | Futurs scripts SQLite versionnés |
| tests | Fixtures fictives, futurs tests d’intégration et E2E |

## Contrats actuels

- `Inventory.volumes()` → volumes fictifs ; id stable, chemin et espace libre facultatif.
- `Inventory.entries(scan)` → fichiers fictifs du volume DEMO/A ; tout autre chemin rejeté.
- `total_file_size(entries)` → somme des fichiers ordinaires en octets, sans compter dossiers ni liens ; refus si taille inconnue, chemin vide ou dépassement.
- `DomainError` : chemin invalide, taille inconnue, dépassement, accès refusé, annulation et indisponibilité. Les trois derniers préparent les adaptateurs futurs, ne prouvent pas leur mise en œuvre.
- `Duplicate`, `MovePlan` et `TransferJournal` : modèles seulement ; il n’existe encore ni détection réelle, ni transfert, ni persistance.

La fixture JSON de l’interface et la fixture du domaine contiennent les mêmes trois fichiers synthétiques, soit 15 octets. L’écran ne déclenche aucune commande native : il constitue un premier aperçu, non un scanner.
Les tailles réelles/logiques et les chemins sûrs seront validés à la frontière native. Les dates sont en secondes Unix (UTC). Les inconnues ne deviennent pas des zéros.

SQLite : créer la migration et tester les lectures/écritures au ticket de persistance. Ne pas connecter de compte, utiliser de droits élevés, ni lire les données personnelles dans ce socle.
