import {safeDisplayLocale} from "./locale";

// Display strings only. Native decisions, conditions and diagnostics retain their existing contract.
const FR=Object.freeze({
  "pagination": "Pagination",
  "previous": "Précédent",
  "next": "Suivant",
  "page": "Page",
  "group": "Groupe",
  "files": "fichiers",
  "perFile": "par fichier",
  "readingPaths": "Lecture des chemins…",
  "section": "Doublons natifs",
  "heading": "Vérification des doublons",
  "noFolder": "Aucun dossier sélectionné",
  "groups": "Groupes détectés",
  "candidates": "Candidats",
  "verified": "Fichiers vérifiés",
  "partial": "Vérification partielle : seuls les candidats vérifiés peuvent apparaître.",
  "incidents": "incident(s).",
  "none": "Aucun doublon détecté",
  "nonePartial": "Aucun groupe confirmé dans les résultats partiels",
  "scope": "Uniquement les fichiers du dossier analysé.",
  "load": "Chargement des groupes…",
  "estimate": "Égalité de taille et d’empreinte au moment de la lecture : l’espace récupérable n’est pas estimé."
});
const EN:Readonly<Record<keyof typeof FR,string>>=Object.freeze({
  "pagination": "Pagination",
  "previous": "Previous",
  "next": "Next",
  "page": "Page",
  "group": "Group",
  "files": "files",
  "perFile": "per file",
  "readingPaths": "Reading paths…",
  "section": "Native duplicates",
  "heading": "Duplicate verification",
  "noFolder": "No folder selected",
  "groups": "Detected groups",
  "candidates": "Candidates",
  "verified": "Verified files",
  "partial": "Partial verification: only verified candidates may appear.",
  "incidents": "incident(s).",
  "none": "No duplicates detected",
  "nonePartial": "No confirmed group in the partial results",
  "scope": "Only files from the scanned folder.",
  "load": "Loading groups…",
  "estimate": "Matching size and hash at the time of reading: recoverable space is not estimated."
});
export function nativeDuplicateLabels(locale:unknown):Readonly<Record<keyof typeof FR,string>>{
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
