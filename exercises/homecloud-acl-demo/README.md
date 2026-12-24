# Mini-exercice original P29-004 (#317)

Créer deux comptes **fictifs** et vérifier que chaque utilisateur ne lit
que ses données. Ici, les « comptes » sont deux variantes d'enum ; aucune
connexion, DB, session ou preuve d'identité réelle. La fonction pure filtre
deux métadonnées fictives par identifiant de propriétaire.

Commandes réalisées depuis la racine (Linux cloud, Rust 1.100.1) :

```sh
mkdir -p /tmp/diskforge-p29-out
rustc --edition=2021 exercises/homecloud-acl-demo/main.rs -o /tmp/diskforge-p29-out/homecloud-acl-demo
/tmp/diskforge-p29-out/homecloud-acl-demo
rustc --test --edition=2021 exercises/homecloud-acl-demo/main.rs -o /tmp/diskforge-p29-out/homecloud-acl-tests
/tmp/diskforge-p29-out/homecloud-acl-tests
```

Entrée : compte choisi et tableau d'objets artificiels. Sortie : labels des
objets du compte, sans lire les fichiers. Erreur logique : ne pas filtrer
par propriétaire expose les labels des deux comptes ; test invalide :
Bob ne voit pas un tableau contenant uniquement l'objet d'Alice.

DEV PENDING : refaire l'exercice et expliquer pourquoi l'enum et le filtrage
ne sont pas une authentification/ACL serveur. #4/#90/#139 historiques
réutilisés sans les remplacer. Test réel attendu sur serveur isolé ultérieur :
deux comptes distincts, upload puis versions, partage temporaire et
restauration ; aucune intégration réelle dans ce ticket.
