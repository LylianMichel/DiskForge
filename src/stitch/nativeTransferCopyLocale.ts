import {safeDisplayLocale} from "./locale";

// Presentation only; copy authority, state and action identifiers remain native.
const FR=Object.freeze({
  fileforgeAria:"Copie vérifiée depuis FileForge",
  transferAria:"Copie vérifiée depuis Transferts",
  fileforgeTitle:"FileForge — copie vérifiée",
  transferTitle:"Copie sécurisée V0.4",
  description:"Un fichier ordinaire à la fois, entre dossiers NTFS locaux sur Windows. Sélection puis confirmation dans les fenêtres natives. L’original est toujours conservé ; aucune substitution d’un fichier existant. Les ACL, flux secondaires et métadonnées étendues ne sont pas copiés.",
  fileforgeDescription:"Choisissez à nouveau le fichier source puis le dossier cible dans les dialogues natifs. La racine, la ligne affichée et les résultats de recherche ne donnent aucun droit de copie. Même tâche, progression et journal que dans Transferts ; aucun déplacement, renommage ou suppression.",
  fileforgeChoose:"Copier un fichier (sélection native)",
  transferChoose:"Choisir un fichier et sa destination",
  distinct:"Conserver une copie distincte",
  cancelling:"Annulation…",
  cancel:"Annuler la copie",
  refresh:"Actualiser le transfert",
  follow:"Suivre dans Transferts",
  history:"Journal des transferts",
  busy:"Sélection ou confirmation native…",
  active:"Lecture, écriture et vérification. La progression à 100 % ne signifie pas encore que la publication est terminée.",
  last:"Dernière tâche enregistrée ; aucune nouvelle copie confirmée.",
  transferSection:"Transfert natif"
});
const EN=Object.freeze({
  fileforgeAria:"Verified copy from FileForge",
  transferAria:"Verified copy from Transfers",
  fileforgeTitle:"FileForge — verified copy",
  transferTitle:"Verified copy V0.4",
  description:"One regular file at a time, between local NTFS folders on Windows. Select and then confirm in the native dialogs. The original is always retained; no existing file is replaced. ACLs, alternate data streams and extended metadata are not copied.",
  fileforgeDescription:"Select the source file again and then the destination folder in the native dialogs. The root, displayed row and search results grant no copy permission. The same task, progress and log are shown in Transfers; no moving, renaming or deletion.",
  fileforgeChoose:"Copy a file (native selection)",
  transferChoose:"Choose a file and its destination",
  distinct:"Keep a separate copy",
  cancelling:"Cancelling…",
  cancel:"Cancel copy",
  refresh:"Refresh transfer",
  follow:"Follow in Transfers",
  history:"Transfer log",
  busy:"Native selection or confirmation…",
  active:"Reading, writing and verification. Progress at 100% does not yet mean publication is complete.",
  last:"Last recorded task; no new copy confirmed.",
  transferSection:"Native transfer"
} satisfies Record<keyof typeof FR,string>);
export function nativeTransferCopyLabels(locale:unknown){
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
