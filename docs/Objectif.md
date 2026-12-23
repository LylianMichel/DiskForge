# Objectif de DiskForge

## 1. Problématique

Lorsqu'un disque manque d'espace, il est difficile de savoir
quels fichiers et dossiers occupent le plus de stockage.

Déplacer des fichiers vers un autre disque peut également
entraîner une perte de données si le transfert échoue.

## 2. Objectif du projet

DiskForge est une application de gestion et d'analyse du
stockage permettant de libérer de l'espace de manière sûre.

## 3. Fonctionnalités de la V1.0

- Analyser les disques et dossiers sélectionnés.
- Visualiser la répartition de l'espace utilisé.
- Rechercher les fichiers volumineux et les doublons.
- Copier des fichiers vers un autre disque.
- Vérifier leur intégrité après le transfert.
- Identifier les bibliothèques de jeux installées.
- Générer un rapport des opérations.

## 4. Exclusions

- Suppression automatique des fichiers.
- Modification des fichiers système.
- Déplacement forcé des jeux protégés par un launcher.
- Suppression de la source avant validation du transfert.

## 5. Scénario de test

L'utilisateur dispose de deux volumes fictifs :

- Disque A : 100 Go dont 90 Go utilisés.
- Disque B : 500 Go dont 100 Go utilisés.

Il analyse le disque A, identifie deux fichiers identiques
et sélectionne un fichier à transférer vers le disque B.

DiskForge vérifie l'espace disponible, copie le fichier
et compare les empreintes SHA-256 de la source et de la
destination.

En cas d'erreur, le fichier d'origine reste intact.

## 6. Critères de réussite

- L'analyse affiche une taille cohérente.
- Les doublons sont identifiés correctement.
- Les fichiers transférés restent intègres.
- Aucune donnée n'est supprimée sans validation.
