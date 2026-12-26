import { fileForgeLayoutApi, type FileForgeLayoutApi } from "./fileForgeSessionApi";
import { fileForgeResumeApi,NATIVE_RESUME_CANDIDATE,type FileForgeResumeApi } from "./fileForgeResumeApi";
import { invoke } from "@tauri-apps/api/core";
import {
  isEntryRef, validateListRequest, validateMetadata, validateBreadcrumb,
  type EntryRef, type FileDetailsCatalog, type ListPage, type DisplayMetadata, type BreadcrumbItem
} from "./fileForgeCatalog";
import type { FileFilters, FileSort } from "./nativeApi";

// These wire objects carry only report coordinates and opaque catalog references.
// No supplied path is a filesystem authority.
export type AnalysisOrigin =
  | { kind: "treemap"; scan_id: number; block_index: number }
  | { kind: "file_result"; scan_id: number; sort: FileSort; page: number; large_only:boolean; filters:FileFilters; row_index:number }
  | { kind: "duplicate"; scan_id:number; job_id:number; group_index:number; member_index:number };
export type LiveSelection = { root_id:string; initial_parent:EntryRef|null };
export interface FileForgeNativeApi extends FileDetailsCatalog {
  layout?:FileForgeLayoutApi;
  resume?:FileForgeResumeApi;
  choose(origin:AnalysisOrigin|null): Promise<LiveSelection|null>;
  close(rootId:string):Promise<void>;
}
export function checkSelection(value:unknown):LiveSelection {
  if(typeof value!=="object"||value===null||Array.isArray(value))throw new Error("Sélection FileForge incohérente.");
  const item=value as LiveSelection;
  if(Object.keys(item).length!==2||typeof item.root_id!=="string"||!/^root-[0-9]+$/.test(item.root_id)
    ||item.root_id.length>64||!(item.initial_parent===null||isEntryRef(item.initial_parent,item.root_id)))
    throw new Error("Sélection FileForge incohérente.");
  return item;
}
export const fileForgeNativeApi:FileForgeNativeApi={
  layout:fileForgeLayoutApi,
  ...(NATIVE_RESUME_CANDIDATE?{resume:fileForgeResumeApi}:{}),
  async choose(origin){const response=await invoke<unknown>("choose_fileforge_root",{origin});return response===null?null:checkSelection(response);},
  async list(request){validateListRequest(request);return invoke<ListPage>("fileforge_list",{request});},
  async inspect(entry){return validateMetadata(await invoke<DisplayMetadata>("fileforge_inspect",{entry}),entry);},
  async breadcrumb(root_id,parent){return validateBreadcrumb(await invoke<BreadcrumbItem[]>("fileforge_breadcrumb",{rootId:root_id,parent}),root_id,parent);},
  async close(rootId){await invoke("fileforge_close",{rootId});},
};
