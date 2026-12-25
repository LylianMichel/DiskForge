import { invoke } from "@tauri-apps/api/core";
import type { EntryRef } from "./fileForgeCatalog";

export type NativeEditRequest=
  | {kind:"create_directory";root_id:string;parent:EntryRef|null;name:string}
  | {kind:"rename";root_id:string;entry:EntryRef;name:string};
export type InvalidatedAnalysis={scan_id:number|null;duplicate_job_id:number|null};
export type NativeEditResult={root_id:string;status:"cancelled"|"applied"|"uncertain";selection_revoked:boolean;invalidated_analysis:InvalidatedAnalysis;message:string};
export interface FileForgeEditApi{edit(request:NativeEditRequest):Promise<NativeEditResult>}
export const fileForgeEditApi:FileForgeEditApi={edit:request=>invoke("fileforge_edit_native",{request})};
const validId=(id:unknown):id is number|null=>id===null||(typeof id==="number"&&Number.isSafeInteger(id)&&id>0);
export function checkedEditResult(value:NativeEditResult,rootId:string):NativeEditResult{
  if(!value||value.root_id!==rootId||!["cancelled","applied","uncertain"].includes(value.status)
    ||value.selection_revoked!==(value.status!=="cancelled")||typeof value.message!=="string"||value.message.length>256
    ||!value.invalidated_analysis||!validId(value.invalidated_analysis.scan_id)||!validId(value.invalidated_analysis.duplicate_job_id)
    ||(value.status==="cancelled"&&(value.invalidated_analysis.scan_id!==null||value.invalidated_analysis.duplicate_job_id!==null)))throw Error("Résultat non confirmé.");
  return value;
}
