# P11-019 (#106) — Gate FileForge V0.2, Sprint 10

**ÉTAT : PENDING — aucune validation redémarrage/volume réel, aucun Go, aucun tag.**

Source : [issue #106](https://github.com/LylianMichel/DiskForge/issues/106),
jalon Sprint 10 — V2.0 — FileForge : navigation ; priorité P0, responsable DEV.
Critère exact : « Rouvrir application retrouve onglets valides, disque absent
expliqué. Rejouer les tests des tickets précédents. Consigner ce qui a
réellement été testé, les limites et le tag Git si tous les critères sont
satisfaits. »

Dépendance directe P11-018/#105 et porte DFU-012/#96. Chaîne #101 →
#102 → #103 → #104 → #105 → #106. #101 doit être réellement validé ;
préparer des patches ultérieurs ne satisfait pas le gate. Une persistance
de métadonnées d'onglets est différente d'une capacité d'accès au disque :
aucun handle ni racine live ne doit être recréé depuis un cache sans contrôle
natif et consentement approprié.

## Entrée de recette

- [ ] SHA exact candidat intégrant #96, gate #101 approuvé et #102–105.
- [ ] Build Windows ARM64 et non-régression sur même SHA.
- [ ] Deux racines artificielles explicitement sélectionnées, chacune contenant
  des fichiers TXT fictifs, un dossier vide et un chemin Unicode déjà couvert
  par #101. Utiliser uniquement des fixtures, jamais les dossiers personnels.
- [ ] Pour volume absent, préférer d'abord un adaptateur injectable / simulation
  contrôlée ou une image/volume jetable consacré au test. Reproduction réelle
  seulement par le développeur avec stockage externe de test accepté et
  aucun transfert ou scan actif, éjection sécurisée par Windows. Ne jamais
  débrancher le D: du projet ni un disque utilisé ; ne pas modifier la lettre
  d'un volume utilisateur. Si fixture dédiée indisponible, déclarer la limite
  et conserver gate PENDING.

## Matrice de recette

| ID | Ticket | Manipulation | Résultat attendu | État / preuve |
|---|---|---|---|---|
| V02-1 | #102 | Ouvrir 2 onglets de fixture, naviguer dans des sous-dossiers, précédent/suivant et favori si disponible | Historique et favoris corrects, isolation onglets, état vide explicite, références expirées refusées. Cliquer précédent à début historique ne change rien d'inattendu | PENDING |
| V02-2 | #103 | Passer liste → grille → liste, contrôler clavier/focus et onglet actif sur taille écran cible | Même identité et mêmes données, sélection préservée lorsque supportée, état vide/erreur lisible, pas de faux fichiers ni duplication | PENDING |
| V02-3 | #104 | Fermer complètement puis relancer l'application sur même profil de test, onglets présents avant fermeture | Onglets valides retrouvés selon modèle de persistance documenté, avec état correct et indications de revalidation ; métadonnées persistées ne donnent aucun droit d'ouvrir un chemin. Re-sélection native si nécessaire, sans rescan implicite ni fausse capacité | PENDING |
| V02-4 | #104 | Redémarrer avec la racine fixture indisponible, d'abord simulation de volume absent | Onglet/favori signalé indisponible avec explication intelligible, autres onglets utilisables ; aucun fallback vers autre volume, aucun accès implicite. Distinguer « disque absent » d'une erreur non déterminée | PENDING |
| V02-5 | #104 | Reproduction développeur avec volume de test absent après fermeture et éjection sécurisée ; relancer puis reconnecter la fixture si autorisé | Même refus explicite à l'absence réelle, pas de crash ni données fictives ; reconnexion exige revalidation native ; même lettre ≠ même volume. Aucun écrasement ou copie | PENDING |
| V02-6 | #104 | Charger session malformée, tronquée, obsolète ou ID/volume incohérent dans fixture (tests automatisés seulement) | Refus contrôlé ou état récupérable expliqué ; pas de restauration d'autorité, pas d'écrasement de fichiers personnels, pas de données de session arbitraires injectées comme chemins | PENDING |
| V02-7 | #105 | Ouvrir double panneau avec deux dossiers de fixture, changer onglets/historique/vues, rendre un panneau indisponible | Isolation des panneaux, navigation/retour indépendants, contexte actif explicite. Un panneau absent ne modifie pas l'autre. Aucun transfert/suppression automatique | PENDING |
| V02-8 | #101/#103 | Rejouer le parcours Unicode/clavier validé au jalon V0.1 avec onglets et deux panneaux | Pas de régression clavier/Unicode ou focus lors de restauration et bascule | PENDING |

Les états exacts de persistance et la sélection de racine à la relance doivent
être évalués sur le **code effectivement intégré**. Une session partielle,
historique ou indisponible doit être signalée ; ne pas annoncer un onglet
« valide » si seul un libellé ancien est retrouvé.

## État préparatoire publié (hors dev ; aucun Go)

Parent de cette recette : branche feat/P11-018-double-panneau, commit
4bcb85b11e041dcbdb8e5d871cefbdd85e3887b4, arbre
8673c6cc2551c15b9e37875996a3060ca8f5d4d1. Parent #104 :
541bb07f4032f434355c5bc8e2d8b9f356d9a34c. Preuves automatisées communiquées
par l'équipe pour les branches dédiées : #103–104 17/17 frontend, 106/106
tests natifs sur #104, #105 32/32 tests domaine. Ces preuves ne valident
ni l'UX réelle ni Windows matériel ; intégrer/rejouer sur candidat futur.

- #101 PENDING (ouverture native bloquée, clavier/Unicode cible non validés).
- #102 Navigator pur, catalogue revalidé avant modification ; fixture uniquement.
- #103 FileForgePresentation réutilise page et métadonnées #97/#99, contrôles
  clavier/liste/grille, fixture seulement, fonctionnalité FileForge OFF.
- #104 FixtureSessionStore SQLite en mémoire (fichier de fixture temporaire
  uniquement pour tests de réouverture), jalons fictifs root/folder et
  métadonnées bornées, aucun chemin réel/référence native persistée. Le
  modèle ne restaure aucune autorité ; absence simulée seulement. Aucune
  validation de persistance native réelle ni migration production. **V02-3
  et V02-5 restent bloqués**, même si la fixture SQLite est verte.
- #105 DualPane pur (panneaux indépendants, show/focus avec revalidation
  du catalogue), aucun transfert ni preuve d'UI native active.

La publication de cette recette PENDING permet seulement de préparer #107
et les branches dépendantes. Ne pas considérer le jalon #106 validé. Aucun
nouvel IPC/capability/route active introduit par ce document.

## Rejeu automatisé (IA)

1. Inventorier scripts et nouveaux tests de #102–105 au SHA candidat. Suites
   générales existantes : `npm ci`, `npm run build`, `npm run test:frontend`,
   `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml`,
   tests scanner/domain et limites. Rejouer #97–100 et gate #101, sans
   inventer de scripts avant intégration.
2. Vérifier les tests d'état d'onglets/favoris/historique (#102), rendu
   liste/grille (#103), sérialisation + rejet données invalides + restauration
   et simulation absence (#104), isolation double panneau (#105).
3. Relever SHA, OS/arch, versions, commande, code retour, nombres de tests
   réussis/échoués et artefacts réels. Mocks, simulation et type-check Windows
   ne prouvent pas un redémarrage natif ni absence réelle d'un volume.
4. Toute erreur/cas limite non testé doit être consigné et traité avant
   décision Go, pas remplacé par des données de démonstration.

## Rapport à renseigner (non renseigné)

| Élément | Valeur |
|---|---|
| SHA candidat / branche / #101 approuvé | PENDING |
| Référence CI / run + état | À relever |
| Windows version et architecture / profil test / écran | À relever |
| Résultats automatisés + preuves | PENDING |
| Résultats V02-1 à V02-8 et captures artificielles | PENDING |
| Scope de persistance réellement disponible, politique de revalidation | À relever |
| Volume absent simulé / réellement testé (séparément) | PENDING |
| Anomalies, limites et correctifs | À relever |
| Décision DEV explicite Go/No-go, date | PENDING |
| Tag Git (après approbation explicite) | Aucun |

**Sortie :** Go uniquement si #96, #101 et #102–105 validés, parcours réel de
redémarrage avec onglets valides et volume absent expliqué, non-régressions
et limites consignées, approbation DEV explicite. Sinon PENDING/No-go et
aucune fermeture/tag/merge. Le rapport prépare la recette, ne la remplace pas.
