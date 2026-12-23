# P07-010 — Front-end DiskForge, maquettes Stitch

Le design provient des huit écrans et du document `diskforge_design_system.md` exportés par Google Stitch dans l'archive `stitch_diskforge_storage_analyzer.zip` fournie le 23 décembre 2026. La mise en page, les couleurs, la typographie, les composants et les états des pages ont été repris directement depuis les fichiers `code.html` et leurs captures. Les composants React locaux sont dans `src/stitch/`, les tokens dans `tailwind.config.cjs`. Aucun HTML distant, iframe, script de l'export ni CDN n'est utilisé ; Geist/Geist Mono, Lucide et Tailwind sont des dépendances locales.

## Portée

- Navigation : Tableau de bord, Disques, Cartographie Treemap, Explorateur, Fichiers volumineux, Doublons, Assistant de transfert et Historique. Les sept autres vues sont des **aperçus de démonstration**, et non un service système déjà connecté.
- Disques : fixtures typées `src/stitch/volumes.ts`, capacité et espace libre, barres calculées, filtres Tous/NVMe/HDD-externe, états normal / chargement / erreur IPC / indisponible. Le volume F: est explicitement indisponible (null, jamais une capacité de 0). Les tailles décimales du mock sont cohérentes entre espace libre, utilisé et barres : écart mineur par rapport aux valeurs arrondies contradictoires de la maquette C:.
- Thème clair/sombre mémorisé localement, barre latérale rétractable, navigation accessible au clavier. État de simulation indépendant pour chaque vue.
- Aucune interrogation SMART, commande IPC de fichiers, suppression, déplacement réel, collecte de chemin ou accès aux lecteurs de la machine. Les actions nécessitant un système réel affichent un message d'aperçu. Les valeurs de santé SMART, fichiers et historique sont fictives.

## Vérification

Depuis la racine :

```sh
npm ci
npm run build
npm run test:frontend
npm run dev
```

Le test DOM React vérifie les huit routes, l'état actif de la navigation, le filtre des volumes, l'espace libre fictif, le volume hors ligne, l'ensemble des états d'erreur, les boutons de reprise, le thème, la barre latérale et l'indication de données fictives. Il n'exécute ni Tauri natif ni opération de stockage. La parité pixel à pixel et l'exécution Windows ARM64 doivent être vérifiées sur un navigateur/une WebView fonctionnels.
