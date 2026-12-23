# P07-031 — Migration d'un jeu via la fonction du client officiel

Décision de préparation (23/12/2026) : **assistant documentaire, jamais moteur de
migration d'une installation de jeu**. Le contrat de V0.5 exige de ne déplacer
arbitrairement aucun jeu géré par DRM/client. Un manifeste Steam/Epic confirme
une provenance de client, pas l'absence de DRM, d'anti-triche ni les droits
d'écriture. La présence d'un dossier n'est pas une autorisation de migration.

## Périmètre du module

`crates/diskforge-native/src/migration_policy.rs` reçoit des constats natifs
typés : client, installation corroborée, source locale et ordinaire vérifiée,
état de protection. Toute entrée inconnue ou non vérifiée refuse le déplacement.
Il ne reçoit ni commande, ni chemin, ni URL ni exécutable fourni par le renderer,
ne lance aucun processus et n'écrit aucun fichier.

- Steam : la fonction native de gestion du stockage est documentée. L'assistant
  affiche une procédure manuelle dans Steam uniquement si tous les constats
  nécessaires sont corroborés ; sinon refus et lien documentaire, sans plan
  opérationnel. L'utilisateur garde la responsabilité de la sauvegarde et de
  la décision dans Steam.
- Epic Games : la documentation officielle dépend de la version du client et
  peut impliquer réinstallation. DiskForge n'en automatise aucune étape ; lien
  vers l'assistance uniquement. Jamais de désinstallation ni écrasement.
- Xbox, Battle.net, Riot : aucune migration validée dans ce jalon ; pas de
  commande arbitraire, pas de jonction NTFS, pas de contournement de DRM, pas de
  désactivation de service. Client non reconnu : refus.
- Aucun plan ne permet un déplacement réalisé par DiskForge. L'application
  n'annonce pas un résultat produit par le client externe. Ne pas déduire
  d'économie d'espace ou de succès à partir d'une simple détection.

Sources officielles consultées le 23/12/2026 :
- [Steam : déplacer une installation de jeu via Stockage](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327)
- [Epic : déplacer une installation selon la version du lanceur](https://www.epicgames.com/help/c-32735058/c-36403860/a12469649?lang=fr)

## Intégration native après #30

La décision est jointe à chaque entrée du rapport de manifestes natifs,
sans ajouter de commande IPC de migration. La projection sérialisée
`migration_plan` contient uniquement `decision`, `explanation`,
`support_url` optionnel et `steps`. Le code `migration_plan_from_detection`
mappe le client exhaustivement à partir du constat natif. Le test #30
Steam (dossier observé) corrobore la présence, pas les droits de migration
ni l'absence de DRM/anti-triche : ces derniers restent `Unknown`. Epic
déclaré et autres clients non prouvés gardent également des constats inconnus.

Le panneau « Assistant de migration sécurisé » affiche cette décision
native et une adresse documentaire officielle fixe pour Steam/Epic.
La valeur n'est ni un lien navigable ni une commande : ouvrir la documentation
manuellement si nécessaire. L'interface refuse une décision absente ou
incohérente, affiche un guide seulement pour le client Steam si les futurs
constats natifs sont suffisants, et ne déclenche jamais une action système.
Les fixtures de démonstration restent explicitement fictives. Le bouton
de déplacement est toujours désactivé.

Cette version ne produit pas de guide opérationnel pour un jeu détecté :
#30 ne fournit pas les preuves nécessaires. Aucun succès de migration n'est
déduit ni annoncé. Le cas guide est testé seulement sur des valeurs
artificielles dans le module pur et le test DOM ; une preuve ultérieure
requiert un vrai contrôle natif, pas une option du renderer.

## Tests reproductibles du module isolé

```bash
rustc --edition=2021 --test crates/diskforge-native/src/migration_policy.rs -o /tmp/diskforge-migration-policy-tests
/tmp/diskforge-migration-policy-tests
```

Les fixtures sont des enums/valeurs artificielles : branches d'échec explicites,
tous les clients, absence de preuve, DRM/anti-triche inconnu, permission refusée,
système, lien ou réseau et toutes les 270 combinaisons. Seule la combinaison
Steam intégralement vérifiée peut produire un guide statique ; aucun cas ne
produit de commande ou d'écriture. Le parcours réel Windows et la CI du candidat restent à vérifier ; aucun mouvement de jeu réel effectué.

Résultat observé en préparation : Linux x86_64, rustc 1.100.1, 6/6 tests
isolés réussis et rustfmt --check OK (270 combinaisons contrôlées).

## Validation intégrée

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
npm run build
npm run test:frontend
```

Les cas manifestes Steam/Epic vérifient que le champ natif ne contient
aucune commande/path d'action et que tous les constats provenant de #30
aboutissent à un refus. Le test DOM injecte aussi des réponses manquantes,
un guide purement fictif de lecture et une URL non autorisée : aucun
déplacement ni navigation externe ne doit être disponible. Les données
fictives du navigateur restent séparées de la décision native.
