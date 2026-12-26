# DFU-020 / #163 — conservation de la liaison historique privée

La réception candidate #581 reste inactive, sans nouvelle API publique.
Chaque résultat réussi après le sceau de la grant conserve désormais son
contexte historique exact : nonce réel de l'appairage, pins local/distant,
révision TLS, portée (identifiants de partage/dossier, générations, plafond
de droits), intention effective de réception, source/version, taille/quota,
digest du plan, SHA-256 source indépendant et SHA-256 du **contexte canonique
directionnel réellement utilisé** dans les HMACs du flux.

Ce descripteur est une observation interne, pas un passeport. Il ne contient
ni session, lease, receipt réutilisable, jeton, clé, MAC de requête, délai de
grant, chemin natif, capacité de dossier, preuve d'une publication, ni
décision actuelle de droits. Le champ `maximum` est le plafond de la portée,
pas la preuve que tous ses droits ont été accordés. L'unique intention
effectivement observée est la réception. Le `RegisteredGrant` de #581 est
inchangé et est révoqué à la fin de la réception, succès inclus.

Le contrôle privé `check_historical_evidence` compare le contexte original
avec celui reconstruit indépendamment par un futur host de confiance ; il
re-hache également les octets conservés et vérifie leur longueur. Il ne lit
aucun état vivant ni ne renouvelle, octroie ou consomme une autorisation.
Même un résultat exact ne donne pas une permission actuelle. Aucune
sérialisation, nouvelle API, intégration IPC, stockage, transfert sur LAN
ou publication native.

## Recette synthétique mTLS

```sh
cargo test --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client sync_pairing::receive::tests
```

Le test existant construit l'attente de façon indépendante du résultat :
pins des certificats fixture, nonce initial, plan/source attendu et contexte
de l'autre extrémité TLS. La preuve reste consultable après vérification de
la révocation réelle de la grant, qui demeure refusée.

Nouveau scénario : réaliser deux appairages mTLS et deux réceptions réussies
des mêmes octets. Vérifier leurs nonces/contextes distincts et refuser le
croisement des preuves historiques. Refuser ensuite dix-neuf mutations
isolées de champs de liaison (dont droits de portée, plan et contexte),
et le contenu modifié ou tronqué en mémoire même si les métadonnées sont
identiques. Aucune opération disque de publication.

Résultats à constater sur le SHA CI exact, pas une preuve LAN / native
Windows / UI. Les fixtures mTLS existantes utilisent Rustls sur un flux
Tokio duplex isolé Linux, jamais le réseau utilisateur.

## Étape suivante distincte (NO-GO aujourd'hui)

Le résultat historique, même exact, n'est pas le `HistoricalPrefix` #583
(qui exige une relecture indépendante du source et de la partie retenue
avec anciennes identités/epoch). Ne pas réinterpréter un ancien record
comme une nouvelle grant et ne pas changer son epoch pour le rendre
compatible. L'autorisation de publication doit provenir d'une **nouvelle**
preuve de source/version courante et d'un protocole TLS de grant frais,
séparé de la réception dont le flux est consommé et la grant révoquée.

La vraie confirmation Windows #584, sa génération issue du lifecycle
Tauri et l'invalidation du modal restent à intégrer. La révocation locale
observée, la révocation distante reçue, l'expiration et l'entrée dans la
barrière atomique de publication doivent se sérialiser avec un seul état
autoritaire, sans I/O sous verrou. Garder les handles exacts, revalider la
chaîne des ancêtres et le part, journal, hash et absence de la cible, puis
effectuer uniquement le non-remplacement natif. Aucun raccourci par un
booléen, chemin donné par l'appelant, ancienne grant ou digest de réponse.

Une éventuelle dépendance optionnelle interne/interface de composition
native/TLS et un nouveau protocole de lease exigent revue séparée. #163
reste ouvert ; aucune activation ni suppression de gardes/branches/tag.
