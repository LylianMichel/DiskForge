# DFU-040 — Tableau de bord natif personnalisable

## Parcours
1. Ouvrir le tableau de bord natif ; « Personnaliser le tableau de bord » permet de montrer/masquer et déplacer les six groupes de cartes.
2. Choisir les favoris parmi les pages actives du registre existant. Les liens ne lancent ni scan, ni transfert, ni migration, ni réseau.
3. Mettre le focus sur la zone des favoris (Tab) ou un lien de celle-ci et taper le chiffre affiché 1–9. Le raccourci est limité à cette zone, sans modificateur : aucune interception des saisies, d'AltGr ou des raccourcis système. Tab/Entrée restent utilisables.
4. « Réinitialiser la disposition et les favoris » remet les valeurs d'origine, sans effacer rapports, analyses, historique, cache ni thème.

## Données et limites
- Préférences uniquement locales `diskforge-dashboard-preferences-v1` : version, ordre, visibilité et favoris de navigation (identifiants allowlistés). Aucun chemin, mesure, permission ou état métier conservé. Un contenu invalide revient aux valeurs par défaut ; le stockage indisponible ne bloque pas la session.
- Les cartes utilisent uniquement les résultats déjà obtenus par le moteur natif. L'inventaire, la vérification des doublons et les rapports sans date native indiquent le moment de réception locale. La date de rapport native est conservée, notamment pour le cache, explicitement non actualisé. Le transfert montre sa dernière mise à jour. Pas de taille inventée ; état inconnu/non mesuré explicite.
- L'analyse et le cache restent accessibles indépendamment des préférences. Aucun IPC ajouté, aucune activation de module. SyncForge et HomeCloud non activés par les favoris. La maquette web existante n'est pas prise pour un inventaire réel ; cette personnalisation vise le tableau de bord natif.
- Les cartes sont organisées en six groupes ; les statistiques du groupe capacité restent ensemble. La recette de disposition et clavier sur Windows réel reste à effectuer.

## Vérification
Tests DOM et de validation : persistance/repli, ordre/visibilité/reset sans effacement, favoris/raccourcis bornés, données horodatées, absence d'appel supplémentaire, thème. CI Linux/Windows et recette DEV requises ; aucun GO implicite.
