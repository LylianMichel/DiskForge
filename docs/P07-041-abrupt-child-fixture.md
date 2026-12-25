# P07-041 — Interruption brutale d'un processus de test (section 6)

Base de travail exacte : `a98668f5bbd1ca6ef92bba518908f7069e24cfaa`. Ce test
cible seulement l'interruption brutale ; il ne valide pas les autres cas
de sécurité de #41 ni un GO de release.

## Précondition et scénario

La suite native exécute `transfer::operations::tests::abrupt_child_termination_preserves_uncertain_journal_and_source`.
Le parent engendre uniquement son propre exécutable libtest, filtre exact.
L'enfant crée exclusivement un répertoire temporaire inédit, dont le nom
est dérivé d'un nonce numérique et de son PID effectif. La fixture comprend
trois blocs synthétiques connus, un dossier de destination neuf, une
sentinelle sans lien avec la copie et un journal SQLite neuf. Aucun chemin
utilisateur, accès privilégié, service, disque réel débranché ou suppression
de fichier préexistant.

Deux essais distincts :

1. La copie a écrit son premier bloc. Le journal a déjà enregistré l'état
   `copying` et le nom du partiel, mais son compte durable de progression
   est encore zéro. L'enfant signale ce point avant tout bloc suivant.
2. Tous les blocs ont été relus et le journal a enregistré `verified`,
   taille/hash et partiel. Le callback bloqué signale ce point avant toute
   publication.

Après réception du marqueur exact, le parent termine brutalement **cet
enfant de test uniquement** via Child::kill, attend sa sortie non réussie,
puis réouvre le journal. Ce n'est pas une annulation coopérative ni une
panique simulée ; aucun destructeur de l'enfant n'est nécessaire pour la
preuve. Le timeout ferme le test en échec, jamais en autorisation de publier.

Attendu : une seule ligne non terminale, `NeedsReview`,
`manual_review_required=true`, partiel attendu, source et sentinelle
inchangées. Le partiel doit contenir exactement le premier bloc (cas 1) ou
la totalité vérifiée (cas 2), sans destination publiée. Deux réouvertures
successives doivent garder les observations et les fichiers identiques :
pas de reprise, nettoyage, réinterprétation en succès ni publication
automatique. La suppression de la fixture à la fin vise seulement le
répertoire temporaire neuf attesté par le marqueur de l'enfant.

## Exécution reproductible

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::operations::tests::abrupt_child_termination_preserves_uncertain_journal_and_source -- --exact --nocapture
```

Preuves attendues : `P07_041_ABRUPT_CHILD_copying_PASS`,
`P07_041_ABRUPT_CHILD_verified_PASS`, résultat 1 test réussi, aucun ignoré.
La suite native ordinaire Linux/Windows exécute également ce test. Les
résultats doivent être relevés sur le candidat exact ; une CI antérieure
ne compte pas pour ce nouveau cas.

## Limites

Ce scénario réel d'arrêt processus ne simule pas une coupure d'alimentation,
une perte de cache disque ou un débranchement USB. Le callback de publication
est volontairement bloqué avant sa mutation ; il n'atteste pas l'arrêt
pendant/après un rename natif Windows (cas simulés distincts déjà présents),
ni la récupération d'un processus applicatif avec WebView ou service.
Le redémarrage système, veille, restauration après panne matérielle et
validation Windows cible restent séparés. Aucune reprise automatique n'est
ajoutée. #41 reste ouvert tant que tous ses critères et décisions ne sont pas
justifiés.
