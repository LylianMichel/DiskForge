# P07-042 — Installation propre et restauration (préparation)

**Statut :** plan de vérification RC, préparé sur V0.4. Le build installable est à fournir
par #38, puis rejouer sur le SHA issu de #41. Le build `--no-bundle` ne constitue pas un
installateur. Pas de publication ni de tag automatiques.

## Prévol des artifacts CI

Pour les fichiers explicitement désignés dans le run autorisé, relever SHA commit, CI,
nom/format/architecture annoncés, taille et empreinte. Prévol sans exécution :

```text
python3 tests/e2e/p07_042_check_artifact.py --self-test
python3 tests/e2e/p07_042_check_artifact.py --artifact ./diskforge.exe --sha256 <SHA256_CI> --kind app --architecture arm64
python3 tests/e2e/p07_042_check_artifact.py --artifact ./DiskForge-setup.exe --sha256 <SHA256_CI> --kind setup
python3 tests/e2e/p07_042_check_artifact.py --artifact ./DiskForge.msi --sha256 <SHA256_CI> --kind msi
```

Adapter noms réels et architecture à l'artifact. L'empreinte doit provenir du run
autorisé, pas être calculée puis acceptée sur le fichier reçu. Bootstrap et contenu
peuvent avoir différentes architectures : confirmer le PE de l'exécutable **installé**.
Le contrôle d'en-tête MSI/OLE ou EXE ne prouve ni installation, ni signature Authenticode,
ni sécurité ; relever la signature réelle Windows (non signée = explicite, ne pas
contourner SmartScreen ou politiques d'entreprise).

## Matrice cible Windows sur VM propre ou machine de test autorisée

- VM/snapshot propre x64 ou ARM64 natif (chaque architecture annoncée séparément),
  compte standard, sans Node, npm, Rust ni Visual Studio. Relever build Windows,
  WebView2 présent/absent et architecture exacte. Ne pas installer sur PC contenant
  données réelles sans autorisation.
- Installer le package RC provenant de CI et note UAC/prérequis. Ne jamais donner des
  privilèges permanents. Dépendance WebView2 : noter installation proposée/résultat,
  sans télécharger un runtime depuis une source non officielle.
- Démarrer depuis menu Démarrer, vérifier absence d'un serveur Vite et fonctionnement
  du mode natif. Fermer puis relancer.
- Rejouer P07-040 dans dossier fictif, contrôler collision et conservation des sources,
  remplir matrice P07-041, vérifier journal.
- Avec les seules fixtures, valider #37 export + restauration dans une cible vide
  explicitement sélectionnée. Vérifier format, redaction et invalidations, hashes
  externes, refus d'écrasement et aucune écriture système.
- Redémarrer : historique/cache uniquement attendus selon documentation ; une
  restauration ne doit pas se déclencher automatiquement. Enregistrer preuve.
- Désinstaller via Paramètres Windows > Applications installées dans VM. Vérifier
  binaire/raccourcis supprimés, aucune fixture personnelle supprimée, état voulu des
  données app-local clairement documenté. **Ne pas supprimer manuellement** les
  données app-local pour faire passer le test. Réinstaller RC et vérifier comportement
  de la persistance ou de la restauration selon contrat #37. Revenir au snapshot VM
  seulement après autorisation et sauvegarde des preuves de test.
- Si une architecture n'a pas été réellement installée, ne pas l'annoncer validée.
  Si l'installation échoue, rester RC/bêta ou exclure explicitement la cible.

## PV à remplir

| Contrôle | x64 | ARM64 |
|---|---|---|
| OS / version / architecture / SHA RC | Non exécuté | Non exécuté |
| Package et SHA-256 vérifié | Non exécuté | Non exécuté |
| Installation sans outils de développement | Non exécuté | Non exécuté |
| Lancement / arrêt / relance | Non exécuté | Non exécuté |
| Parcours P07-040/P07-041 | Non exécuté | Non exécuté |
| Export/restauration #37 et intégrité | Non exécuté | Non exécuté |
| Désinstallation / données locales | Non exécuté | Non exécuté |
| Réinstallation / restauration | Non exécuté | Non exécuté |

Garder les traces synthétiques uniquement, sans chemin de compte ni données privées.
Le propriétaire décide ensuite de la diffusion, du tag et de la licence.
