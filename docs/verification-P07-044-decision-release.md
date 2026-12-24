# P07-044 — Décision de publication V1.0 ou candidat bêta

**État : décision non prise.** Ce document est la grille de décision à remplir après la validation de #39–43 sur la version intégrée ; il ne publie aucun artefact et n'autorise aucun tag.

## Définition de terminé (roadmap §8)

| Critère | Preuve à joindre | État |
| --- | --- | --- |
| Inventaire, visualisation, doublons, copie vérifiée, journal, export | Tests et parcours réel #40 ; rapport V0.5/V0.9 | À vérifier |
| Tout critère de version satisfait ou périmètre explicitement exclu | Issues #1–43, limitations et changelog | À vérifier |
| Tests critiques réussis, aucune erreur bloquante connue | CI sur commit final, audit #41, résultats négatifs | À vérifier |
| Nouvelle personne reproduit installation et parcours principal | Test installation propre #42, README #43 | À vérifier |
| Traçabilité, erreurs, sources et limitations | Rapports QA, docs et versions | À vérifier |

## Contrôle de livraison

- Commit final en `main`, CI Linux et Windows ARM64 verte ; installer x64/ARM64 candidat et empreintes validées sur cibles réelles. Indiquer clairement tout environnement non testé.
- Aucun écrasement ou effacement involontaire, ni migration arbitraire de jeux gérés par un client. V1.0 DiskForge classique ne revendique pas les modules Ultimate prévus après S7.
- Tous les problèmes critiques connus résolus, sinon NO-GO. Les fonctionnalités limitées ou différées doivent être affichées comme telles, y compris les restrictions NTFS et les opérations non destructives.
- Le propriétaire confirme la licence de distribution ; un dépôt public n'est pas en soi une licence open source. Ne pas choisir automatiquement la licence ni annoncer une signature numérique inexistante.
- Le propriétaire confirme la version de publication, la date et le texte de release. Préparer la liste d'artefacts et leurs SHA-256, puis exécuter tag/release seulement après GO explicite.

## Décision du développeur

- [ ] GO stable : les critères sont satisfaits pour le périmètre publié, publication V1.0 autorisée.
- [ ] NO-GO stable : conserver un candidat bêta, documenter les écarts et ouvrir les tickets de correction.

**Référence de build :** à compléter. **Date / validation du développeur :** à compléter. **Tag/release :** aucun créé à la date de préparation.
