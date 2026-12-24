# P11-037 / #127 — mesure du catalogue natif (Linux cloud isolé)

**Observation exécutée** le 24 décembre 2026 à ~21:08 UTC (rejeu après durcissement des fixtures), sur le code
du commit `008277c3e0b439d0ddd4739185d184d58e382767` et le test opt-in
joint. Linux x86_64, noyau 6.18.64, système de fichiers temporaire
**tmpfs** (mémoire), Rust 1.101.0, Cargo 1.101.0, profil test debug
(non optimisé). Aucun accès au PC de l'utilisateur, au disque physique,
à un volume réel choisi par l'utilisateur ni à un fichier personnel.

## Protocole reproductible

Dans un checkout isolé, sans utilisateur réel ni partage réseau, sur un
volume temporaire local accepté par le moteur, avec les dépendances
verrouillées déjà disponibles :

```sh
cargo test --manifest-path crates/diskforge-native/Cargo.toml --locked --offline \
  --test p11_037_cloud_bench_observation -- --ignored --nocapture
```

Le test est ignoré par défaut et limité à Linux. Il crée ses seuls
dossiers temporaires uniques (création atomique mode 0700, vérification des
droits groupe/autres) et fichiers artificiels de 1 octet (création exclusive
mode 0600), les retire
à la fin et ne lit pas de contenu utilisateur. Ne pas rediriger le
répertoire temporaire vers un dossier d'utilisateurs ou un partage.
Dimensions 10, 200 et 4 096 fichiers, noms ordonnés déterministes, 5
répétitions chacune, page 200, catalogue neuf à chaque répétition mais
cache OS non vidé. La première liste inclut la collecte et l'assemblage
des métadonnées ; le temps total inclut toutes les pages et assertions.
La reliste est celle de la première page du catalogue encore en mémoire
avec vérification de son total. Temps de création de fixture et
compilation hors mesure. Les statistiques p50 et p95 sont calculées
sur cinq observations : p95 par rang plafond est donc le maximum,
**pas** un SLO représentatif. Aucun seuil temporel ne décide du succès.

Résultat attendu : ordre, nombre, position de page et taille
correspondent à toutes les entrées, aucune omission. À 4 097 fichiers
(4 096 étant la limite actuelle), deux tentatives doivent produire
`Err(FileError::Unavailable)`, sans page partielle mise en cache.

## Résultat observé (ms, p50 / p95)

| Fichiers | Ouverture racine | Première liste | Toutes les pages + assertions | Reliste même catalogue |
|---:|---:|---:|---:|---:|
| 10 | 0,349 / 0,569 | 0,530 / 0,596 | 0,536 / 0,604 | 0,319 / 0,427 |
| 200 | 0,331 / 0,466 | 3,111 / 3,208 | 3,207 / 3,281 | 0,583 / 0,636 |
| 4 096 | 0,480 / 0,505 | 54,677 / 61,264 | 67,312 / 73,417 | 0,585 / 0,781 |

4 097 fichiers : refus `Unavailable` observé en 33,175 ms pour
la première tentative ; seconde tentative refusée également. Test
natif **1 réussi, 0 échoué, 0 ignoré** lorsque demandé explicitement
(durée totale 0,60 s, hors compilation). Aucun seuil de rapidité
ni affirmation de performance supérieure n'est déduit.

## Limites / validations restantes

- Ce sont des mesures du moteur **natif**, non des mesures du DOM ou
  de la maquette JavaScript ; elles ne sont pas extrapolables à NTFS,
  Windows ARM64/x64, SSD, HDD, SMB ou WebView2, ni à un cache disque froid.
- La répétition à 4 097 mesure le refus conservateur du plafond natif,
  pas une liste de 50 000 entrées. Le protocole original 50 000 est
  documenté séparément ; aucune prise en charge native de 50 000 entrées
  n'est démontrée et aucune limite n'a été augmentée. Le rapport
  historique `bench-observed.json` in-memory demeure inchangé.
- RSS, test Windows et comportement UI/annulation ne sont pas mesurés
  ici. Approbation du protocole et résultats par le DEV ainsi que toute
  future cible physique restent distincts. Aucune clôture de gate,
  release ni publication automatique.
