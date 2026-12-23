# P07-004 — Découverte de Rust

Les trois fichiers artificiels de la fixture mesurent 3, 5 et 7 octets (sans retour à la ligne). Le programme ne modifie aucun fichier. Entrée : chemins fixes de ces trois fichiers ; sortie attendue : 15 octets. Une erreur de lecture est propagée avec `?`, un dossier ou un lien est refusé.

Depuis la racine :

```sh
cargo run --manifest-path exercises/size-demo/Cargo.toml
cargo test --manifest-path exercises/size-demo/Cargo.toml
```

## À faire personnellement
1. Expliquer le type `u64`, la différence entre `Result` et une valeur, et le rôle de `?`.
2. Créer un quatrième fichier fictif de deux octets et modifier la liste des chemins : retrouver 17 octets.
3. Essayer un chemin absent et reconnaître l’erreur, sans supprimer les fichiers du projet.
4. Exécuter les tests et noter les résultats sur la machine cible.

L'exercice fourni est un exemple commenté, pas la validation de l'apprentissage par le développeur.
