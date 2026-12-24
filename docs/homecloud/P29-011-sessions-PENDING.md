# P29-011 (#324) — sessions directes, sans réseau

SessionService vérifie toujours le mot de passe avant d'émettre un bearer
CSPRNG (32 octets aléatoires), conserve uniquement SHA-256 du bearer
haute entropie (jamais un hash de mot de passe rapide), lie le record au
compte, expiration absolue 30 min sur horloge monotone. Au plus 128
sessions ; expiration purge, logout et révocation compte enlèvent les
records, redémarrage invalide tous les bearers. Pas de renouvellement
silencieux. Bearer brut retourné uniquement par une frontière explicite
et zeroized à la destruction ; pas de Debug/serde/log. Dummy secret
temporaire aussi zeroized ; la future interface doit protéger et effacer
ses propres entrées.

Tests réels hors réseau : comptes distincts et tokens distincts liés à
l'identité vérifiée, mauvais mot de passe/token inconnu/tronqué refusés,
hash uniquement, expiration exacte, horloge régressive, logout,
révocation et redémarrage. Le retour AccountId ne confère aucun droit
sur un dossier ; P29-013 doit réauthentifier le bearer à chaque accès.

PENDING : TLS LAN authentifié, transport et stockage du bearer protégés
coffre/auth-cookie selon architecture validée, CSRF/Origin, anti-bruteforce
et concurrence, autorisation RPC, aucun port ou cookie actif. Revue
[OWASP Session Management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)
et #158/#159/#193. Aucune session réelle, service distant ni compte user.
