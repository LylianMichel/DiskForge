# #110 P11-022 — Modèle pur de projection des jobs (PENDING)

Dépend #109 et #107. Le socle #83 possède déjà NativeTransferState, verrou,
journal, token et identifiant de copie. Ne pas paralléliser ces services.
Ce modèle est compilé uniquement dans le test d'intégration natif `p11_022_job_projection.rs`, jamais comme bibliothèque de production ; ni nouvelle file, ni nouvelle version IPC. Il emprunte les types
`JobRef`, `JobKind::Transfer`, `Progress` et `SafeNumber` du contrat
DFU-005 (arbre #82 vérifié) ; phases proposées de projection uniquement
(Queued, Selecting, Running, Verifying, Verified, Published, terminal).
Ne pas traiter ces nouveaux noms comme des statuts wire existants.

`DisplayModel` traite des observations synthétiques, refuse identifiants
inconnus/dupliqués, événements séquence périmée, plus d'un job actif,
plus de 16 lignes (borne de fixture, non capacité de production), progrès
hors limites, changement de total connu ou régression, vérification
avant volume d'octets entièrement observé, succès avant publication.
Une opinion d'annulation n'annule rien et ne change aucun état ; un job
vérifié ou publié ne propose pas d'undo. Reprise d'un état incertain refusée.
Les observations simulées ne sont pas un protocole renderer, ni une
preuve d'autorité, ni preuve de publication ; un futur adaptateur lie
les observations à NativeTransferState/journal et au JobRef authentique,
jamais au path/cache ou à une notification UI.

`tests/fixtures/p11_022_job_sequence.json` est une fixture pure : même identifiant à chaque phase,
0 puis 10/10 octets, vérification, publication. 100 % ne vaut pas succès.
Aucun IPC, worker, déclencheur, token, FS ou intégration d'écran. Ne pas
livrer le mini-harnais comme second moteur de file.

Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_022_job_projection`. Aucune dépendance ou crate nouvelle. Le diff de production sera ultérieur, révisé au SHA #109/#107 et #83 réellement intégré et validé.

## Résultat de préparation local

Linux x86_64, Rust stable 1.100.1 : **6/6 réussis**, formatage vérifié. 6 tests du harnais, types contractuels réels #82 ; aucune commande native exécutée. Les gates et l'intégration restent PENDING.
