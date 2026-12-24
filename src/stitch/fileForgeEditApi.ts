import { invoke } from "@tauri-apps/api/core";
import type { EntryRef } from "./fileForgeCatalog";

export type NativeEditRequest=
  | {kind:"create_directory";root_id:string;parent:EntryRef|null;name:string}
  | {kind:"rename";root_id:string;entry:EntryRef;name:string}
  | {kind:"move_file";root_id:string;entry:EntryRef;destination_parent:EntryRef|null;name:string};
export type NativeEditResult={root_id:string;status:"cancelled"|"applied"|"uncertain";selection_revoked:boolean;message:string};
export interface FileForgeEditApi{edit(request:NativeEditRequest):Promise<NativeEditResult>}
export const fileForgeEditApi:FileForgeEditApi={edit:request=>invoke("fileforge_edit_native",{request})};
export function checkedEditResult(value:NativeEditResult,rootId:string):NativeEditResult{
  if(!value||value.root_id!==rootId||!["cancelled","applied","uncertain"].includes(value.status)
    ||value.selection_revoked!==(value.status!=="cancelled")||typeof value.message!=="string"||value.message.length>256)throw Error("Résultat non confirmé.");
  return value;
}
