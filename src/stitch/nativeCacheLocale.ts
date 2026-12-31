import {safeDisplayLocale} from "./locale";

// Display only: cache operation identifiers, native diagnostics and report data are unchanged.
type AgeUnit="min"|"h"|"d";
const FR=Object.freeze({
  aria:"Cache de scan",
  unknownDate:"Date inconnue",
  futureDate:"Date future (vérifiez l’horloge)",
  justNow:"À l’instant",
  age:(value:number,unit:AgeUnit)=>"Il y a "+value+" "+(unit==="d"?"j":unit),
  lastScan:"Dernière analyse : ",
  noTimestamp:"Aucun horodatage disponible",
  cachedSuffix:" • Cache local, non actualisé",
  save:"Enregistrer le scan",
  load:"Charger le cache",
  clear:"Effacer le cache",
  description:"Le cache contient uniquement les métadonnées et noms des fichiers, enregistrés localement à votre demande. Relancez une analyse pour rafraîchir le dossier.",
  stale:"Rapport issu du cache : le disque n’a pas été relu.",
  busy:"Traitement du cache…",
});
const EN=Object.freeze({
  aria:"Scan cache",
  unknownDate:"Unknown date",
  futureDate:"Future date (check the clock)",
  justNow:"Just now",
  age:(value:number,unit:AgeUnit)=>value+" "+unit+" ago",
  lastScan:"Last scan: ",
  noTimestamp:"No timestamp available",
  cachedSuffix:" • Local cache, not refreshed",
  save:"Save scan",
  load:"Load cache",
  clear:"Clear cache",
  description:"The cache contains only file metadata and names, stored locally at your request. Run a new scan to refresh the folder.",
  stale:"Cached report: the disk has not been read again.",
  busy:"Processing cache…",
} satisfies Record<keyof typeof FR,string|((value:number,unit:AgeUnit)=>string)>);
export function nativeCacheLabels(locale:unknown){
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
