# P07-015 — Agrégats des métadonnées

Le moteur de domaine calcule à partir de toutes les entrées observées, et non de l'échantillon IPC de 100 entrées. `ScanReport::aggregates()` fournit le contrat au futur affichage.

- Dossier : taille logique récursive, nombre de fichiers, nombre de tailles inconnues. Les sous-dossiers sont inclus exactement une fois ; ne pas sommer des niveaux imbriqués dans une treemap.
- Type : extension normalisée en minuscules sans point, ou absente (les fichiers sans extension restent distingués). Chaque fichier appartient à une seule classe.
- Une taille inconnue ou un débordement n'est jamais présenté comme zéro. Les sommes des tailles connues sont distinguées du total logique.
- Les dossiers vides ont zéro fichier et zéro octet logique. Liens et entrées inconnues ne sont pas assimilés à des fichiers ordinaires.
- Les chemins doivent être sous la racine observée ; doublons du même chemin et conflits fichier/dossier sont refusés. Aucun accès au système de fichiers n'est effectué par l'agrégateur.
- Un rapport partiel ne décrit que les entrées observées ; le consommateur doit conserver `complete` et le statut du scan. Pas d'estimation des octets alloués ou récupérables, ni de persistance à ce stade.

## Vérification Linux

Rust 1.100.1 : 10 tests domaine (dont 4 nouveaux) et 16 tests scanner (dont une fixture réelle avec 113 fichiers et 235 octets) réussis. La fixture démontre que les agrégats utilisent aussi les fichiers au-delà des 100 entrées affichées. Validation Windows ARM64 par CI restante.
