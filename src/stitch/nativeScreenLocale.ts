import {safeDisplayLocale} from "./locale";
import type {Page} from "./viewState";

// Display labels only. Page keys remain route identifiers.
const FR_TITLES:Readonly<Record<Page,string>>=Object.freeze({
  "dashboard": "Tableau de bord",
  "disques": "Disques et volumes",
  "treemap": "Cartographie Treemap",
  "explorateur": "Explorateur de fichiers",
  "fichiers-volumineux": "Fichiers volumineux (> 1 Go)",
  "doublons": "Doublons (SHA-256)",
  "transfert": "Assistant de transfert sécurisé",
  "historique": "Historique des opérations",
  "jeux": "Bibliothèques de jeux",
  "rapports": "Rapports et restauration"
});
const EN_TITLES:Readonly<Record<Page,string>>=Object.freeze({
  "dashboard": "Dashboard",
  "disques": "Drives & volumes",
  "treemap": "Treemap",
  "explorateur": "File Explorer",
  "fichiers-volumineux": "Large files (> 1 GB)",
  "doublons": "Duplicates (SHA-256)",
  "transfert": "Secure transfer assistant",
  "historique": "Operation history",
  "jeux": "Game libraries",
  "rapports": "Reports and recovery"
});
const FR=Object.freeze({
  "nativeData": "Données natives",
  "cancelScan": "Annuler l’analyse",
  "refresh": "Actualiser",
  "refreshScan": "Actualiser le scan",
  "analyzeFolder": "Analyser un dossier",
  "refreshReport": "Actualiser le rapport",
  "scanStarted": "Analyse démarrée…",
  "unavailable": "Indisponible",
  "toggleTheme": "Basculer le thème clair ou sombre",
  "light": "Mode clair",
  "dark": "Mode sombre",
  "nativeUnavailable": "Fonctionnalité native non disponible",
  "previewOnly": "Ce module est une maquette dans la version web. Aucun résultat fictif n’est affiché dans l’application native.",
  "backExplorer": "Revenir à l’explorateur",
  "footer": "État local Storage Suite",
  "nativeMode": "Mode natif • ",
  "scanning": "Analyse en cours",
  "cached": "Cache non actualisé",
  "observed": "Rapport observé",
  "none": "Aucune analyse sélectionnée",
  "localActions": "DiskForge Ultimate • actions locales confirmées séparément"
});
const EN:Readonly<Record<keyof typeof FR,string>>=Object.freeze({
  "nativeData": "Native data",
  "cancelScan": "Cancel scan",
  "refresh": "Refresh",
  "refreshScan": "Refresh scan",
  "analyzeFolder": "Analyze folder",
  "refreshReport": "Refresh report",
  "scanStarted": "Scan started…",
  "unavailable": "Unavailable",
  "toggleTheme": "Toggle light or dark theme",
  "light": "Light mode",
  "dark": "Dark mode",
  "nativeUnavailable": "Native feature unavailable",
  "previewOnly": "This module is a mock-up in the web version. No fictitious results are shown in the native application.",
  "backExplorer": "Return to File Explorer",
  "footer": "Local Storage Suite status",
  "nativeMode": "Native mode • ",
  "scanning": "Scan in progress",
  "cached": "Cache not refreshed",
  "observed": "Observed report",
  "none": "No scan selected",
  "localActions": "DiskForge Ultimate • local actions confirmed separately"
});
export function nativeScreenLabels(locale:unknown){
  return safeDisplayLocale(locale)==="en"?{titles:EN_TITLES,text:EN}:{titles:FR_TITLES,text:FR};
}
