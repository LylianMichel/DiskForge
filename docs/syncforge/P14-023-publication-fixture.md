# #161 P14-023 — vérification et publication, préconditions simulées
S18 P0 PARTAGÉ, dépend #160/#157. Mock assess compare plan/révision, grant, identité et scope, source préservée, tous blocs, labels de hash taille finale, cible absente, temp attesté, confirmation mock, journal/quota. Positive ReadyForMockNativeRevalidation n'exécute rien; retour publication synthétique distinct, ack/journal manquant => incertain, hash différent jamais déclaré publié. 4 tests ciblés. Aucun vrai calcul hash, fichier, écriture/rename atomique, transfert, réseau ni opération. L'écriture atomique future doit réutiliser P07 #25–28 (handle temp exclusif, hash complet indépendant, publication no-replace), revalider identity/volume/droits/racine juste avant effet, source conservée et pas de replay si incertain. Aucun fallback overwrite/delete, quota plein refuse. Vérification réelle VM autorisée et revue sécurité DEV restent requises.


Préparation test-only : `crates/diskforge-native/tests/support/syncforge_transport_mock/` dans le même runner fixture S17/18. Contrats S15 réutilisés, limites S17 importées, aucune nouvelle permission, socket, transport ou crypto. Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Les résultats historiques du harness privé ne sont pas une preuve native Windows ni une validation de cette branche. PENDING.


## Composition native test-only des blocs synthétiques (sans transport réel)

La recette `transfer::remote_restore::tests::sync_publication` compose
le **même vérificateur de blocs #160** (BlockPlan/ReceiptLedger/Read
borné/SHA-256 du bloc et du fichier complet) avec le chemin privé déjà
existant `CheckedRemoteDownload` puis `PreparedRemoteRestore::publish`
sur Windows. Sur Linux la recette appelle `execute_journaled` et le
publisher hard-link exclusif **de fixture déjà existant**, pas un
publisher Linux de production ajouté. Le moteur, les dépendances,
lockfiles, capacités et commandes de produit restent inchangés.

Le fichier source et les dossiers destination/journal sont des
fixtures temporaires distinctes exclusivement créées par le test.
Une décision de propriétaire distincte, le grant **fixture**, le
plan/hash source indépendant et une vérification complète du buffer
immuable sont exigés avant tout effet de destination ou création
de son journal. Le même buffer est ensuite rehashé par le constructeur
existant; chaque write natif conserve ses contrôles d'autorité,
d'annulation, d'identité/racine et de collision. Le journal vérifié
précède la publication exclusive. Aucune chaîne distante ne choisit
un chemin ou un nom; aucun fichier personnel, réseau, IPC, scanner
ou permission supplémentaire.

Trois cas : source synthétique >1 Mio composée en vrais blocs puis
copie atomique vérifiée, source/témoin préservés et journal terminal ;
bloc/fichier final incorrect, EOF court/suffixe, absence propriétaire
ou autorité fixture, annulation avant staging => destination et journal
vides ; annulation après réel partiel et collision synthétique injectée
après journal vérifié => aucun remplacement, partiel préservé et statut
non publié/incertain. Le journal ne stocke ni hash de contenu ni nom
personnel. Les tests de #160 importés sont réutilisés et ne doivent pas
être comptés deux fois.

**Limite importante :** ce buffer synthétique n'est pas le flux réellement
authentifié dans #160. La preuve mTLS réelle de #160 et cette composition
native sont deux recettes distinctes ; elles ne démontrent pas un
raccordement mTLS→publication dans le même processus opérationnel.
L'introduction d'une dépendance dev native→HomeCloud serait une
expansion de lockfile (paquets TLS absents du lockfile natif) et n'est
pas autorisée. Une preuve intégrée future doit être conçue séparément,
sans API de test exposée, ni transport ou data authority dérivés des mocks.
Le gate #163 et les confirmations développeur restent indépendants.
