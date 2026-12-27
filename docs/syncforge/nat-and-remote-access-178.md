# Note de décision complémentaire #178 — 27/12/2026

**P14-037, Sprint 21, jalon 22.** Relevé documentaire du commit dev
`5319f834e84bf55f1e1484209cdf8223e7daaa87`. La recommandation est de
conserver le LAN privé comme seul périmètre réseau envisagé pour le MVP,
et l'accès hors LAN désactivé. À ce jour, même le parcours LAN réel n'est
pas attesté. Ce n'est pas une autorisation d'activer le transport ou de
modifier une configuration réseau.

## Périmètre et comparaison

| Option | Condition et limite | Décision |
| --- | --- | --- |
| Démo locale et observation locale | Pas de trajet réseau, aucun transfert distant attesté | Repli actuel |
| LAN privé | Deux appareils distincts explicitement autorisés ; isolation Wi-Fi et pare-feu peuvent empêcher le trajet | Cible MVP après #175, #177 et gates de transport |
| NAT / CGNAT / IPv6 | NAT et filtrage peuvent empêcher les connexions entrantes ; adresse partagée CGNAT ; IPv6 sans NAT ne rend pas un service autorisé ni nécessairement joignable | Aucune ouverture, aucun diagnostic de réseau utilisateur |
| Relais privé administré existant | Disponibilité, identité du relais, droits minimaux, métadonnées et coût éventuel ; aucune autorité applicative conférée | Comparaison hors MVP, non sélectionné |
| VPN administré / réseau privé avec relais | Clés, routes et politique d'accès sous contrôle ; coordination externe et métadonnées possibles | Comparaison hors MVP, non sélectionné |
| ICE/STUN/TURN | ICE RFC 8445 cible UDP, signalisation séparée et infrastructure de relais ; ne remplace pas TLS/autorisation | Différé |
| Redirection publique ou ouverture automatique | Expose un point d'entrée ; ne résout ni CGNAT ni confiance applicative | Refusé |

Le canal chiffré ne prouve pas l'autorisation de lire un dossier : l'identité
applicative, la paire approuvée, la portée du grant, son expiration et sa
révocation, le consentement, le quota, l'intégrité SHA-256 et la publication
sans remplacement restent requis. Ne jamais utiliser un fallback non TLS,
un certificat non vérifié ou un accès plus large. Si le réseau privé n'est
pas joignable, afficher « réseau indisponible / non configuré », préserver
la source et le journal ; en cas d'état incertain, révision manuelle, sans
replay ni écrasement. Utiliser uniquement des fixtures locales pour une
démo ; aucune synchronisation distante annoncée.

## Sources et preuves datées

Les liens primaires suivants sont repris de la note intégrée #521
(consultation documentaire originale du 25/12/2026, sans nouvelle visite
externe le 27/12) : [RFC 4787](https://www.rfc-editor.org/rfc/rfc4787.html)
(exigences NAT UDP, pas une preuve TCP),
[RFC 6598](https://www.rfc-editor.org/rfc/rfc6598.html) (espace partagé CGN),
[RFC 6888](https://www.rfc-editor.org/info/rfc6888/) (CGN),
[RFC 8445](https://www.rfc-editor.org/rfc/rfc8445.html) (ICE UDP),
[RFC 8446](https://www.rfc-editor.org/rfc/rfc8446.html) (TLS 1.3),
[OpenSSH](https://man.openbsd.org/ssh.1),
[WireGuard](https://www.wireguard.com/quickstart/),
[Tailscale, types de connexion](https://tailscale.com/docs/reference/connection-types)
et [contrôle d'accès](https://tailscale.com/docs/features/access-control/acls).
Leurs conditions réelles ne sont pas vérifiées sur les machines de l'utilisateur.

- [PR #521](https://github.com/LylianMichel/DiskForge/pull/521) contient la
  comparaison initiale, les sources et les scénarios de décision sans réseau.
- [#177, preuve du 26/12](https://github.com/LylianMichel/DiskForge/issues/177#issuecomment-8095455939) :
  deux machines utilisées indépendamment, comparaison locale synthétique
  sur x64 et catalogue USB fictif sur ARM64 ; aucun trafic entre appareils.
- [#163, preuve du 27/12](https://github.com/LylianMichel/DiskForge/issues/163#issuecomment-8127875463) :
  14/14 scénarios locaux par architecture en séquentiel ; anomalie de
  collision de nom de fixture au premier passage parallèle ARM64 (13/14)
  conservée. Aucun dialogue réseau de production ni autorité distribuée.
- [#175, preuve partielle](https://github.com/LylianMichel/DiskForge/issues/175#issuecomment-8074058628) :
  planification locale et sauvegarde/restauration indépendantes ; pas de
  reprise d'une sauvegarde programmée après veille/coupure.
- Le registre `src/stitch/moduleRegistry.ts` au commit de référence laisse
  `syncforge`, `sync_pairing`, `sync_remote_delete` et `backup_versions` à
  false. Le reste de la suite n'apporte aucune preuve de trajet réseau.

## Décision et critères restant ouverts

Comparaison, note, limites, sources, repli : documentés. #178 reste ouvert :
décision DEV explicite sur ce périmètre et vérification des conditions réelles
encore nécessaires, portes #177 et #175 ouvertes. L'échange cloud–PC n'est
pas établi par la disponibilité séparée de ces deux environnements.
L'accès distant est hors MVP, et aucune configuration NAT, pare-feu, port,
tunnel, compte ou service n'a été créée ou modifiée pour ce relevé.
Aucun sondage, test réseau, activation, merge, tag ou clôture.
