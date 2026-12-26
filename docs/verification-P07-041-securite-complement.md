# P07-041 (#41) — Complément du 26/12/2026

Référence de l'audit documentaire initial :
[verification-P07-041-securite.md](verification-P07-041-securite.md).
Le présent complément décrit les preuves ajoutées après ce relevé ;
aucune release stable, aucune modification de droits système et aucune
clôture automatique de #41 n'en découlent.

## Actualisation de la matrice section 6

| Cas | Observation vérifiée | Limite |
|---|---|---|
| Fichier ouvert, DACL refusée, liens cycliques | CI #568 [51949064141](https://github.com/LylianMichel/DiskForge/actions/runs/51949064141), Windows ARM64 160616629614 : marqueur `WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS`, tests `junction_cycle_not_followed` et `windows_locked_regular_source_refuses_before_publication_and_releases_selection` OK. Linux 160616629728 : lien cyclique, garde-fous statiques et redaction OK. | Fixtures synthétiques ; pas de compte Windows standard propre. |
| Disque plein / collision / interruption | #83 fermé avec GO DEV, [PR #567](https://github.com/LylianMichel/DiskForge/pull/567), CI intégration [51947564540](https://github.com/LylianMichel/DiskForge/actions/runs/51947564540) 2/2. Recette VHD réelle après rustfmt [51947492513](https://github.com/LylianMichel/DiskForge/actions/runs/51947492513), job 160611635985, head `3f4150947967e4c365c53b4209cff35d610668f0` : erreur OS Win32 112 moteur et journal, préflight refus, nouveau consentement et plan, SHA/collision, pause-reprise/annulation, terminaison du seul enfant après rename NTFS natif avant journal. Nettoyage images et inventaire physique inchangé. | Deux volumes virtuels NTFS bornés (128/256 Mio), Windows ARM64, pas de coupure électrique matérielle, débranchement USB ou redémarrage OS réel. Le journal reste non autorisant et le statut incertain conservateur. |
| Doublons, Unicode, empreinte | #40 fermé : preuve physique ARM64 scan/doublon/copie SHA 32 octets/collision refusée et restauration après actualisation ; CI #568 tests des limites, Unicode et identité. | Copie non destructive, pas déplacement littéral #39. |
| Secrets/confidentialité | Relevé #558 : historique public annoncé, artifacts bornés, lockfiles RustSec/npm, export JSON et restauration physique x64. CI #568 réexécute les garde-fous statiques + tests export/restore. | Heuristiques bornées, pas de certification d'absence de secrets ni nouvelle inspection de tous les anciens artifacts après chaque fusion. |
| Droits nouveaux modules | #315 fermé avec GO : [PR #568](https://github.com/LylianMichel/DiskForge/pull/568), Windows ARM64 PostgreSQL 18.4 temporaire SCRAM sur 127.0.0.1, deux rôles non-admin, deux lectures admises, deux refus croisés, mauvais mot de passe refusé ; données intactes, arrêt propre et secret temporaire absent. | Rôles PostgreSQL non-admin, pas un compte Windows standard ; aucun service HomeCloud exposé. |
| Appairage et nouvelles entrées | #158 reste ouvert : [PR #560](https://github.com/LylianMichel/DiskForge/pull/560), [CI 51936607833](https://github.com/LylianMichel/DiskForge/actions/runs/51936607833), TLS 1.3 mutuel réel duplex, empreintes indépendantes et refus CA/pin/anonyme/nonce/rejeu/expiration. [PR #564](https://github.com/LylianMichel/DiskForge/pull/564), [CI 51938636021](https://github.com/LylianMichel/DiskForge/actions/runs/51938636021), deux tests TCP Linux réels locaux 127.0.0.1:0 et refus reconnexion sans nouvelle approbation. | Test-only et module dormant, aucun réseau LAN/WAN, aucun droit de fichier, pas de preuve UI ni deux machines. |

## Nouvelle recette ciblée — historique n'est pas autorité

Le test Windows NTFS
`transfer::reports::native::tests::history_boundaries::historical_path_is_not_authority_and_native_reports_are_redacted`
utilise les véritables fonctions `prepare_export/publish` et
`prepare_restore/publish`, uniquement des dossiers synthétiques
créés exclusivement pour le test, sans opération sur des données
utilisateur. Il transforme volontairement les seules lignes de son
journal SQLite de fixture afin de distinguer l'ancienne localisation
du fichier explicitement choisi lors d'une restauration.

- Export des rapports publié et échoué en JSON et CSV ; allowlist exacte
  de huit champs, pas de chemin, nom, empreinte ou erreur brute
  (marqueurs synthétiques). Le fichier déjà exporté est conservé.
- Le backup de même nom et même taille mais contenu différent, un ID
  invalide ou un rapport échoué sont refusés avant toute écriture
  de restauration ; nombre de lignes du journal et destination vide.
- Une sélection distincte du chemin historique inexistant mais au SHA
  correct permet une vraie restauration native, sans ouvrir l'ancien
  chemin. Source, backup, mauvais backup, sentinelle et anciens
  enregistrements restent intacts ; collision réelle refusée.
- Le test est non ignoré sous Windows et appartient au harnais natif
  ordinaire. Le résultat ne sera revendiqué qu'après lecture de son
  log CI sur le SHA exact de la PR. Le consentement natif est représenté
  par le harnais de recette, pas par une validation UI utilisateur.

## État des contrôles restant distincts

- Contrôle actuel de l'index crates.io et marqueurs yanked : **NON CONFIRMÉ**.
  La restriction réseau du relevé précédent empêche la conclusion ;
  aucun contournement ni nouvelle analyse globale déclarée. Les audits
  RustSec/npm déjà établis sont bornés aux lockfiles et bases cités,
  pas une preuve d'absence de vulnérabilité ou paquet retiré.
- #42 : machine/VM Windows propre avec compte standard, installation,
  arrêt/démarrage, désinstallation et persistance/restauration réelles.
  Les recettes CI et PostgreSQL non-admin ne sont pas un substitut.
- La confidentialité des logs/exports sur le candidat final et
  l'arbitrage des limites sont encore soumis au développeur. La
  certification/qualification de release stable, les dépendances
  actuelles, licences et les contrôles complémentaires de chaque module
  restent distincts. Aucune publication stable avec anomalie bloquante.

Le présent addendum ne donne aucune autorité supplémentaire à un chemin
historique ni à un rapport et ne modifie aucun comportement de production.
