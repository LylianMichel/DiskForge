# P11-012 (#99) — Métadonnées et fil d’Ariane

Préparation sur les contrats P11-006 et le catalogue/pagination P11-010 (#97). Dépend de P11-011 (#98) et DFU-012 (#96), qui doivent être intégrés et validés avant publication/validation. Réutilisation des références P07-011/012 (#11/12) ; aucun nouveau moteur de fichiers.

## Contrat et interface

- Le catalogue fournit explicitement `inspect(EntryRef)` et `breadcrumb(root_id,parent)`, en plus du contrat de listage existant. Le libellé et le fil d’Ariane ne sont jamais déduits d'un chemin brut ou reconstruits à partir d'une concaténation.
- Les objets d'affichage `DisplayMetadata` et `BreadcrumbItem` ne transportent aucun chemin. Le renderer utilise des IDs corrélatifs bornés à la racine ; les références ne constituent pas une permission. Le dernier élément du fil correspond à la sélection courante, les ancêtres sont uniques ; le premier représente la racine. Le service futur doit fournir une chaîne authentique, pas accepter une chaîne inventée par le renderer.
- Le composant `FileForgeMetadata` apparaît dans `FileForgePagination`, en mode fixture. Le bouton Détails sélectionne une entrée ; le nom, type, octets logiques et horodatage UTC sont affichés, y compris zéro et mesure indisponible distincts. Les labels de breadcrumb sont des boutons clavier/navigables (entrée active marquée aria-current).
- Navigation par identifiant exclusivement. Les valeurs d'un autre root, IDs invalides, labels ambigus (contrôles/bidi/chemins), mesure incohérente, cycles ou réponses périmées ne sont pas affichés. L'adaptateur de détails doit être explicitement le même objet que le catalogue de listage et ne peut pas basculer implicitement sur une fixture en mode natif.
- Les entrées fictives refusées ou absentes présentent les états d'erreur ; aucun accès système, IPC, cache de données réelles ou privilège ajouté. Le catalogue #98 autorisé est la future source du backend et n'est pas remplacé par le renderer.

## Recette

```sh
npm run build
node --test --test-concurrency=1 tests/frontend/fileforge-pagination.test.mjs tests/frontend/fileforge-metadata.test.mjs
```

Le test DOM vérifie métadonnées, zéro/inconnu, Unicode, refus root/label/mesure, fil d'Ariane et navigation racine, état indisponible, données tardives rejetées et non-substitution de fixture au natif. La preuve cloud DOM ne remplace ni validation graphique et clavier cible par DEV ni autorisation de véritables dossiers. Intégrer après #98 et rejouer le pipeline complet ; ne pas fermer #99 avant ces portes.

### Preuve locale (24/12/2026)

Sur la copie cloud Linux S9 préparée (DFU-012 local 710b6df), avec les fichiers exacts de #97 : build TypeScript/Vite réussi (2271 modules), 2/2 suites DOM ciblées (#97 et #99) réussies. Le contrat native #98 n'est pas activé/testé par ce rendu. Au futur raccordement de racine native, monter l'interface avec une clé de session/racine pour repartir de parent/offset/selection vierges ; ne pas réutiliser les métadonnées/ancêtres d'une sélection antérieure. Le service #98 doit prouver l'autorisation et rendre les références explicites. Le test DOM ne valide pas le système de fichiers, l'état de la CI intégrée ni une maquette visuelle sur Windows.

### Revalidation sur la chaîne préparatoire exacte #98

Reprise cloud du commit distant f424cd0b5a395766dba501d3bb0d720cf375f66a (arbre 016201e9018d19f86d312c7d3b7af7a45e3aa399) : le listage conserve le contrat S8 v1 partagé et son contrôle d'IDs uniques ; les DTO de détails sont strictement bornés, refusent propriétés supplémentaires et références incohérentes, et réemploient la validation des champs Entry. Le flag FileForge OFF, l'indisponibilité module et les routes historiques restent intacts. Build TS/Vite réussi (2273 modules) ; **15/15 suites frontend** réussies, dont contrat v1, pagination, métadonnées/fil et coque modulaire gate OFF. Garde statique IPC P07-041 réussie. Tests cloud Linux seuls ; pas de nouvelle permission, publication de PR ni preuve de validation DEV.
