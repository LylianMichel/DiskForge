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

## Intégration prévue après #30

La branche de préparation n'ajoute pas de route IPC ni de modification des
fichiers centraux. L'intégrateur importe le module dans la crate native,
mappe exhaustivement le type `GameClient` et le manifeste authentifié de #30,
et utilise les refus par défaut. Ne pas faire confiance à un champ
`is_safe` ou équivalent envoyé par React. Les constats de sécurité non
collectés doivent être `Unknown`. Le renderer affiche uniquement l'état et
les indications du backend, distincts des données fictives de maquette. Les
liens documentaires sont fixes, ouverts manuellement ; ne pas lancer de
commande ou d'URI propriétaire via le plan. La sélection du jeu et les
informations d'installation restent locales.

## Tests reproductibles du module isolé

```bash
rustc --edition=2021 --test crates/diskforge-native/src/migration_policy.rs -o /tmp/diskforge-migration-policy-tests
/tmp/diskforge-migration-policy-tests
```

Les fixtures sont des enums/valeurs artificielles : branches d'échec explicites,
tous les clients, absence de preuve, DRM/anti-triche inconnu, permission refusée,
système, lien ou réseau et toutes les 270 combinaisons. Seule la combinaison
Steam intégralement vérifiée peut produire un guide statique ; aucun cas ne
produit de commande ou d'écriture. Tests du parcours réel Windows, du detector
#30 et de l'IPC à rejouer après intégration ; aucun mouvement de jeu réel effectué.

Résultat observé en préparation : Linux x86_64, rustc 1.100.1, 6/6 tests
isolés réussis et rustfmt --check OK (270 combinaisons contrôlées).
