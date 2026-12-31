import {safeDisplayLocale} from "./locale";

// Presentation labels only; native commands and report identity remain unchanged.
const FR=Object.freeze({
  aria:"Comparaison de répertoires",
  heading:"Vérification de deux répertoires V0.5",
  description:"Sélectionnez deux dossiers existants, une référence puis un dossier à vérifier, dans les fenêtres natives. Les chemins relatifs, dossiers vides, tailles et SHA-256 des fichiers ordinaires sont comparés en lecture seule. Fermez les applications qui utilisent ces dossiers ; aucune copie, migration ou suppression n'est effectuée.",
  limits:"256 Gio / 10 min par dossier au maximum par défaut. Les ACL, flux secondaires et le fonctionnement d'un jeu ne sont pas vérifiés. Une égalité observée ne permet pas de supprimer les données.",
  choose:"Choisir deux dossiers à comparer",
  cancel:"Annuler la vérification",
  nativeOnly:"Fonction disponible dans l’application native uniquement.",
  cancelling:"Annulation demandée ; attente de la fin de la lecture…",
  busy:"Sélections et confirmation natives, puis lecture des deux dossiers…",
  cancelled:"Annulation demandée. Aucun résultat positif affiché.",
  selectionCancelled:"Sélection ou confirmation annulée. Aucun résultat de vérification.",
  error:"Comparaison non validée : ",
  success:"Contenu principal identique, observé par SHA-256.",
  entry:"entrée",
  entries:"entrées",
  file:"fichier",
  files:"fichiers",
  verified:"vérifiés",
  resultLimit:"DiskForge n’a effectué aucune écriture de contenu. Ce résultat n’est pas un contrôle d’installation ni une autorisation de suppression."
});
const EN=Object.freeze({
  aria:"Directory comparison",
  heading:"Two-directory verification V0.5",
  description:"Select two existing folders, a reference folder and then a folder to verify, in the native dialogs. Relative paths, empty folders, sizes and SHA-256 hashes of regular files are compared in read-only mode. Close applications using these folders; no copying, migration or deletion is performed.",
  limits:"Default maximum: 256 GiB / 10 min per folder. ACLs, alternate data streams and whether a game works are not verified. Observed equality does not authorise deletion of data.",
  choose:"Choose two folders to compare",
  cancel:"Cancel verification",
  nativeOnly:"Available in the native application only.",
  cancelling:"Cancellation requested; waiting for reading to finish…",
  busy:"Native selections and confirmation, then reading both folders…",
  cancelled:"Cancellation requested. No positive result displayed.",
  selectionCancelled:"Selection or confirmation cancelled. No verification result.",
  error:"Comparison not validated: ",
  success:"Identical main content, observed via SHA-256.",
  entry:"entry",
  entries:"entries",
  file:"file",
  files:"files",
  verified:"verified",
  resultLimit:"DiskForge did not write any content. This result is neither an installation check nor authorisation to delete data."
} satisfies Record<keyof typeof FR,string>);
export function nativeDirectoryComparisonLabels(locale:unknown){
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
