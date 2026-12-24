# P29-019 (#332) — upload interrompu/reprise prouvée

API locale begin/append/finish/abandon au sein du même service dormant.
Identifiant opaque généré serveur, réservation quota liée au compte
et dossier, état et handle exclusifs conservés en mémoire. Chaque action
résout à nouveau bearer, vérifie owner/folder/size et réservation.
Pas de reprise par ID ou offset seuls : relire le préfixe exact sur le
handle, vérifier identité, longueur et SHA-256 reçu auparavant, puis
comparer preuve fournie par le client ; offset exact, jamais append
aveugle. Après EOF court, partie reste non publiée ; après I/O en erreur,
surdébit, altération ou identité invalide, fail closed. Finish exige
taille intégrale, SHA-256 complet et publication NOREPLACE + transaction.

Tests : pause et reprise réelle du même objet par même compte (nouvelle
session authentifiée permise) après bonne preuve ; autre compte, token
révoqué, mauvais offset/hash, partie modifiée, erreur I/O refusés ;
aucune métadonnée partielle, téléchargement final strictement identique.
Abandon explicite ne supprime pas automatiquement ; transfert en mémoire
retiré mais partie et quota conservés jusqu'à réconciliation vérifiée.
Crash/redémarrage : handle/état non restaurables, aucune reprise automatique
ou autorisation par simple ID ; future journalisation et persistance DB/
blob à valider avant production. Pas de service LAN réel, pas de requête
HTTP, pas de réseau ni stockage utilisateur. #27/#29/#160 historiques.
