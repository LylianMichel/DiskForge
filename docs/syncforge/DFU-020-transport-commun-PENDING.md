# #163 DFU-020 — transport + moteur commun (PENDING/PARTAGÉ)
Dépend #157 et #158–162. Intégration de contrat **purement simulée et inerte** : identité/appairage fixture → scope/grant/direction → réception/block bookkeeping → vérification hash/size et publication mock, sans effet. 3 tests ciblés : non approuvé/mauvaise identité jamais eligible, pause/reprise et duplicate non double-comptés, hash différent non publié et ack incertain, révocation bloque reprise et commit. Harness complet inclut les 14 tests S18 antérieurs + 3 scope S15 + 3 intégration = 20 tests purs. Pas de test TLS, transport, fichier, écriture atomique, hash réel ni authentification réelle. La variante ReadyForMockNativeRevalidation ne donne ni autorité ni appel moteur.
Contrat futur : réception via TLS bibliothèque reconnue et paire vérifiée, revision/nonce/version S17, consentement et grant folder/direction/expiry, nofollow root/identity révalidés à chaque bloc et commit, quota et temp exclusif commun P07 #25–28, taille/hash indépendant, publication atomique exclusive sans écraser et source préservée; journal JobRef commun, partiel/uncertain sans replay aveugle. Réutiliser constants/types S17 plutôt que maintenir la projection fixture en double. Pas de deuxième dépôt/installateur ni extension capability.
Critère réel : deux appareils approuvés, mauvais appareil refusé et hash différent non publié. Preuve Windows LAN isolé et révocation réellement testées par Lylian après #157/#162 et autorisation. Aucune opération actuelle, aucune validation release ou branche. PENDING.


L’intégration est uniquement un test de projection avec les mêmes modules S15/S17/S18 du runner fixture natif ; ne pas compter deux fois les tests de modules frères. La compilation et le réseau Windows/LAN ne sont pas prouvés par ces scénarios.

### Rejeu préparatoire sur la chaîne exacte

Runner test-only `syncforge_protocol_preparation` : 35/35 tests cumulés réussis, Linux x86_64 Cargo verrouillé/hors ligne. Contrats S15 exacts réutilisés ; aucun module runtime ajouté. Aucun test transport, socket/TLS, réseau, accès fichier utilisateur, synchronisation ou Windows/LAN. Gate PENDING ; pas de GO ni activation.

### Candidat cloud de composition sur les mêmes octets (NO-GO)

Les observations historiques ci-dessus précèdent #158 à #161. #157 est
clôturé ; #162 reste ouvert. Ce candidat découple les deux crates et leurs
lockfiles inchangés. Sur runner Linux hébergé uniquement, deux processus
de test exacts communiquent via un pipe anonyme hérité et borné. Aucun
service, réseau LAN, app IPC, données utilisateur, chemin distant, secret
ou artefact de payload. L'émetteur test-only capture dans une mémoire
zeroizing les **octets réels reçus** après mTLS, grant, SHA bloc/final et
EOF. Le receveur natif indépendant revalide les octets contre un contenu
fictif fixe calculé localement, un propriétaire fictif distinct, un dossier
neuf et un signal du superviseur attestant la réussite du test producteur.
Aucun jeton d'autorité produit ne transite. Les résultats sont vérifiés dans
le CI exact, pas présumés ; cas succès, tronqué, aucun propriétaire, aucun
producteur, signal de succès absent. Aucune publication en cas de refus ;
aucune modification de la source fictive. Linux emploie la publication
fixture hard-link exclusive du moteur, pas le runtime Windows NTFS.

Ce test n'établit pas l'autorité native distribuée, une révocation vivante
au commit, une reprise persistante/offset, une cible Windows réelle ni LAN.
Il ne peut franchir #163. Pour le futur : hôte de confiance utilisant le
graphe candidat existant (HomeCloud optionnel, OFF par défaut), buffer
vérifié borné, sélection native et identité/droit du dossier indépendants,
revérification par bloc et commit, refus de replay/epoch/pin, ordre de
révocation explicite et journal durable. Aucune adaptation runtime/API
n'est introduite ici. Pas de tag, activation ou clôture.
