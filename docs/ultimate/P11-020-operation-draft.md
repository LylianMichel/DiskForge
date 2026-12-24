# P11-020 (#108) — Intentions d'opérations FileForge (préparation)

**PENDING : aucune opération réelle ni validation de cible.** Source #108,
Sprint 11 V2.0, P0 PARTAGÉ, dépend #106 et #107. Critère : créer dossier,
renommer, copier, déplacer, aperçu/mocks/erreurs et effet vérifié avec
autorisation DEV. Ce patch n'établit aucun effet réel. Ne pas clôturer.
Base préparatoire exacte #107 : 2ef7c121446e952c451dc3429f126d2a12e4a4da
(arbre 4330af7be6c4b32c350daa24067d5ebd30febc51), gates #101/#106
PENDING, FileForge OFF. Aucun nouveau IPC, capability ou route active.

Extension non autorisante du modèle OperationIntent existant : nom de composant
explicite pour créer/renommer, nom original seulement copier/déplacer (façade
P07/#83 conserve le nom). ChildName prévalide refus traversal, ADS, séparateurs,
bidi/contrôles, alias DOS, réservés, préfixe partiel interne et longueur UTF-16 ;
Unicode normal est conservé. Pas de normalisation des noms ni proof collision.
Les contrôles nom sont un sous-ensemble prudent pure, à revoir avec #81 avant
activation ; les contrôles d'identité/no-follow du natif restent autoritatifs.

Preview consulte uniquement metadata via les catalogues déjà fournis, vérifie
référence exacte, source fichier et cible dossier lorsque nécessaire, refuse
liens/absence/mauvaise racine. Aucune résolution de parent, création, copie
ou simulation de droits : status retourne Unavailable dans tous les cas.
Create/Rename/Move indisponibles ; Copy indique uniquement qu'un workflow
natif déjà existant serait nécessaire. Trash/Delete refusés et ne font pas
partie de ce sprint. Pas de copie récursive, multi-sélection ni root-only
destination non représentable par EntryRef à ce stade. Une observation
File n'établit pas identité stable, nombre de liens, droits ou absence de
collision. Ne pas appeler ce preview une confirmation ou un permis.

## Réutilisation obligatoire

#25 espace/collisions, #26 copie par blocs et progression, #27 hash/taille,
#28 journal/source préservée, #29 recette : réutiliser exactement le moteur
NativeTransferState + façade #83, sans nouveau worker ni nouveau journal.
Le bridge #107 ne donne aucun droit. Copier exige sélection source/cible et
confirmation natives, revalidation et publication non-remplacement.

Création exclusive de dossier et renommage no-replace avec identités
revalidées restent à concevoir/tester sur cible autorisée ; pas de mkdir
récursif, pas de rollback destructif. Déplacer sur même volume exige
primitive prouvée et consentement ; inter-volume = copie vérifiée puis
nouvelle décision distincte sur retrait, jamais retrait automatique ni
présentation « déplacé » après seule copie. Ne pas élargir #83 à ces effets.

Collisions #109 : aucun remplacement silencieux/autorisation indirecte ;
choix autre cible/nom et confirmation nouvelle. Queue #110 : même JobRef
et propriétaire natif. #111 vérification réelle inter-volume, #112 gate
collision/interruption, #113 projection commune. Le développeur autorise et
valide sur fixtures dédiées. Une réussite de tests pure n'est pas un succès
d'écriture sur Windows, aucun tag ni Go.
