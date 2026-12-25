# P29-037 — paquet Linux local (preuve synthétique uniquement)

Cette recette complète les recettes PENDING existantes : elle ne déploie pas
HomeCloud et n'autorise aucun serveur réel. Exécuter uniquement sur un hôte Linux
de test non administrateur, dans un clone propre et commité, disposant de Python
3.11+, Git, Rust/Cargo compatibles avec le verrou et du cache des dépendances du
crate. Aucun accès réseau n'est requis par la commande :

```sh
python3 scripts/homecloud-local-package-smoke.py
```

Le script compile le binaire administratif en release, verrouillé, hors ligne,
sans fonctionnalités optionnelles réseau, dans une cible temporaire privée
neuve sous /tmp. Il copie exclusivement le binaire dans une zone temporaire et
produit un manifeste (commit, arbre, empreinte du verrou et du binaire,
architecture, Rust/Cargo). Il vérifie l'empreinte et les droits, refuse les
écrasements, puis exécute le binaire **copié** pour vérifier l'aide existante
(sortie non-nulle), init/check, refus de réinitialisation, refus d'un répertoire
occupé, refus du contrôle d'un répertoire absent et commande inconnue. Les
seules données créées sont des fixtures synthétiques isolées, sans compte,
mot de passe, port, réseau, service système ou activation du produit. Le
répertoire temporaire est automatiquement supprimé.

Succès : deux lignes PASS et un manifeste JSON dans la sortie. Échec :
code non nul, aucun PASS final; contrôler prérequis, cache verrouillé, espace
disque et compatibilité du système de fichiers de /tmp. Ne jamais contourner
les protections ni exécuter en tant que root. Les sorties des sous-processus
et chemins de fixtures ne sont pas publiés. Le manifeste ne promet pas que
deux compilations indépendantes soient bit-à-bit identiques : outil, système
et chaîne de compilation peuvent différer.

Limites : pas d'image Docker, installateur système, démarrage daemon,
installation réelle, TLS opérationnel, déploiement LAN/WAN, mise à niveau,
redémarrage, ni test Windows/PC. Les autres gates et la validation de
l'installation réelle restent PENDING; aucune clôture sur la seule base
de cette recette.

## Vérification CI opt-in

La recette est également exécutée par le job Linux hébergé de la CI existante
uniquement pour une PR interne du dépôt `LylianMichel/DiskForge`, branche
source exacte `test/homecloud-package-350`, base `dev`. Elle utilise le
cache de dépendances déjà alimenté par les tests standard. Le job utilise un worktree local détaché et privé du commit exact de CI;
les sorties générées par les tests précédents ne sont pas un build source.
Le contrôle du checkout propre reste exigé et le worktree est retiré sans
force, même en cas d'échec. Les erreurs affichent uniquement les libellés
statiques des assertions (aucun chemin, résultat brut ou secret).
La compilation du
paquet utilise une cible temporaire neuve et reste hors ligne : si le cache
verrouillé est incomplet, le test échoue sans téléchargement de secours.
La limite du step est de 12 minutes (compilation bornée à 10 minutes).
Les autres vérifications habituelles restent identiques. Pas de step
supplémentaire pour les PR ordinaires, pushes ou forks. Le manifeste identifie
le commit effectivement testé (y compris le commit de fusion de test GitHub),
et ne vaut pas validation d'installation réelle.
