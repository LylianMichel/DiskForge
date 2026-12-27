import { invoke } from "@tauri-apps/api/core";
import type { FileFilters, FilePage, FileSort } from "./nativeApi";

export type SearchScope={root_id:string;scan_id:number;revision:number};
export type SearchQuery={scope:SearchScope;sort:FileSort;page:number;filters:FileFilters};
export type SearchPage={scope:SearchScope;page:FilePage};
export type DirectoryChoice={index:number;display_path:string;excluded:boolean};
export type DirectoryChoices={scope:SearchScope;page:number;page_size:number;total:number;items:DirectoryChoice[]};
export interface FileForgeSearchApi{
  enable(rootId:string,scanId:number):Promise<SearchScope>;
  query(request:SearchQuery,jobId:number):Promise<SearchPage>;
  cancel(scope:SearchScope,jobId:number):Promise<void>;
  directories(scope:SearchScope,page:number):Promise<DirectoryChoices>;
  setExclusion(scope:SearchScope,directoryIndex:number,excluded:boolean):Promise<SearchScope>;
  clear(scope:SearchScope):Promise<void>;
}
export const fileForgeSearchApi:FileForgeSearchApi={
  enable:(rootId,scanId)=>invoke("fileforge_search_enable",{rootId,scanId}),
  query:(request,jobId)=>invoke("fileforge_search_query",{request,jobId}),
  cancel:(scope,jobId)=>invoke("fileforge_search_cancel",{scope,jobId}),
  directories:(scope,page)=>invoke("fileforge_search_directories",{scope,page}),
  setExclusion:(scope,directoryIndex,excluded)=>invoke("fileforge_search_set_exclusion",{scope,directoryIndex,excluded}),
  clear:scope=>invoke("fileforge_search_clear",{scope}),
};
const uint=(value:unknown):value is number=>typeof value==="number"&&Number.isSafeInteger(value)&&value>=0;
const exact=(value:unknown,keys:string[]):value is Record<string,unknown>=>typeof value==="object"&&value!==null&&!Array.isArray(value)&&Object.keys(value).length===keys.length&&keys.every(key=>Object.prototype.hasOwnProperty.call(value,key));
const display=(value:unknown):value is string=>typeof value==="string"&&value.length>0&&value.length<=32768&&!/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/u.test(value);
export function validScope(value:unknown,rootId:string,scanId:number):value is SearchScope{
  return exact(value,["root_id","scan_id","revision"])&&value.root_id===rootId&&/^root-[0-9]+$/.test(rootId)&&value.scan_id===scanId&&uint(scanId)&&uint(value.revision)&&value.revision>0;
}
export function sameScope(value:unknown,expected:SearchScope):value is SearchScope{
  return validScope(value,expected.root_id,expected.scan_id)&&value.revision===expected.revision;
}
// Native file queries use skip/take. Directory queries also reject offsets past the end.
function validPageLength(page:number,limit:number,total:number,count:number,allowPastEnd:boolean):boolean{
  if(!uint(page)||!uint(total))return false;
  const offset=page*limit;
  return Number.isSafeInteger(offset)&&(allowPastEnd||offset<=total)
    &&count===Math.min(limit,Math.max(0,total-offset));
}
export function checkSearchPage(value:SearchPage,expected:SearchScope,pageNumber:number):SearchPage{
  const page=value?.page;
  if(!sameScope(value?.scope,expected)||!page||page.scan_id!==expected.scan_id||page.page!==pageNumber||page.page_size!==100||!Array.isArray(page.files)
    ||!validPageLength(pageNumber,100,page.total,page.files.length,true)||page.files.some(f=>!exact(f,["path","size","mtime"])||!display(f.path)||!(f.size===null||uint(f.size))||!(f.mtime===null||Number.isSafeInteger(f.mtime))))throw Error("Résultat incohérent.");
  return value;
}
export function checkDirectories(value:DirectoryChoices,expected:SearchScope,pageNumber:number):DirectoryChoices{
  if(!sameScope(value?.scope,expected)||value.page!==pageNumber||value.page_size!==50||!Array.isArray(value.items)
    ||!validPageLength(pageNumber,50,value.total,value.items.length,false)||value.items.some(item=>!exact(item,["index","display_path","excluded"])||!uint(item.index)||!display(item.display_path)||typeof item.excluded!=="boolean")
    ||new Set(value.items.map(i=>i.index)).size!==value.items.length)throw Error("Page de dossiers incohérente.");
  return value;
}
