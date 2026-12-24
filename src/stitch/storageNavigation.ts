import {LEGACY_NAVIGATION} from "./moduleRegistry";
import type {Page} from "./viewState";

// V2 visual grouping only: links are exactly the pre-existing routes, never
// a route/permission grant. SyncForge/HomeCloud are visible as future modules.
type Group={group:string;pages:readonly Page[];availability?:string};
const groups:readonly Group[]=[
  {group:"Aperçu",pages:["dashboard","disques"]},
  {group:"DiskForge",pages:["treemap","fichiers-volumineux","doublons","transfert","historique","rapports"]},
  {group:"FileForge",pages:["explorateur","jeux"]},
  {group:"SyncForge",pages:[],availability:"Intégration en cours"},
  {group:"HomeCloud",pages:[],availability:"Non disponible"},
];
export function storageNavigation(){
  return groups.map(({group,pages,availability})=>({
    group,
    entries:pages.flatMap(page=>LEGACY_NAVIGATION.filter(entry=>entry.page===page)),
    availability,
  }));
}
