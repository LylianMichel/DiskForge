# P07-033 — Vérification d'un répertoire après transfert

## Périmètre

La bibliothèque native expose `transfer::directory_verify` et le worker `transfer::directory_compare`. L’assistant de transfert "Vérification de deux répertoires V0.5" déclenche deux pickers de dossiers natifs puis une confirmation explicite, sans chemin ni limite passés via IPC. L’ouverture réutilise la validation du volume local et les handles de dossiers sans suivi de liens (NTFS local sur Windows). Les sélections identiques, imbriquées, ambiguës, racines et dossiers système sont refusées. L’annulation et la réservation exclusive du transfert empêchent une copie DiskForge concomitante. Aucune modification ni journalisation automatique des fichiers ou chemins. Les opérations du module peuvent aussi être appelées par un worker natif sur des handles déjà validés.

1. Fermer le client de jeu et capturer le manifeste du dossier source, avant une opération approuvée.
2. Effectuer, le cas échéant, la migration **par la méthode officielle du client**. Ce module ne l'effectue pas.
3. Capturer et comparer le dossier de destination au manifeste de référence. Un résultat positif confirme uniquement l'égalité observée du contenu principal (chemins relatifs exacts, types, dossiers vides, tailles et SHA-256 des fichiers ordinaires).
4. Une différence, une entrée manquante/supplémentaire, un lien physique/symbolique, attribut incompatible, collision de casse, erreur E/S, changement détecté, annulation ou dépassement des limites produit un refus ; pas de preuve partielle.

```rust
use diskforge_native::transfer::directory_verify::{capture_manifest, verify_directory, ManifestLimits};
use diskforge_scanner::CancellationToken;

// source et destination : handles Dir obtenus via sélection native sûre, jamais des chemins arbitraires du renderer.
let cancel = CancellationToken::default();
let limits = ManifestLimits::default();
let reference = capture_manifest(&source, limits, &cancel)?;
let verification = verify_directory(&reference, &destination, limits, &cancel)?;
```

La preuve ne permet jamais de supprimer, écraser, renommer ou publier. Elle n'est ni un snapshot atomique ni un contrôle d'installation fonctionnelle (DRM, registre, manifestes de client). Pas de contrôle des ACL, flux secondaires NTFS, métadonnées étendues, propriétaires ou dates. En cas d'échec, la récupération s'effectue via le client officiel, pas par ce vérificateur. Les chemins relatifs peuvent être confidentiels : ne pas les exporter sans autorisation.

## Limites

- 100 000 entrées, 64 niveaux, 256 Gio de données et 10 minutes par capture par défaut ; plafonds absolus 250 000, 128, 512 Gio et 30 minutes. Les appels système bloquants ne sont pas interrompus de force.
- Noms ASCII portables uniquement (refus prudent des collisions Unicode et DOS), pas de flux NTFS ou alias 8.3, longueur relative max. 4096 octets, total des chemins max. 16 Mio. Les fichiers hors périmètre entraînent un refus, jamais un succès partiel.
- Les chemins enfants sont ouverts relativement aux handles parents sans suivre les liens ; contrôle d'identité, volume, répétitions de dossiers et attributs, métadonnées avant/après lecture et après réouverture. Même volume au sein d'un manifeste, les deux racines peuvent toutefois être sur des volumes différents. Un point de montage non détectable par l'identité de volume (par exemple bind mount Unix sur même système) n'est pas certifié comme absent. Pas de garantie face à une modification concurrente non observable : fermer les applications manipulant ces données et ne jamais utiliser cette preuve comme autorisation de suppression.
- Vérification du flux principal, aucune garantie concernant les attributs ou comportements de lancement.

## Tests

`cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml -- transfer::directory_verify::tests`

Fixtures temporaires artificielles uniquement : arborescence identique (dossiers vides, fichier vide, fichier multibloc), contenu différent à taille égale, dossier manquant, fichier supplémentaire, type différent, refus des limites, annulation, noms ambigus, attributs Windows, nom exact de casse différente, arborescence vide, collision de casse et lien symbolique Unix, lien physique. Aucun jeu installé et aucune donnée personnelle.


## Vérification manuelle native

Créer deux sous-dossiers de test distincts contenant un fichier fictif et un dossier vide ; fermer les applications les utilisant. Dans l’assistant de transfert, cliquer « Choisir deux dossiers à comparer », sélectionner la référence puis la cible, contrôler les deux chemins dans la confirmation et confirmer. Une égalité doit afficher le nombre de fichiers, d’entrées et d’octets vérifiés ; les fichiers restent présents. Modifier uniquement la fixture cible et relancer : l’égalité doit être refusée. Annuler une sélection ou une comparaison, choisir le même dossier ou un sous-dossier imbriqué : aucun résultat positif. Ne jamais utiliser un jeu installé, des données personnelles ou supprimer des fichiers à partir de cette preuve.

Le test DOM `tests/frontend/directory-comparison.test.mjs` injecte l’API native et vérifie l'absence de chemins IPC, succès, refus, annulation et désactivation de la copie pendant la comparaison. Il n’exécute pas de dialogue Windows réel.

L’IPC natif de comparaison est réservé à Windows NTFS local. Les tests portables Linux couvrent les algorithmes et fixtures, sans garantie de détection des montages bind de même volume.
