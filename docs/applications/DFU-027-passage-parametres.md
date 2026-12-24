# DFU-027 / #190 – ouvrir le gestionnaire natif (préparation)

**Statut :** simulation de confirmation et de contrat seulement. Option V5.0
désactivée, aucune nouvelle permission Tauri, aucun IPC ni ouverture système.
Dépend de #189 et du GO #186. L'interface de maquette est non montée dans
l'application ; elle n'est accessible qu'aux tests. Aucun chemin d'installation,
ID d'application ou désinstalleur n'est utilisé pour construire une action native.

## UX proposée

L'utilisateur voit l'inventaire et ses limites, puis choisit « Préparer l'ouverture
des Paramètres ». L'interface demande confirmation, donne le focus à Annuler et
prend en charge Échap. L'annulation laisse Windows en l'état. En maquette, la
confirmation n'ouvre rien et l'état indique clairement « Aucun lancement effectué ».
En mode désactivé (seul disponible pour la production), le bouton est indisponible.

## Contrat et limite d'autorité

Brouillon fixe version 1 : `installed_apps_settings`, portée
`system_settings_only`, résultat `simulation_only`. Il ne peut pas produire
d'URI libre, de commande, ni de jeton d'autorisation. Pas de désinstallation directe,
de suppression de dossier, de chaîne UninstallString/QuietUninstallString, de
msiexec, de script, de processus avec des arguments fournis par le renderer.

Après décision explicite et tests natifs, un futur backend pourra envisager une
seule action : ouvrir la page Applications de Windows (URI constante
`ms-settings:appsfeatures`), sans paramètre dynamique. Voir la documentation
[Microsoft Learn - Launch Windows Settings, Applications](https://learn.microsoft.com/windows/apps/develop/launch/launch-settings)
(consultée 24/12/2026). Un lancement de cette page n'est **pas** une preuve de
désinstallation ; l'utilisateur utilise l'interface et les confirmations Windows.
Le backend devra valider la version/plateforme, l'autorisation native fraîche
(non persistée et non issue du renderer), consommer une fois la confirmation,
refuser l'état obsolète, signaler refus/indisponibilité et ne jamais se rabattre sur
un exécutable ou sur un URI arbitraire.

## Recette DEV / GO

- Après #189, sur Windows 11 x64 et ARM64 avec compte standard : app factice et
  non essentielle, vérifier que les Paramètres affichent bien la liste
  d'applications, sans désinstaller quoi que ce soit automatiquement.
- Ouvrir puis annuler une confirmation : aucune action. Fermer/revenir à
  l'application : un ancien brouillon ne déclenche rien. Absence de support :
  afficher la limite, pas de fallback.
- Si l'utilisateur décide de désinstaller manuellement l'app de test dans Windows,
  vérifier le résultat par une nouvelle observation ; ne pas estimer de gain
  disque ni relancer une action en cas d'erreur. Aucun test avec jeux ou outils
  indispensables.
- Réviser les droits, la protection de la confirmation et la DA avec le développeur.
  Tant que les preuves Windows / DEV manquent : ni activation, ni clôture.

Le contrat de présentation et la maquette ne prétendent pas démontrer un
lancement réel ou une désinstallation. Aucune modification du registre, des
permissions ou des associations d'applications n'a été effectuée.

## Vérifications cloud

- 2/2 tests frontend ciblés réussis (24/12/2026) : contrat et maquette DOM,
  confirmation, annulation/Échap, focus, aucune invocation IPC ou ouverture.
- Recette Windows et interface finale : non vérifiées, option désactivée.

- Build TypeScript/Vite 8.4.5 : réussi (2 274 modules), sur les dépendances du lockfile installées hors ligne.
