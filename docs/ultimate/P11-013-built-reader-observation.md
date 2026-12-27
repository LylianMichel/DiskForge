# P11-013 / #100 — observation du lecteur candidat réellement compilé

Recette GitHub Actions Windows ARM64 hébergée, limitée à cette branche QA. Le candidat est compilé depuis les sources verrouillées. Le harnais n'exécute jamais le lecteur ; il observe le PE ARM64 par le handle verrouillé existant, calcule sa SHA-256 et relève le résultat complet WinVerifyTrust (VERIFY/CLOSE). Un calcul SHA-256 indépendant avant/après doit être identique. Un résultat accepté par le fournisseur ne constitue pas un pin indépendant ni une approbation.

**NOT_RUN avant CI.** Aucun fichier utilisateur, aucune association Windows modifiée, aucun certificat importé, aucune signature ou autorisation créée. Le candidat reste bloqué. Le ticket #100 reste ouvert : il manque un éditeur/signataire et une empreinte établis indépendamment, puis une ouverture réelle sûre de fichier.
