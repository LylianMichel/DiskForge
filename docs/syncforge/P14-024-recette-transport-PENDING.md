# #162 P14-024 — V0.3 transport sécurisé
**PENDING / NO-GO.** DEV, dépend #161/#157 ; #135 et #145 et #157 non franchis par cette préparation. Critère : appareil non approuvé ne lit rien, transfert interrompu reprend sans corruption.
Preuves présentes : #158 4 tests pair mock, #159 3 tests grants seulement corrélation, #160 3 tests geometry/reçus mock/reprise, #161 4 tests préconditions publication/hash/refus. Aucun TLS, socket, transport, lecture, écriture, appairage, hash réel ou test LAN effectué. Premier test négatif : aucun appareil non approuvé ne passe la projection mock ; ce n'est pas preuve d'absence de lecture réelle.
Future recette uniquement après validation #157 protocole et accord Lylian, deux appareils/VM LAN isolés avec dossiers fictifs distincts : vérification mutuelle d'identité/pair et code/empreinte, refus appareil/grant/direction/dossier non autorisé (avant émission de métadonnées), révocation immédiate, transfert interrompu sur artefact synthétique (interruption contrôlée), réouverture et validation indépendante taille/hash/identité/temp/quota, reprise sans doublon et publication exclusive sans modifier source ni cible existante, hash différent non publié, ack/journal manquant => incertain, rapport et preuve SHA cible. Aucun réseau public ou service permanent. Les preuves exactes doivent distinguer mock, runner cloud, VM/PC cible. Lylian décide GO/NO-GO, pas de tag/promotion/release ni clôture.

### Rejeu exact préparatoire sur la chaîne S16→S18

Arbre local parent de préparation #161, tree `caece3366185d57cf140f6c4493eea6ec06607a5` : 32/32 tests du runner unique `syncforge_protocol_preparation` réussis, Linux x86_64 Cargo verrouillé/hors ligne. Documentation seule à ce stade, sans nouveau build ni validation native réelle. Gates PENDING, aucun GO.

### Recette cloud complémentaire, candidat test-only

Les observations historiques de la préparation initiale (avant les PR #560 à #575)
ci-dessus ne sont pas le dernier état. Sur dev
`b003133d406d0aa5405b16b5f7cf80046047fb4c`, #158, #159, #160 et #161 ont
désormais des preuves distinctes : vraie mTLS en duplex et TCP loopback, reçu
réel lié à une approbation propriétaire, blocs bornés et SHA indépendant,
puis publication native d'un buffer synthétique vérifié (NTFS Windows et
fixture Linux). #157 est clôturé sur GitHub ; le protocole a franchi cette
porte, distincte de la reprise native et de la cible DEV. Aucun de ces résultats
n'établit un transfert produit mTLS → publication sur les mêmes octets.

Deux nouvelles recettes bornées sont ajoutées sur cette branche :

- `p14_024_actual_mtls_fresh_retry_after_first_verified_block` : absence
  d'accord propriétaire => zéro lecture de payload et zéro octet accepté ;
  interruption TLS sans close_notify après le premier bloc validé, aucun
  succès final ; nouvelle session et nouvelle approbation, nouveau ledger,
  retransmission intégrale, SHA par bloc et SHA indépendant final, EOF exact.
- `p14_024_fresh_verified_retry_preserves_old_partial_and_source` : annulation
  du publisher après écriture réelle d'un bloc, partiel préservé et journal
  non publié ; nouveau plan, nouveau dossier et journal fictifs distincts,
  nouvelle vérification indépendante des octets, publication exclusive
  intacte et ancien partiel/journal/source préservés.

Ce sont deux preuves séparées de **retransmission depuis zéro**, pas un
mécanisme de reprise par offset avec état persistant, pas une reprise
automatique sur le même dossier. Les tests ne modifient aucune API ni
fonctionnalité runtime, ne cherchent aucun PC ni service réseau. Les
résultats doivent être lus dans le CI de la branche exacte, pas présumés.
**NO-GO #162** : restent à démontrer la reprise réellement intégrée et
persistante si requise, la cible DEV et sa validation ;
#163 (LAN/porte native) est distinct. Pas de tag, release, activation ou
clôture sur ces seuls essais.
