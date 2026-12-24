# #127 bench
Dépend #126/#119. 20 répétitions in-memory (10/200/4096/50k, 5 chacune), page 200, fenêtre 4096, comptes/ordre/checksum, first/total p50/p95. Mesures observées JSON, jamais latence disque/WebView/SLO. 50k NativeCatalog demeure refus cap. Futures mesures Windows sur VM synthétique x64/ARM64 autorisée, architecture/OS/version/commit/type volume, cache froid/chaud,RSS, erreurs, annulation et refus; Lylian approuve conditions/seuils.

## Mesures natives complémentaires

Voir [mesure du 24/12/2026 sur fixture Linux cloud](bench-cloud-native-2026-12-24.md) : première liste, listing paginé, reliste et refus 4097 observés sur tmpfs. Preuve limitée au moteur natif sur cette cible, non extrapolable à Windows/50k.
