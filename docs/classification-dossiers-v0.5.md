# P07-032 — Distinguer dossier ordinaire et application installée

Note de décision (23/12/2026). Un chemin ressemblant à un dossier de jeu ne
prouve ni qu'il s'agit d'une installation fonctionnelle ni qu'il peut être
déplacé. Un nom, une taille, une empreinte, une extension, un manifeste trouvé
ou l'absence de manifeste ne sont pas un permis de déplacement. Cette
classification participe au critère de V0.5 : aucun transfert arbitraire de jeu
géré par un client ou DRM.

## Contrat et matrice

Le module pur `crates/diskforge-native/src/directory_classification.rs` reçoit
les constats établis par l'adaptateur natif sur un dossier sélectionné ;
aucun chemin, aucune chaîne de commande, aucune opération disque. Chaque preuve
est positive, absence corroborée ou inconnue. Seul un dossier local ordinaire,
sélectionné explicitement, pour lequel toutes les absences (gestionnaire de
client, application enregistrée, restriction) ont été corroborées peut être
affiché comme **candidat à une copie vérifiée** ; même ce statut n'autorise
ni écriture, ni suppression, ni migration. Un dossier de jeu détecté par
manifeste reste une application gérée et ne passe jamais dans cette classe.

| Constat | Classe | Comportement |
|---|---|---|
| Source système ou protection avérée | protected | Refus. |
| Droits refusés, lien/jonction ou partage | inaccessible_or_unsupported | Refus. Pas d'élévation ni de suivi de liens. |
| Manifeste du client corroboré ou enregistrement d'installation positif | installed_application | Aucun déplacement arbitraire ; politique native client #31 et refus éventuels. |
| Dossier explicitement sélectionné et garde-fous corroborés, toutes absences vérifiées | ordinary_folder_candidate | Copie vérifiée seulement après procédure et confirmation séparées ; aucune autorisation implicite. |
| Information manquante, preuve incomplète ou absence seulement supposée | unknown | Refus. |

Les champs du renderer ou les valeurs d'une maquette ne sont pas des preuves.
Le détecteur #30 lit les manifestes autorisés mais ne démontre ni l'absence
de DRM ni l'absence d'enregistrement d'une application ; les informations
non collectées demeurent inconnues. L'intégrateur doit conserver cet état
et ne pas transformer une absence d'observation en `AbsentCorroborated`.
Installer #30, puis #31, puis ce module sans changer les contrats existants.
Le résultat pourra être affiché comme badge de classification, pas comme
bouton « migrer ». Le vérificateur de répertoire #33 n'autorise pas davantage
l'effacement de source ni une jonction. Le ticket de validation #34 reste
nécessaire avant publication.

## Reproduction avec des fixtures artificielles

```bash
rustc --edition=2021 --test crates/diskforge-native/src/directory_classification.rs -o /tmp/diskforge-directory-classification-tests
/tmp/diskforge-directory-classification-tests
```

Le test exhaustif couvre 5 états de dossier et 3 états de preuve pour chacune
des trois catégories, soit 135 combinaisons. Il vérifie qu'une seule
combinaison est étiquetée candidate. Cas séparés : applications détectées,
inconnu, système, permissions et liens. Ces tests n'inspectent aucun disque
personnel et ne simulent pas la présence d'un véritable client ; intégration
du classifieur au parcours Windows à vérifier après le merge de #31.

Résultat observé en préparation : Linux x86_64, rustc 1.100.1, 5/5 tests
isolés réussis et rustfmt --check OK (135 combinaisons contrôlées).

## Wiring concret après fusion de #31

Exposer `pub mod directory_classification;` dans la crate native. Pour une
ligne du rapport de #30 dont la provenance a été corroborée par le parseur
natif (manifeste Steam/Epic), construire exactement ce constat :

```rust
use crate::directory_classification::*;

let label = classify_directory(DirectoryEvidence {
    directory: DirectoryCheck::Unknown,
    managed_by_client: EvidenceState::Present,
    registered_application: EvidenceState::Unknown,
    protection: EvidenceState::Unknown,
});
assert_eq!(label, DirectoryClassification::InstalledApplication);
```

Pour un client inconnu ou une ligne non corroborée, utiliser
`managed_by_client: EvidenceState::Unknown`, jamais `AbsentCorroborated`.
La projection backend renvoie `label.code()` et `label.explanation()`.
Le composant de la maquette peut rendre ce code comme badge (application
installée / protégé / inaccessible / inconnu / dossier ordinaire candidat),
et afficher l'explication à l'inspection ; ne jamais déduire « déplaçable »
d'une donnée de taille ou d'un filtre. La catégorie « candidat » est réservée
à un dossier sélectionné dont les preuves ont été établies indépendamment par
le backend ; le vérificateur de #33 et sa confirmation séparée restent
obligatoires. Non évalué = inconnu.
Après câblage, exécuter `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml directory_classification`,
la CI ARM64 et les tests frontend natif/démo existants ; un jeu provenant
d'un manifeste détecté ne doit jamais être présenté comme directement
migrable. Tester en plus les états de refus avec les fixtures et ne pas
inventer de détection réelle sur un poste utilisateur.
