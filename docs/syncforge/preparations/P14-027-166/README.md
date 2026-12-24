# P14-027 (#166) — Interface de résolution

**Fixture DOM indépendante, non montée dans l'application.** Dépend #165, gate #163. Critère GitHub : UI avec fixture et états vide/erreur/indisponible ; UX, clavier et taille cible DEV. Aucun écran réel activé, nouvelle route, IPC, stockage ou réseau.

- conflict_fixture_view.mjs construit un écran DOM en mémoire avec base commune / version A / version B (18/20/21 octets fictifs), choix explicite « conserver les deux » recommandé mais non précoché, ou revoir plus tard. Annulation avant action possible ; même validation : zéro opération exécutée. Les choix ne sont ni sauvegardés ni transmis.
- État vide, erreur simulée, inconnu : aucun contrôle de décision. Suppression distante OFF, aucun choix destructif. Affichage uniquement des labels fictifs via textContent ; pas de chemin absolu, token ni contenu de fichier.
- preview-fixture.html : aperçu statique généré à partir des 4 états réellement rendus, volontairement inerte et marqué fixture, pas une page déployée ni une maquette approuvée. Le futur composant React/TS réutilisera le shell Stitch/Geist, palette clair/sombre et contrats communs ; ne pas remplacer DA actuelle ni activer un flag. Aucun style externe/ressource réseau.
- Annulation et confirmation sont des transitions d'état en mémoire seulement. Focus du statut testé via JSDOM ; navigation réelle clavier, lecteur d'écran, contrastes/tailles, Windows ARM64/x64 et captures DEV restent PENDING.

**Preuve cloud : 6/6 tests DOM réussis**, Node 24.24.0, jsdom 31.3.0 déjà installé sur workspace de référence, aucune dépendance ajoutée. Tests : 3 versions et confirmation non précochée, sélection/annulation/focus, proposition sans altérer affichage/stockage, report, états refus/vides/inconnu, scénario invalide.

Reproduction sans installation :

```sh
DFU_TEST_NODE_MODULES=/chemin/vers/le/node_modules/de/DiskForge \
  node --test P14-027-166/conflict_fixture_view.test.mjs
```

La variable désigne une dépendance déjà disponible ; ne pas l'installer ni contacter un registre dans ce jalon. Aucune validation UI native ni intégration réelle déduite des tests DOM.
