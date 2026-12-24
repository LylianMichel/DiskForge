import {LEGACY_NAVIGATION} from "./moduleRegistry";
import type {Page} from "./viewState";

// V2 visual grouping only: legacy operations plus informational preview links, never
// a route/permission grant. SyncForge/HomeCloud are visible as future modules.
type Group={group:string;pages:readonly Page[];availability?:string;previews?:readonly {route:string;label:string}[]};
const groups:readonly Group[]=[
  {group:"Aperçu",pages:["dashboard","disques"]},
  {group:"DiskForge",pages:["treemap","fichiers-volumineux","doublons","transfert","historique","rapports"]},
  {group:"FileForge",pages:["explorateur","jeux"]},
  {group:"SyncForge",pages:[],availability:"Intégration en cours",previews:[
    {route:"synchronisation",label:"Synchronisation"},
    {route:"conflits",label:"Différences & conflits"},
    {route:"sauvegardes",label:"Sauvegardes & versions"},
  ]},
  {group:"HomeCloud",pages:[],availability:"Non disponible",previews:[
    {route:"homecloud",label:"Explorateur Cloud / NAS"},
    {route:"partages-cloud",label:"Partages & permissions"},
    {route:"restauration-cloud",label:"Restauration"},
  ]},
];
export function storageNavigation(){
  return groups.map(({group,pages,availability,previews})=>({
    group,
    entries:pages.flatMap(page=>LEGACY_NAVIGATION.filter(entry=>entry.page===page)),
    availability,previews:previews??[],
  }));
}
