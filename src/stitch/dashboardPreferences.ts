import {LEGACY_NAVIGATION} from "./moduleRegistry";
import type {Page} from "./viewState";

export const DASHBOARD_PREFS_KEY = "diskforge-dashboard-preferences-v1";
export const DASHBOARD_WIDGETS = [
  {id:"capacity",label:"Synthèse des capacités"},
  {id:"volumes",label:"Disques et volumes"},
  {id:"treemap",label:"Cartographie proportionnelle"},
  {id:"types",label:"Répartition par type"},
  {id:"largest",label:"Dossiers les plus volumineux"},
  {id:"operations",label:"Opérations de stockage"},
] as const;
export type DashboardWidget = typeof DASHBOARD_WIDGETS[number]["id"];
export type FavoritePage = Exclude<Page,"dashboard">;
export const FAVORITE_ENTRIES = LEGACY_NAVIGATION.filter(
  (entry):entry is typeof entry & {page:FavoritePage}=>entry.page!=="dashboard"
);
type Preferences = {
  version:1;
  order:DashboardWidget[];
  hidden:DashboardWidget[];
  favorites:FavoritePage[];
};
export type DashboardPreferences = Preferences;

export function defaultDashboardPreferences():Preferences {
  return {version:1,order:DASHBOARD_WIDGETS.map(w=>w.id),hidden:[],favorites:["disques","treemap","explorateur","transfert","rapports"]};
}

function isWidget(value:unknown):value is DashboardWidget {
  return DASHBOARD_WIDGETS.some(w=>w.id===value);
}
function isFavorite(value:unknown):value is FavoritePage {
  return FAVORITE_ENTRIES.some(entry=>entry.page===value);
}
function checkedList<T>(value:unknown,max:number,check:(v:unknown)=>v is T):value is T[] {
  return Array.isArray(value)&&value.length<=max&&Array.from(value).every(check)&&new Set(value).size===value.length;
}

// Preferences are display-only and use fixed allowlists. They never contain
// file paths, measurements, operation state, URLs or permission flags.
export function checkedDashboardPreferences(value:unknown):Preferences|null {
  if(!value||typeof value!=="object"||Array.isArray(value))return null;
  const r=value as Record<string,unknown>;
  if(Object.keys(r).some(k=>!["version","order","hidden","favorites"].includes(k))||r.version!==1
    ||!checkedList(r.order,DASHBOARD_WIDGETS.length,isWidget)||r.order.length!==DASHBOARD_WIDGETS.length
    ||!checkedList(r.hidden,DASHBOARD_WIDGETS.length,isWidget)
    ||!checkedList(r.favorites,FAVORITE_ENTRIES.length,isFavorite))return null;
  return {version:1,order:[...r.order],hidden:[...r.hidden],favorites:[...r.favorites]};
}
export function readDashboardPreferences():Preferences {
  try {
    const raw=localStorage.getItem(DASHBOARD_PREFS_KEY);
    if(raw&&raw.length<=4096)return checkedDashboardPreferences(JSON.parse(raw))??defaultDashboardPreferences();
  }catch{/* malformed data or no local storage */}
  return defaultDashboardPreferences();
}
export function saveDashboardPreferences(value:Preferences):boolean {
  const validated=checkedDashboardPreferences(value);
  if(!validated)return false;
  try {localStorage.setItem(DASHBOARD_PREFS_KEY,JSON.stringify(validated));return true;}catch{return false;}
}
export function resetDashboardPreferences():boolean {
  try {localStorage.removeItem(DASHBOARD_PREFS_KEY);return true;}catch{return false;}
}
