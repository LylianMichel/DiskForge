# Note de release candidate SyncForge #184 — 27/12/2026

**P14-043, Sprint 21, jalon 22.** Relevé documentaire du commit dev
`5319f834e84bf55f1e1484209cdf8223e7daaa87`. Version technique 0.1.0,
bêta interne non publiable recommandée. V3.0 est un jalon de roadmap
DiskForge Ultimate, non une version de paquet validée. Pas de second
dépôt, desktop ni installateur SyncForge. Les [README commun](../../README.md),
[CHANGELOG commun](../../CHANGELOG.md) et
[politique de version/publication #43/#44](../versioning-release-v1.md)
restent les références communes (ce relevé ne les modifie pas).

## Prérequis et démarrage

Pour développer : dépôt unique, Git, Rust stable/Cargo, npm et Node
compatible avec le verrouillage (Node 22.22.2+ dans la branche 22 ou 24.15+
dans la branche 24 selon le README commun), Windows 11 cible x64/ARM64,
MSVC Desktop C++, SDK Windows et WebView2 Runtime. SQLite est intégrée ;
aucun service SQLite externe requis. Voir le [setup SyncForge](setup.md)
et les [prérequis Tauri 2](https://v2.tauri.app/start/prerequisites/).
L'utilisateur final ne devrait pas nécessiter la chaîne de compilation :
critère à prouver sur machine propre, et non acquis.

Commandes documentées à reproduire depuis la racine d'un checkout de test
autorisé, sans données personnelles. Le README commun atteste les builds
historiques `npm ci`, `npm run build`, tests et build Tauri sans bundle
dans [CI #529](https://github.com/LylianMichel/DiskForge/actions/runs/51844649720),
Linux/Windows ARM64, Node 22.24.0, Rust 1.101.0 ; il ne s'agit pas de
l'exécution de ces commandes sur le commit ci-dessus.

`npm run dev` affiche une démo web fictive, sans opération native.
`npm run tauri dev` est le lancement de développement natif,
pas un installateur ni une preuve de smoke SyncForge à jour.
Ne pas lancer les deux simultanément ; ne pas activer les flags dormants
pour tenter une synchronisation.

## Démonstration réellement observée (historique, isolée)

Le [mini-exercice #139](../../exercises/syncforge-fixture-demo/README.md)
documente une compilation et exécution Rust 1.100.1 Linux x86_64, puis
8/8 tests, zéro échec/ignoré. Exemple :

```sh
out="$(mktemp -d)"
rustc --edition 2021 exercises/syncforge-fixture-demo/main.rs -o "$out/demo"
"$out/demo"
rustc --edition 2021 --test exercises/syncforge-fixture-demo/main.rs -o "$out/tests"
"$out/tests"
```

La sortie pédagogique classe trois identifiants fictifs : identique,
conflit (conserver les deux), changement unilatéral à examiner ; zéro
opération exécutée. Le [README du module](README.md) rapporte aussi la
commande `cargo run --offline --locked --example syncforge_fixture`
exécutée le 24/12 dans le crate reconstitué du merge synthétique initial
#285 (`b3d4912bdc2b6a8d4e0e01de7853f62b3c4a6244`), code retour 0, message
« SyncForge — Maquette dry-run : données fictives, aucune synchronisation. »
La commande équivalente à reproduire depuis la racine est
`cargo run --locked --manifest-path crates/diskforge-domain/Cargo.toml --example syncforge_fixture`.
Aucune de ces démos n'ouvre un socket ni un dossier réel. Aucune commande
n'a été rejouée pour cette note documentaire.

La [CI dev 52179503921](https://github.com/LylianMichel/DiskForge/actions/runs/52179503921)
sur le SHA de référence est maintenant terminée avec succès (2/2, jobs
Linux 161353314433 et Windows ARM64 161353314107). Les tests et le build
sans bundle ne sont ni un lancement SyncForge en production, ni un trajet
LAN, ni une installation propre.

## Preuves techniques et limites

| Porte / ticket | Preuve observée | Ce qui manque avant GO |
| --- | --- | --- |
| [#162](https://github.com/LylianMichel/DiskForge/issues/162#issuecomment-8127874699) | 27/12 : arbre c6df33e994fdbd247c5542723f8d7a1d8398836b, Windows x64 et ARM64, 18/18 par architecture, fixtures locales de reçus durables, reprises et crash ; helpers enfants hors décompte direct | Reprise de transfert réseau/native réelle entre appareils et autorisation propriétaire bout en bout |
| [#163](https://github.com/LylianMichel/DiskForge/issues/163#issuecomment-8127875463) | Même arbre, 14/14 par architecture en séquentiel ; premier parallèle ARM64 13/14 à cause d'une collision de répertoire de fixture Win32 183, rejeu isolé 1/1 | Corriger l'instabilité du harnais, autorité distribuée, dialogue réel, révocation distante et publication réelle ; aucune activation |
| [#175](https://github.com/LylianMichel/DiskForge/issues/175#issuecomment-8074058628) | 25/12, Windows ARM64/NTFS, planification locale et sauvegarde mono-fichier 32 octets/restitution distincte à SHA-256 égal ; aucune mutation du témoin | Reprise de sauvegarde programmée après veille/coupure sans doublon : non validée |
| [#177](https://github.com/LylianMichel/DiskForge/issues/177#issuecomment-8095455939) | 26/12, tests indépendants sur deux PC, comparaison locale et catalogue fictif | Aucun trajet LAN réel entre machines ; transport distant hors MVP |
| [#183](https://github.com/LylianMichel/DiskForge/issues/183) | [Préparation packaging et ancien smoke P07](../versioning-release-v1.md), installateurs historiques, pas de test SyncForge propre | Installateur exact x64/ARM64, environnement propre compte standard, démarrage/arrêt, désinstallation, persistance et restauration ; pas de résultat annoncé |

## Entrée de changelog proposée, non publiée

- Préparation de contrats de manifestes, droits par dossier, appairage,
  blocs, reprise, refus et journal synthétique ; preuves automatisées et
  natives locales distinctes selon les tickets.
- Préparation de planning, versions, conflits, sauvegardes et récupération :
  certains parcours locaux existent séparément, sans validation du flux
  combiné.
- Transport distant exclu du MVP ; suppression distante, service optionnel,
  appairage et fonctionnalités SyncForge de production non livrés.
- Aucun tag, aucun installateur final attesté, aucun changement de version.
  Référencer les preuves de #162, #163, #175, #177, #183 ci-dessus.

## État observé des issues et dépendances

| Issue | État GitHub au relevé | Action nécessaire |
| --- | --- | --- |
| #162, #163 | Ouvertes | Gates transport, reprise, autorité et deux appareils |
| #175 | Ouverte | Planning + sauvegarde / panne |
| #176 | Ouverte | Révocation, MITM simulé et chemins malveillants ; recette finale |
| #177 | Ouverte | Deux PC LAN dossier test |
| #178 | Ouverte | Note NAT/distant et décision DEV |
| #179 | Ouverte | Service optionnel : reste OFF, décision indépendante |
| #180 | Ouverte | GO/NO-GO du jalon |
| #181 | Ouverte | Parcours utilisateur final |
| #182 | Ouverte | Droits, erreurs et confidentialité |
| #183 | Ouverte | Installation propre |
| #184 | Ouverte | Documentation, dépendances, revue DEV |
| #185 | Ouverte | Choix publication/bêta |
| #186 | Ouverte | Audit et livraison globale |
| #43, #44 | Ouvertes | Documentation/release et arbitrage commun |

### Inventaire complet des 44 tickets P14 et des portes communes

Relevé GitHub du 27/12 : 26/44 tickets P14 fermés, 18 ouverts ; trois portes DFU fermées sur sept. Ce sont des états administratifs et non un taux de certification.

| Groupe | Fermés | Ouverts |
| --- | --- | --- |
| S15 préparation | #136 #138 #140 #141 #142 #144 | #137 #139 #143 |
| S16 comparaison | #146 #147 #148 #149 #150 | — |
| S17 appairage | #152 #153 #154 #155 #156 | — |
| S18 transport | #158 #159 #160 #161 | #162 |
| S19 conflits | #164 #165 #166 | #167 #168 |
| S20 sauvegardes | #171 #172 #173 | #170 #174 |
| S21 livraison | — | #176 #177 #178 #179 #180 #181 #182 #183 #184 #185 |
| DFU | #145 #151 #157 | #163 #169 #175 #186 |


## Version, droits et décision de livraison

`package.json` et `src-tauri/tauri.conf.json` au commit de référence
affichent 0.1.0 ; aucun fichier de version ne change ici. Le registre de
modules garde SyncForge, appairage, suppression distante et versions de
sauvegarde OFF. LICENSE est vide ; le propriétaire réserve ses droits
pour l'instant. Ne pas présenter le dépôt comme sous licence libre ni
redistribuer les ressources avant revue des licences, textes, notices,
polices et assets applicables à l'artefact exact.

Descripteur conceptuel du candidat : version technique 0.1.0, version de
release approuvée aucune, tag aucun, publication false,
état draft-not-publishable. Reprendre le descripteur commun #43 sans
créer un second versionnement. Faire valider les preuves #183 et #175,
la cohérence des versions, l'absence de secrets et les notices de tiers,
puis demander la décision #185/#186 et les accords #44. Aucun GO, merge,
tag, publication, ouverture réseau ou clôture de ticket ne découle
de cette note.
