# P11-013 (#100) — Ouverture de fichier via association OS (préparation bloquée)

**Critère de lancement réel NON satisfait.** Dépend de P11-012 (#99), de P11-011 (#98) et de DFU-012 (#96). Références historiques P07-011/012 (#11/12). Ce ticket prépare une politique de refus offline dans le crate métier ; aucune ouverture réelle, aucune commande Tauri/IPC, permission ou accès au disque. La V2.0 n'est pas livrée.

## Pourquoi ne pas appeler directement le shell

Une association Windows peut désigner une commande personnalisée ou un programme tiers ; le nom d'extension ou le type déduit d'un inventaire ne prouvent pas le contenu ni l'autorisation. Un chemin choisi initialement peut être renommé, remplacé ou redirigé avant que le lecteur ne le rouvre. Même si la chaîne de chemin est revalidée au moment de la sélection, la course et le changement d'association restent à traiter. Le shell ne doit jamais recevoir une chaîne du renderer, une commande de registre, des arguments libres ou un URI. Ne pas élargir les capacités Tauri pour contourner ce blocage.

## Politique pure préparée

`crates/diskforge-domain/src/fileforge/open_policy.rs` introduit un **modèle d'observations internes sans autorité**, non sérialisé, pour un futur adaptateur de confiance. Il ne crée ni ne remplace le token de racine #81/#98.

- Requête : référence d'observation scoped root/entry ; une sélection et génération natives indépendamment vérifiées sont nécessaires, pas le cache ni un ID fourni par le renderer.
- Deux observations consécutives doivent être cohérentes et correspondre à la sélection : racine locale NTFS, identité de volume/racine/fichier, génération, appartenance à la racine, fichier ordinaire, attributs admissibles, aucun reparse ni lien multiple ; nom, longueur, marqueur de modification et format doivent rester inchangés.
- Seuls des noms simples à extension unique et une observation de contenu correspondante (TXT UTF-8, PNG, JPEG) sont admis **pour examen ultérieur uniquement**. Exécutables, scripts, raccourcis, URL, flux alternatifs, extensions actives, double extension, noms réservés, contrôles et bidi, formats inconnus ou discordants : refus. Les observations de format sont des fixtures fournies au modèle ; la détection réelle du contenu reste à implémenter de manière bornée par le futur adaptateur.
- Revalidation incohérente : refus ; **même pour une paire d'observations valides le seul résultat possible est BlockedUntilNativeAssociationProof.** Aucun plan ne contient une commande, aucun code n'appelle ShellExecute, processus, URL ou association OS.

## Porte native à résoudre avant d'activer une ouverture

1. Autorisation claire via sélection/dialogue natif ; l'ID n'est jamais une permission. Reprendre et revalider la session/racine #98 sans nouvelle capacité, refuser réseau et supports/attributs non pris en charge.
2. Acquérir des handles non suiveurs de liens, prouver l'identité et la chaîne parentale dans le périmètre sélectionné, vérifier contenu et attributs sous bornes. Revalider après confirmation ; établir comment empêcher ou détecter les courses jusqu'à l'accès effectif par le lecteur.
3. Étudier l'association et le lecteur effectifs en contexte de compte normal sans exécuter de commande de registre, chaîne shell, URL ni élévation. Démontrer que la commande et le fichier ne peuvent pas être substitués entre vérification et ouverture, sinon conserver le refus. Si l'OS ne permet pas de borner ces garanties, différer le ticket plutôt que contourner le contrôle.
4. Essais ultérieurs uniquement sur Windows x64/ARM64 autorisé, répertoires/fichiers de test fictifs, scénarios d'échec explicites et audit des accès ; aucun fichier personnel. Une politique de prévalidation pure n'est pas une preuve d'ouverture ni de protection réelle contre un TOCTOU du système.

## Tests réels du modèle

```sh
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test fileforge_open_policy
```

4 tests ciblés couvrent le parcours bloqué même valide, refus des formats actifs/liens et noms spoilés, validation de la racine/sélection, réanalyse/identité/courses. Le 24/12/2026, sur la copie cloud Linux des contrats S9 préparés, les 25/25 tests du domaine ont réussi (dont ces 4 et les 21 précédents). Aucune opération réelle. Aucun résultat Windows revendiqué pour ce périmètre ; lancer la suite sur la base intégrée réelle après les dépendances. **Ne pas clôturer #100 et ne pas débloquer de lancement** tant que la porte native et le critère réel restent non prouvés.

Le contrat de racines #98 préparé réobserve les métadonnées no-follow et l'identité du dossier, **mais ne constitue pas encore une preuve d'identité du fichier jusqu'à l'exécution par un lecteur**. Ce modèle de préparation est donc autonome et n'ajoute pas de route à cet adaptateur. Ne pas convertir son résultat bloqué en permission native ni dupliquer son registre de racines.

### Revalidation sur chaîne préparatoire exacte #98/#99

Le 24/12/2026, reprise cloud de #98 (f424cd0b5a395766dba501d3bb0d720cf375f66a), intégration UI #99 (33f3ff315a6243f7add1d20d36bc40382fd7c08a) et prévalidation pure : 25/25 tests du domaine réussis (21 auparavant +4 refus/candidat bloqué), formatage et build tous targets du crate réussis ; #99 a également obtenu 15/15 suites frontend et build vert. Garde statique IPC P07-041 passée. Le flag module OFF, capacités, commandes IPC et associations OS ne sont pas modifiés. Publication de branche préparatoire seule : pas de preuve native d'ouverture, pas de validation/clôture du ticket, pas de PR, aucune autorisation de mutation.
