import type {ReportRow} from "./reportsApi";
import type {ConflictReport} from "./localSyncConflictApi";
import {invoke,isTauri} from "@tauri-apps/api/core";
import type {NativeApi} from "./nativeApi";

const kinds=["source_only","destination_only","content_different","type_conflict","case_conflict"] as const;
export type DifferenceKind=typeof kinds[number];
export interface Difference {kind:DifferenceKind;source:string|null;destination:string|null}
export interface VersionSummary {revision:number;new_versions:number;unchanged:number;absent:number;history_count:number}
export interface LocalSyncPreview {
  source_entries:number;destination_entries:number;source_bytes:number;destination_bytes:number;
  equal:number;source_only:number;destination_only:number;different:number;conflicts:number;
  preview:Difference[];preview_truncated:boolean;history?:VersionSummary;
}
export interface WatchReport {status:"duration_limit"|"observation_limit"|"cancelled"|"unavailable";observations:number;notifications:number;last_version:VersionSummary|null}
export interface ScheduleReport {status:"observed"|"cancelled"|"expired_before_read"; revision:VersionSummary|null}
export interface LocalSyncPreviewApi {
  chooseAndScheduleLocalSync?(delaySeconds:number,rateMib:number):Promise<ScheduleReport|null>;
  setSyncSchedulePaused?(paused:boolean):Promise<void>;

  listSyncJournal?():Promise<ReportRow[]>;
  restoreSyncBackup?(id:number):Promise<ReportRow|null>;
  exportSyncJournal?(format:"json"|"csv"):Promise<string|null>;
  chooseLocalSyncPreview():Promise<LocalSyncPreview|null>;
  cancelLocalSyncPreview():Promise<void>;
  chooseAndRecordLocalSync?():Promise<LocalSyncPreview|null>;
  clearLocalSyncHistory?():Promise<boolean>;
  chooseAndWatchLocalSync?():Promise<WatchReport|null>;
  chooseAndInspectSyncConflicts?():Promise<ConflictReport|null>;
}
function integer(v:unknown,max:number):v is number {
  return typeof v==="number"&&Number.isSafeInteger(v)&&v>=0&&v<=max;
}
function checkedVersionSummary(value:unknown):VersionSummary {
  if(!value||typeof value!=="object")throw Error("Versions locales invalides.");
  const h=value as Record<string,unknown>;
  if(!integer(h.revision,1000000)||h.revision===0||!integer(h.new_versions,200000)||!integer(h.unchanged,200000)||!integer(h.absent,200000)||!integer(h.history_count,500000)||h.history_count<h.new_versions+h.unchanged)throw Error("Versions locales invalides.");
  return {revision:h.revision,new_versions:h.new_versions,unchanged:h.unchanged,absent:h.absent,history_count:h.history_count};
}
export function checkedScheduleReport(value:unknown):ScheduleReport|null {
  if(value===null)return null;
  if(!value||typeof value!=="object")throw Error("Résultat de planification invalide.");
  const r=value as Record<string,unknown>;
  if(!["observed","cancelled","expired_before_read"].includes(String(r.status)))throw Error("Résultat de planification invalide.");
  const revision=r.revision===null?null:checkedVersionSummary(r.revision);
  if((r.status==="observed")!==(revision!==null))throw Error("Résultat de planification incohérent.");
  return {status:r.status as ScheduleReport["status"],revision};
}
export function checkedWatchReport(value:unknown):WatchReport|null {
  if(value===null)return null;
  if(!value||typeof value!=="object")throw Error("Rapport de surveillance invalide.");
  const w=value as Record<string,unknown>;
  if(!["duration_limit","observation_limit","cancelled","unavailable"].includes(String(w.status))||!integer(w.observations,4)||!integer(w.notifications,2**32-1))throw Error("Rapport de surveillance invalide.");
  const last=w.last_version===null?null:checkedVersionSummary(w.last_version);
  if((w.observations===0)!==(last===null)||w.status==="observation_limit"&&w.observations!==4)throw Error("Rapport de surveillance incohérent.");
  return {status:w.status as WatchReport["status"],observations:w.observations,notifications:w.notifications,last_version:last};
}
function relative(v:unknown):v is string {
  return typeof v==="string"&&v.length>0&&v.length<=4096&&v.split("/").every(p=>
    p.length>0&&p.length<=255&&p!=="."&&p!==".."&&!p.startsWith(" ")&&!/[ .]$/.test(p)&&
    /^[\x20-\x7e]+$/.test(p)&&!/[<>:"\\|?*~]/.test(p)&&
    !/^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(p.split(".")[0].trimEnd()));
}
export function checkedLocalSyncPreview(value:unknown):LocalSyncPreview|null {
  if(value===null)return null;
  const fail=()=>{throw new Error("Aperçu natif invalide ; aucun résultat confirmé.");};
  if(!value||typeof value!=="object")return fail();
  const r=value as Record<string,unknown>;
  const fields=["source_entries","destination_entries","equal","source_only","destination_only","different","conflicts"] as const;
  if(!fields.every(key=>integer(r[key],100000))||!integer(r.source_bytes,256*1024**3)||!integer(r.destination_bytes,256*1024**3))return fail();
  const counts=Object.fromEntries(fields.map(key=>[key,r[key]])) as Record<typeof fields[number],number>;
  if(counts.source_entries!==counts.equal+counts.source_only+counts.different+counts.conflicts||
     counts.destination_entries!==counts.equal+counts.destination_only+counts.different+counts.conflicts)return fail();
  const total=counts.source_only+counts.destination_only+counts.different+counts.conflicts;
  if(!Array.isArray(r.preview)||r.preview.length!==Math.min(total,100)||r.preview_truncated!==(total>100))return fail();
  const seen=new Set<string>(), tally={source_only:0,destination_only:0,content_different:0,type_conflict:0,case_conflict:0};
  const preview:Difference[]=[];
  for(const item of r.preview){
    if(!item||typeof item!=="object"||!kinds.includes(item.kind))return fail();
    const d=item as Difference;
    if(d.kind==="source_only"){
      if(!relative(d.source)||d.destination!==null)return fail();
    }else if(d.kind==="destination_only"){
      if(d.source!==null||!relative(d.destination))return fail();
    }else{
      if(!relative(d.source)||!relative(d.destination)||d.source.toLowerCase()!==d.destination.toLowerCase())return fail();
      if((d.kind==="case_conflict")!==(d.source!==d.destination))return fail();
    }
    const key=(d.source??d.destination)!.toLowerCase();
    if(seen.has(key))return fail();
    seen.add(key);tally[d.kind]++;preview.push({kind:d.kind,source:d.source,destination:d.destination});
  }
  if(tally.source_only>counts.source_only||tally.destination_only>counts.destination_only||
     tally.content_different>counts.different||tally.type_conflict+tally.case_conflict>counts.conflicts)return fail();
  let history:VersionSummary|undefined;
  if(r.history!==undefined && r.history!==null){
    history=checkedVersionSummary(r.history);
    if(history.new_versions+history.unchanged!==counts.source_entries+counts.destination_entries)return fail();
  }
  return {...counts,source_bytes:r.source_bytes,destination_bytes:r.destination_bytes,preview,preview_truncated:total>100,history};
}
const native:LocalSyncPreviewApi={
  chooseAndScheduleLocalSync:(delaySeconds,rateMib)=>invoke("choose_and_schedule_local_sync",{delaySeconds,rateMib}),
  setSyncSchedulePaused:paused=>invoke("set_sync_schedule_paused",{paused}),
  listSyncJournal:()=>invoke("list_sync_journal"),
  restoreSyncBackup:id=>invoke("restore_sync_backup",{id}),
  exportSyncJournal:format=>invoke("export_sync_journal",{format}),
  chooseLocalSyncPreview:()=>invoke("choose_and_preview_local_sync"),
  chooseAndRecordLocalSync:()=>invoke("choose_and_record_local_sync"),
  clearLocalSyncHistory:()=>invoke("clear_local_sync_history"),
  chooseAndWatchLocalSync:()=>invoke("choose_and_watch_local_sync"),
  chooseAndInspectSyncConflicts:()=>invoke("choose_and_inspect_sync_conflicts"),
  // Existing shared read-only comparison permit; no arbitrary job IDs.
  cancelLocalSyncPreview:()=>invoke("cancel_directory_comparison"),
};
export function localSyncPreviewApiFor(adapter:NativeApi|null):LocalSyncPreviewApi|null {
  if(!adapter)return null;
  const injected=adapter as NativeApi&Partial<LocalSyncPreviewApi>;
  return typeof injected.chooseLocalSyncPreview==="function"&&typeof injected.cancelLocalSyncPreview==="function"?injected as LocalSyncPreviewApi:isTauri()?native:null;
}
