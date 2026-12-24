/** Pure fixture projection: no permission and no effect. */
export type Origin="fixture"|"live_observation"|"cached"|"partial"|"unknown";
export type EntryKind="file"|"directory"|"symlink"|"unknown";
export type EntryRef={root_id:string;id:string};
export type MenuInput={entry:EntryRef|null;kind:EntryKind;origin:Origin;revision:number;currentRevision:number};
export type ActionId="inspect"|"preview"|"open"|"copy"|"rename"|"move"|"trash";
export type Action={id:ActionId;label:string;enabled:boolean;reason:string|null};
const labels:Record<ActionId,string>={inspect:"Afficher les informations",preview:"Aperçu",open:"Ouvrir avec l'application",copy:"Copier",rename:"Renommer",move:"Déplacer",trash:"Mettre à la corbeille"};
const ids:ActionId[]=["inspect","preview","open","copy","rename","move","trash"];
const validId=(x:unknown):x is string=>typeof x==="string"&&x.length>=1&&x.length<=64&&!/[^A-Za-z0-9_-]/.test(x);
export function menuActions(input:MenuInput):Action[]{
 const selected=input.entry!==null&&validId(input.entry.root_id)&&validId(input.entry.id);
 const current=Number.isSafeInteger(input.revision)&&input.revision>=0&&input.revision===input.currentRevision;
 return ids.map(id=>{let reason:string|null="Fonction native désactivée.";
 if(!selected)reason="Sélection absente ou invalide.";else if(!current)reason="Observation périmée.";
 else if(id==="inspect"&&input.origin==="fixture")reason=null;
 else if(id==="preview"&&input.origin==="fixture"&&input.kind==="file")reason=null;
 else if(input.origin!=="fixture")reason="Observation sans autorité d'accès.";
 else if(id==="preview")reason="Type d'objet non prévisualisable.";else if(id==="trash")reason="Corbeille native non validée.";
 return {id,label:labels[id],enabled:reason===null,reason};});
}
export function menuFocus(actions:readonly Action[],current:ActionId|null,key:"ArrowDown"|"ArrowUp"|"Home"|"End"|"Escape"):ActionId|null{
 const enabled=actions.filter(a=>a.enabled).map(a=>a.id);if(!enabled.length||key==="Escape")return null;
 if(key==="Home")return enabled[0];if(key==="End")return enabled[enabled.length-1];
 const index=current===null?-1:enabled.indexOf(current);if(index<0)return key==="ArrowDown"?enabled[0]:enabled[enabled.length-1];
 return enabled[(index+(key==="ArrowDown"?1:-1)+enabled.length)%enabled.length];
}
