# #125 supports/limites
Dépend #124/#119, #98 exact f424cd0b... : 4096 observations / 4096 octets affichage, pages ≤200. 3 tests synthétiques; 50k refus actuel; conception streaming bornée #124, pas cap augmenté. Futur VM seule avec fichiers fictifs NTFS, chemin Unicode/long, ACL, lien, absence/coupure injectée et 50k, mesure et revalidation. SMB unsupported, aucun partage/montage; supports amovibles réels uniquement après autorisation. Ne pas débrancher D. Réutiliser P07 #35/#36/#38/#40–44. Pas de preuve native.

## Recette native physique complémentaire — 26/12/2026

Sur Windows 11 ARM64, volume NTFS et copie de développement isolée du commit `c58e95892660a4cbad037032872aa85d609ad185`, Rust/Cargo 1.100.1, deux essais ont réussi (2/2, 4,41 s d'exécution après formatage). Les répertoires sont uniques, les fichiers fictifs et le code produit reste inchangé. Le nom local du fichier de test a été remplacé par `fileforge_ntfs_support_boundaries.rs` pour l'intégration. Reproduire sur la CI Windows avec :

```powershell
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test fileforge_ntfs_support_boundaries -- --test-threads=1
```

- Chemin de plus de 260 caractères avec composants Unicode, navigation par les références du catalogue, taille de 13 octets et contenu témoin inchangés.
- 4097 fichiers vides : sélection initiale refusée, aucune liste tronquée, 4097 fichiers intacts. Après suppression par le harnais de son seul fichier fictif supplémentaire, nouvelle sélection de 4096 fichiers, pages de 200 et dernière de 96. La première tentative du harnais avait attendu le refus après sélection ; corrigée pour vérifier le refus réel dès la sélection, sans changer le produit.

La compilation et ces tests ne prouvent ni SMB, ni support USB retiré physiquement (Windows présente le volume comme Fixed), ni catalogue de 50 000 entrées, ni parcours graphique. Les dépendances #124/#119, les autres critères #125 et la validation finale restent ouverts. Aucun changement de permission, runtime, support ou plafond.
