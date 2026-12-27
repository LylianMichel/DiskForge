# P11-013 / #100 — observation d'une copie QA du lecteur compilé

Recette GitHub Actions Windows ARM64 hébergée, limitée à cette branche QA. Le candidat est compilé depuis les sources verrouillées. Les deux premières exécutions du harnais ont refusé le fichier d'origine ; la seconde a confirmé précisément un nombre de liens différent de un (CI 52122585252). Le fournisseur de signature n'a pas été appelé.

La recette suivante exige le refus strict de l'original, puis vérifie, sur des handles retenus et un chemin fixe appartenant à la compilation de recette, ses attributs ordinaires, un nombre de liens supérieur à un, son identité, longueur et SHA-256 attendue. Elle crée exclusivement un fichier nouveau dans un dossier de recette distinct. L'identité de la copie doit être différente ; le contrôle strict existant impose un seul lien et les empreintes des octets doivent être identiques. WinVerifyTrust observe **seulement la copie**, sans lancement, signature, ajout de certificat ni pin. La source reste inchangée et refusée ; le hash indépendant de la source et de la copie doit correspondre. Toute ambiguïté bloque la recette, sans repli.

**Nouvelle recette NOT_RUN avant CI.** Ce n'est pas une ouverture réelle de fichier, une preuve de provenance du lien ou une autorisation de lecteur. Un éventuel succès du fournisseur ne constitue pas un signataire ou pin indépendant.

Le ticket #100 reste ouvert : le lecteur doit encore être authentifié par une autorité de confiance indépendante, puis son ouverture réelle sûre testée. Aucun fichier utilisateur, aucune association Windows modifiée, aucun changement de production.
