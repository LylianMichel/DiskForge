import type { Page } from "./viewState";

export type ModuleId = "diskforge" | "fileforge" | "syncforge" | "homecloud";
export type NavigationGroup = "Analyse" | "Fichiers" | "Opérations" | "Synchronisation" | "Intégrations" | "Préférences";
export type NavigationLayout = "legacy" | "grouped";
type LegacyEntry = { page: Page; label: string; group: NavigationGroup; module: "diskforge" };
type FutureEntry = { route: string; label: string; group: NavigationGroup; module: ModuleId; reason: string };

export const MODULES = Object.freeze({
  diskforge: Object.freeze({ label: "DiskForge", available: true }),
  fileforge: Object.freeze({ label: "FileForge", available: false }),
  syncforge: Object.freeze({ label: "SyncForge", available: false }),
  homecloud: Object.freeze({ label: "HomeCloud", available: false }),
});

// This is release configuration, not permissions or user preferences.
// No environment, URL, storage, renderer input or network can activate these.
export const FEATURE_FLAGS = Object.freeze({
  storage: true,
  fileforge: false,
  file_index: false,
  native_trash: false,
  syncforge: false,
  homecloud: false,
  sync_pairing: false,
  sync_remote_delete: false,
  backup_versions: false,
  optional_integrations: false,
});

// The original order remains the default until the developer validates the grouped design.
export const NAVIGATION_LAYOUT: NavigationLayout = "legacy";
export const LEGACY_NAVIGATION: readonly LegacyEntry[] = [
  {page:"dashboard", label:"Tableau de bord", group:"Analyse", module:"diskforge"},
  {page:"disques", label:"Disques", group:"Analyse", module:"diskforge"},
  {page:"treemap", label:"Cartographie Treemap", group:"Analyse", module:"diskforge"},
  {page:"explorateur", label:"Explorateur", group:"Fichiers", module:"diskforge"},
  {page:"fichiers-volumineux", label:"Fichiers volumineux", group:"Analyse", module:"diskforge"},
  {page:"doublons", label:"Doublons", group:"Analyse", module:"diskforge"},
  {page:"transfert", label:"Assistant de transfert", group:"Opérations", module:"diskforge"},
  {page:"historique", label:"Historique", group:"Opérations", module:"diskforge"},
  {page:"jeux", label:"Bibliothèques de jeux", group:"Intégrations", module:"diskforge"},
  {page:"rapports", label:"Rapports et restauration", group:"Opérations", module:"diskforge"},
];

const FUTURE_NAVIGATION: readonly FutureEntry[] = [
  {route:"fileforge",label:"FileForge",group:"Fichiers",module:"fileforge",reason:"Le module intégré n’est pas encore disponible."},
  {route:"recherche",label:"Recherche",group:"Fichiers",module:"fileforge",reason:"La recherche du futur index FileForge n’est pas encore disponible."},
  {route:"syncforge",label:"SyncForge",group:"Synchronisation",module:"syncforge",reason:"Le module de synchronisation n’est pas encore disponible."},
  {route:"synchronisation",label:"Synchronisation",group:"Synchronisation",module:"syncforge",reason:"La synchronisation n’est pas encore disponible."},
  {route:"conflits",label:"Différences et conflits",group:"Synchronisation",module:"syncforge",reason:"La résolution de conflits n’est pas encore disponible."},
  {route:"sauvegardes",label:"Sauvegardes",group:"Synchronisation",module:"syncforge",reason:"La gestion des versions de sauvegarde n’est pas encore disponible."},
  {route:"homecloud",label:"HomeCloud",group:"Intégrations",module:"homecloud",reason:"Le stockage réseau HomeCloud n’est pas encore disponible."},
  {route:"partages-cloud",label:"Partages et permissions",group:"Intégrations",module:"homecloud",reason:"Les permissions distantes ne sont pas encore disponibles."},
  {route:"restauration-cloud",label:"Restauration Cloud / NAS",group:"Intégrations",module:"homecloud",reason:"La restauration distante n’est pas encore disponible."},
  {route:"parametres",label:"Paramètres",group:"Préférences",module:"diskforge",reason:"Cette nouvelle vue n’est pas encore disponible."},
];
const GROUPS: readonly NavigationGroup[] = ["Analyse","Fichiers","Opérations","Synchronisation","Intégrations","Préférences"];

export function navigationSections(layout: NavigationLayout) {
  // This registry exposes only enabled operational routes. Informational V2 previews are separate.
  if(layout === "legacy") return [{group:null, entries: LEGACY_NAVIGATION}];
  return GROUPS.map(group=>({group,entries:LEGACY_NAVIGATION.filter(entry=>entry.group===group)}))
    .filter(section=>section.entries.length>0);
}

export type ShellRoute = { kind:"legacy"; page:Page } | { kind:"unavailable"; entry:FutureEntry; exact:boolean };

export function resolveShellRoute(hash:string):ShellRoute {
  const id=hash.slice(2);
  const legacy=LEGACY_NAVIGATION.find(entry=>entry.page===id);
  if(legacy) return {kind:"legacy",page:legacy.page};
  // Legacy exact-hash semantics are unchanged. Only reserved future routes
  // have a dedicated unavailable page, including attempted deep links.
  if(hash.startsWith("#/")) {
    const first=id.split(/[/?#]/,1)[0];
    const future=FUTURE_NAVIGATION.find(entry=>entry.route===first);
    if(future) return {kind:"unavailable",entry:future,exact:id===first};
  }
  return {kind:"legacy",page:"dashboard"};
}
