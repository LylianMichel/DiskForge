import {safeDisplayLocale} from "./locale";

// Display only; block identities, paths, report conditions and native calls do not use translations.
const FR=Object.freeze({
  partial:"Résultats partiels : uniquement les fichiers observés.",
  logicalOnly:"Tailles logiques, pas une estimation d’espace récupérable.",
  running:"Analyse en cours",
  noFolder:"Aucun dossier analysé",
  chooseFolder:"Choisissez un dossier pour afficher la cartographie réelle.",
  missingTreemap:"Cartographie indisponible pour ce rapport.",
  groupMode:"Regrouper la cartographie",
  folders:"Dossiers",
  types:"Types",
  knownSizeMap:"Treemap des tailles connues",
  noPositive:"Cartographie indisponible : aucune surface positive représentable.",
  proportional:"Surface proportionnelle aux tailles connues affichées. Les tailles nulles ou indisponibles restent dans le tableau.",
  inspector:"Inspecteur de bloc",
  fileGroup:"Groupe de fichiers",
  logicalSize:"Taille logique",
  share:"Part affichée",
  unavailable:"Indisponible",
  observedFiles:"Fichiers observés",
  openFileForge:"Ouvrir dans FileForge (lecture seule)",
  selectBlock:"Sélectionnez un bloc pour afficher ses informations.",
  group:"Groupe",
  files:"Fichiers",
  noGroup:"Aucun groupe observé.",
});
export type TreemapMessageKey=keyof typeof FR;
const EN=Object.freeze({
  partial:"Partial results: observed files only.",
  logicalOnly:"Logical sizes, not an estimate of reclaimable space.",
  running:"Scan in progress",
  noFolder:"No folder scanned",
  chooseFolder:"Choose a folder to display its actual treemap.",
  missingTreemap:"Treemap unavailable for this report.",
  groupMode:"Group the treemap",
  folders:"Folders",
  types:"Types",
  knownSizeMap:"Treemap of known sizes",
  noPositive:"Treemap unavailable: no positive area to display.",
  proportional:"Area proportional to the known sizes displayed. Zero or unavailable sizes remain in the table.",
  inspector:"Block inspector",
  fileGroup:"File group",
  logicalSize:"Logical size",
  share:"Displayed share",
  unavailable:"Unavailable",
  observedFiles:"Observed files",
  openFileForge:"Open in FileForge (read-only)",
  selectBlock:"Select a block to view its information.",
  group:"Group",
  files:"Files",
  noGroup:"No group observed.",
} satisfies Record<TreemapMessageKey,string>);
export function treemapMessage(locale:unknown,key:TreemapMessageKey):string {
  return (safeDisplayLocale(locale)==="en"?EN:FR)[key];
}
