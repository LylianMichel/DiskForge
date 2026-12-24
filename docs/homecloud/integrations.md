# P29-008 (#321) – intégrations, menaces, environnement PENDING

HomeCloud reste désactivé ; les tests ne démarrent aucune application
serveur, n'utilisent ni compte réel, réseau, stockage distant ni privilège.
Préparer le serveur personnel LAN comme un service facultatif du même
dépôt seulement après approbation des choix techniques.

| Point externe | Source officielle vérifiée le 24/12/2026 | Droits/coût/inconnues |
|---|---|---|
| Rust/Axum | [documentation](https://docs.rs/axum/latest/axum/), [licence MIT](https://github.com/tokio-rs/axum/blob/main/LICENSE) | logiciel libre, dépendances exactes et MSRV à verrouiller après choix ; aucun service installé ni abonnement |
| PostgreSQL | [licence PostgreSQL](https://www.postgresql.org/about/licence/), [RLS](https://www.postgresql.org/docs/current/ddl-rowsecurity.html) | licence sans redevance, coûts matériels/maintenance inconnus ; rôle minimal, propriétaire et superuser peuvent contourner RLS, ne pas s'appuyer sur RLS seul ; version/migrations/driver à valider |
| TLS LAN | [RFC8446](https://www.rfc-editor.org/rfc/rfc8446.html) | identité serveur vérifiée, PKI/CA LAN à choisir ; TLS ne prouve pas l'ACL applicative ni le chiffrement au repos |
| Desktop | [Tauri capabilities](https://v2.tauri.app/security/capabilities/), [permissions](https://v2.tauri.app/security/permissions/) | aucun droit filesystem/network ajouté ; le frontend ne reçoit ni secret ni chemin absolu ; vérifier chaque frontière IPC lors d'une future activation |
| Stockage / versions | #193–195 historiques, P07 vérification de transfert, P14 manifests | chemin de stockage dédié et indépendant des noms client, quotas et sauvegarde ; permissions no-follow/reparse/ACL à prouver sous Windows/Linux |
| Reverse proxy/remote | #193 étude protocoles | aucun fournisseur, port, domaine, NAT, certificat ou coût engagé ; accès public hors V1.0, options et licence reverse proxy en attente |

Les licences indiquées sont celles des projets candidats, pas un audit
de leur arbre transitive ni la licence de DiskForge. Aucun téléchargement,
dépendance, compte, frais ni autorisation supplémentaire aujourd'hui.
Mock existant : FixtureCatalog du domaine et fixtures deux comptes ;
tests d'intégration synthétiques grant exact/expiration/révocation,
doublon ACL et catalogue surdimensionné. Données et identités fictives,
aucune preuve de sécurité d'un vrai serveur.

## Recette DEV future sur VM/sandbox dédiée

- Exécuter service uniquement sur hôte/port et LAN de test approuvés,
  limiter pare-feu, vérifier identité TLS et ACL serveur par objet.
- Installer DB officielle après choix, rôle application sans superuser,
  stockage neuf hors dossier réel, deux comptes test et secrets uniques dans
  coffre/local hors Git. Aucun service lancé automatiquement.
- Tester requêtes objet étranger, token erroné/expiré/révoqué, quota
  concurrents, upload interrompu, taille/hash différents, chemin/alias et
  liens/reparse, sauvegarde DB/blobs cohérente/restauration vers zone neuve.
- Offline et données obsolètes doivent être indiqués, jamais une taille
  inventée, aucune réauthentification silencieuse ou transfert automatique.
- P29-010..047 : tests auth/DB, flux, versions, partage, backup et release
  restent distincts. #94/#143 et #193–195 servent de références. Pas de GO
  #321 tant que DEV n'a pas approuvé environnement, coûts, droits et licences.
