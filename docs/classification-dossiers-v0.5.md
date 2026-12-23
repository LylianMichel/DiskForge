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
L'intégration de #32 se prépare après #30 puis #31, sans changer les contrats existants.
Le résultat est affiché comme badge de classification, pas comme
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

## Intégration préparée à partir de #30 et du patch #31

Le module est exposé via `pub mod directory_classification;` dans la crate
native. La fonction privée de projection est appelée uniquement par les parseurs natifs #30 pour les manifestes Steam/Epic valides,
sans croire une déclaration du renderer. Le constat construit est :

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

Pour un client inconnu ou une ligne non corroborée, le helper privé reçoit
un indicateur de corroboration faux et produit
`managed_by_client: EvidenceState::Unknown`, jamais `AbsentCorroborated`.
La projection backend renvoie `label.code()` et `label.explanation()`.
Le rapport natif inclut un objet `directory_classification` composé uniquement
des deux champs `code` et `explanation`. Les preuves de présence et la politique
de migration #31 restent indépendantes : même si un dossier Steam est absent
ou si Epic fournit un chemin déclaré non ouvert, le manifeste révèle une
gestion par client, non une installation fonctionnelle. Les adaptateurs
non pris en charge restent inconnus ; aucune absence n'est corroborée.

Le tableau affiche le badge à côté de la présence du dossier et son explication
dans le panneau d'inspection. Un badge inconnu, protégé ou inaccessible
n'autorise rien. Toute classification absente, mal formée ou incohérente
(par exemple un candidat ordinaire injecté dans un inventaire de jeux)
est ramenée à `unknown`. La démo reste fictive, sans classement natif.
Le guide Steam officiel #31 ne peut s'afficher que pour une classification
cohérente de jeu géré et un plan natif conforme ; il reste strictement
informatif, sans invocation et sans activation du bouton de migration.
Ne jamais déduire « déplaçable » d'une taille ou d'un filtre. La catégorie
« candidat » est réservée à un dossier sélectionné dont les preuves ont été
établies indépendamment par le backend ; le vérificateur de #33 et sa
confirmation séparée restent obligatoires. Aucun adaptateur actuel ne
corrobore toutes ces absences dans un dossier de jeux ; aucun candidat
n'est donc projeté par cette vue. Non évalué = inconnu.
Après câblage, exécuter `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml directory_classification`,
puis la suite native et frontend, et la CI ARM64 après intégration. Un jeu
provenant d'un manifeste détecté ne doit jamais être présenté comme
directement migrable. Les tests natifs conservent les assertions #30/#31 et
ajoutent la projection limitée aux deux champs, les manifestes valides avec
et sans dossier observé et le défaut inconnu des clients non pris en charge.
Les fixtures frontend vérifient les classifications absentes, mal formées,
protégées, inaccessibles, inconnues et le refus d'une classe candidate
inappropriée malgré un guide injecté. Aucun chemin personnel, système ou DRM
réel n'est inspecté ; aucun dossier n'est déplacé ou modifié.

### Validation locale de l'intégration

Le 24/12/2026 sur Linux x86_64, Rust/Cargo 1.100.1 et Node 24.24.0 : base
#30 `babeb375` + patch #31, vérifiée identique au tree
`83b9df33b4abe7469321891b932d341d8673686c` du commit
`2faf6b67f700cd55993091fedda35bd0aee7c43e` de la PR #208.
Tests réalisés sur le diff #32 uniquement :

- `cargo fmt --manifest-path crates/diskforge-native/Cargo.toml -- --check`
  réussi ;
- `cargo test --locked --offline --manifest-path crates/diskforge-native/Cargo.toml` :
  **54/54 tests natifs réussis**, incluant les 48 tests de #31, les cinq
  tests de classification (135 combinaisons) et le test de projection.
  Les preuves #30 de manifestes avec/sans dossier et de liens refusés
  restent contrôlées ; les nouvelles assertions ne rendent aucun guide
  opérationnel. L'entrée Windows native est indisponible sur Linux,
  ce qui est elle-même testée ; les avertissements de code Windows
  non exécuté sur Linux ne sont pas un résultat matériel ;
- `npm ci --offline` réussi, `npm run build` réussi (TS/Vite),
  `npm run test:frontend` : **8/8 scénarios DOM réussis**, incluant le
  scénario #31 initial et le nouveau scénario de classification invalide,
  manquante ou contradictoire. Le bouton de migration est désactivé
  dans tous ces états et dans la démo ; aucun guide contradictoire,
  aucune navigation et aucune instruction automatique ne sont activés.

L'intégration et la CI Windows ARM64 de #32 sur le vrai `dev` restent à
obtenir après fusion de #31 ; aucun exécutable ni bibliothèque personnelle
n'a été testé ici. Le développeur validera les fixtures réelles du sprint,
pas un déplacement de jeu. Aucun tag et aucune clôture du jalon #34
ne sont présumés.
