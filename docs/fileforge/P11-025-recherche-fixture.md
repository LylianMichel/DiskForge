# #114 P11-025 — Recherche locale récursive annulable (modèle de préparation)

Dépend #113 et #112 (gates non validées). Ce modèle n'est ni scanner ni
UI/IPC. Il distingue filtre sur snapshot existante et intention de
recherche live fictive, scope/révision/génération, demande d'annulation
vers owner puis observation d'ack, résultats tardifs rejetés, partial,
cached, zéro complet et état incertain. Aucun effet réel ; booléen
`explicit_fixture_intent` simule seulement une action, jamais consentement
natif. Les résultats d'une génération/révision différente sont stale ;
après demande annulation, compte tardif refusé, completion tardive marquée
besoin de revue. Les totaux observés sont bornés et monotones.

À intégrer seulement sur la vraie FileForge validée : #82 scanner unique,
token de cancellation et permissions root existants, #80 corrélation
JobRef adaptée sans inventer nouveau contrat, maquette recherche #78.
Une recherche live exige sélection native et opt-in/confirmation
appropriés ; le modèle pur n'autorise aucun scan. #114 reste PENDING.

## Placement de préparation dans DiskForge

Ce prototype est exclusivement testé par le harnais interne `crates/diskforge-native/tests/p11_s12_search_fixture.rs`, sans module enregistré dans le crate de production, sans autre crate/lockfile, worker, index, DB ou IPC. Les dépendances serde/serde_json existent déjà dans diskforge-native. Réutiliser #82 ScanIndexReader, domaine et politique de chemins #81 lors d’une intégration ultérieure. Aucun test de cette préparation ne prouve la visibilité UI native, l’accès effectif, la récursivité, la purge réelle ou la persistance ; ces critères et le gate #113 restent PENDING.

**Preuve du déplacement test-only** : compilation Rust 1.100.1 du harnais cumulé avec les bibliothèques serde déjà compilées du projet, **5/5 tests purs cumulés réussis**, aucun échec/ignoré. Le futur SHA parent #113 et les tests Cargo intégrés restent PENDING ; aucune UI/DB/scan réel ni clôture.

**Vérification Cargo sur parent #113 exact** `bc980c14818c1ee41e98e82bca893b99a2b66c3f` : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_s12_search_fixture --offline` Linux **5/5 PASS**, 0 échec/ignoré. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native et consentement DEV PENDING.

## Branchement complémentaire : annulation de la vraie projection native

- La recherche opt-in existante s'exécute sur les métadonnées récursives
  du scan natif complet déjà observé, non issu du cache. Elle ne relance
  aucun scanner ni accès en lecture au contenu. Annuler la projection ne
  stoppe pas le scan partagé et n'efface pas son éventuel cache.
- Le job est un identifiant numérique monotone et sûr pour JS, rattaché à
  l'exact tuple racine/scan/révision. Un seul job actif ; une annulation
  arrivée avant son démarrage ferme l'identifiant sans stocker une liste.
  Un job ancien, parallèle ou d'un autre scope est refusé. L'effacement
  de la projection révoque le scope et annule son job.
- L'annulation native signale un jeton atomique sans attendre les verrous
  du catalogue/de l'index. Le filtre, les petits tris (512 lignes maximum
  par run), leur fusion et la pagination vérifient le jeton aux points
  d'interruption. L'index est limité au plafond scanner de 1 000 000
  lignes (100 000 par défaut), deux vecteurs temporaires bornés de références
  au plus, et un résultat de 100 lignes. Aucun résultat partiel n'est
  renvoyé. Le scope et
  l'identité de racine sont revérifiés avant publication.
- Le bouton Annuler la recherche masque immédiatement les résultats et
  attend la fin de la tâche et l'ack exact ; en cas d'échec de l'ack, aucun
  résultat n'est affiché et le message reste explicite. Une réponse reçue
  après annulation est rejetée même si le calcul s'était terminé juste
  avant la commande. Nouveau scope ou adaptateur = nouvel espace UI.
- L'IPC supplémentaire n'accepte que scope et ID, sans chemin libre,
  sans permissions ni plugin. Les exclusions restent celles de la
  projection du scan, **pas** des exclusions avant inspection du scanner
  (#118). Aucun accès aux répertoires hors racine, ni index persistant,
  ni activation release. La recette Windows/clavier et gates restent
  distinctes des preuves cloud.
