# DFU-029 (#192) — handoff GameForge et migration client (option OFF)

**Préparation uniquement.** Aucun appel réseau, enregistrement sur disque,
partage d'inventaire, nouvelle capacité, protocole URI de migration ni lancement de
client. Dépend de DFU-028/#191 et de la recette DEV #34/P07. Aucune fonctionnalité
ne devient active par rapport à la base #186.

## Contrat V1 en mémoire

```json
{"version":1,"consumer":"gameforge","state":"preview_only","observed_unix_seconds":123,"games":[{"client":"steam","game_id":"steam:42","declared_size_bytes":0,"location_kind":"observed_directory"}]}
```

- Aperçu construit à partir d'une observation issue du sélecteur natif P07 ;
  sélection exacte explicite de 1 à 256 identités d'un rapport complet de moins
  de cinq minutes. Identité inconnue/ambiguë/répétée, rapport incomplet ou
  périmé : refus. Le champ taille conserve zéro vs null. Aucune réception d'une
  réponse distante sous forme d'observation native.
- Chemin, nom de bibliothèque, titre affiché, lettre de volume, compte, traces,
  nom du manifeste et droits n'apparaissent pas dans le contrat. Les IDs de jeux
  eux-mêmes peuvent révéler des habitudes ; une future transmission nécessite
  choix du destinataire, aperçu des champs, consentement distinct et révocable,
  contrat receveur validé. Ce code ne transmet rien ; l'UI Stitch non montée
  refuse les champs supplémentaires et affiche le bouton désactivé.
- Le guide réutilise la politique P07. Même un dossier Steam observé ne suffit
  pas pour attester permissions et DRM. La documentation officielle est une
  information à consulter manuellement ; aucune commande, aucun deep-link et
  aucun appel de migration. La méthode Epic dépend de la version, voir
  [assistance Epic](https://www.epicgames.com/help/c-32735058/c-36403860/a12469649).
  Steam : [assistance officielle](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327).
- Après une action effectuée exclusivement par le client officiel (option future),
  deux nouvelles sélections P07 du même AppID Steam avec dossier observé et
  rapport complet permettent de comparer **le texte de l'emplacement**. Une
  différence ne prouve pas une migration, disparition de la source, intégrité
  ni identité physique distincte. Un chemin Epic déclaré, une observation
  périmée, une sélection ancienne, une absence ou ambiguïté restent non vérifiés.
  Le client doit confirmer la migration et l'intégrité. Pas de suppression.

## Vérification préparatoire

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml games::
node --test tests/frontend/gameforge-preview.test.mjs
npm run build
```

Fixtures synthétiques avec titres et chemins privés : vérifier JSON minimal,
refus de champs supplémentaires, doublon, périmé, partiel, absence, client non
pris en charge et changement apparent de chemin sans proclamation de succès.
Finaliser seulement après opt-in et accord DEV sur contrat GameForge, test
Windows x64/ARM64 autorisé sur titre non essentiel et client officiel, validation
des droits/DRM et preuve d'intégrité côté client. Aucune transmission ni
activation prévue sans ces étapes.

## Intégration de consultation locale

Le rapport natif P07 fournit désormais sa date de fin de lecture si l'horloge
est disponible. Sur l'écran Jeux, le bouton « Préparer le JSON minimal »
demande une sélection explicite d'un titre, un rapport complet, sans ambiguïté,
de moins de 5 minutes. Après le clic, le texte JSON V1 construit par une projection
d'affichage est sélectionnable en lecture seule. Pas de fichier, téléchargement,
clipboard automatique, IPC supplémentaire, transport réseau ni lancement
du client. Le JSON ne constitue pas un jeton d'autorisation ni une preuve
d'installation ; le receveur GameForge n'est pas connecté ou validé.
La projection Rust préparée reste testable séparément et n'est pas exposée comme
commande. Toute nouvelle lecture ou sélection invalide l'aperçu précédent ; la
date de fraîcheur est vérifiée à chaque préparation, avec expiration UI.
La documentation officielle existante reste lisible pour Steam/Epic, les
migrations restent refusées tant que droits et DRM ne sont pas prouvés.
Le bouton de relecture natif existant permet une nouvelle observation après
action dans le client, sans affirmer un résultat de migration. La comparaison
native préparée ci-dessus reste non autorisante et non montée, en attente d'une
recette DEV et d'un contrat receveur confirmé. Ce ticket n'est pas validé
intégralement par l'export textuel.
