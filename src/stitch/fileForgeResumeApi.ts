import { invoke } from "@tauri-apps/api/core";
import { isEntryRef, type EntryRef } from "./fileForgeCatalog";
import { checkLayout, type FileForgeLayout } from "./fileForgeSessionApi";

// Candidate adapter remains OFF until a dedicated native Windows recipe is
// approved. The backend has its own independent constant-false guard.
export const NATIVE_RESUME_CANDIDATE=false;
export const MAX_SESSION_HISTORY=64;
export const MAX_SESSION_FAVORITES=64;

export type FileForgePaneSession={history:(EntryRef|null)[];cursor:number;favorites:EntryRef[]};
export type FileForgeResumeInput={root_id:string;layout:FileForgeLayout;tabs:FileForgePaneSession[];right:FileForgePaneSession|null};
export type FileForgeResumeResult={
  root_id:string;layout:FileForgeLayout;tabs:(EntryRef|null)[];right:EntryRef|null;
  tab_sessions:FileForgePaneSession[];right_session:FileForgePaneSession|null;
};
export interface FileForgeResumeApi {
  save(request:FileForgeResumeInput):Promise<boolean>;
  choose():Promise<FileForgeResumeResult|null>;
}
const invalid=()=>new Error("Session FileForge incohérente.");
function record(value:unknown,keys:string[]):Record<string,unknown>{
  if(typeof value!=="object"||value===null||Array.isArray(value))throw invalid();
  const prototype=Object.getPrototypeOf(value);
  const fields=Object.getOwnPropertyDescriptors(value);
  if((prototype!==Object.prototype&&prototype!==null)||Reflect.ownKeys(fields).length!==keys.length||
    !keys.every(key=>Object.prototype.hasOwnProperty.call(fields,key)&&"value" in fields[key]&&fields[key].enumerable))throw invalid();
  return value as Record<string,unknown>;
}
function rootId(value:unknown):string{
  if(typeof value!=="string"||value.length>64||!/^root-[0-9]+$/.test(value))throw invalid();
  return value;
}
function checkedRef(value:unknown,root:string):EntryRef{
  if(!isEntryRef(value,root))throw invalid();
  return {root_id:value.root_id,id:value.id};
}
function locationRef(value:unknown,root:string):EntryRef|null{
  return value===null?null:checkedRef(value,root);
}
export function checkPaneSession(value:unknown,root:string):FileForgePaneSession{
  const item=record(value,["history","cursor","favorites"]);
  if(!Array.isArray(item.history)||item.history.length<1||item.history.length>MAX_SESSION_HISTORY||
    !Array.isArray(item.favorites)||item.favorites.length>MAX_SESSION_FAVORITES||
    typeof item.cursor!=="number"||!Number.isSafeInteger(item.cursor)||item.cursor<0||item.cursor>=item.history.length)throw invalid();
  const history=Array.from(item.history,entry=>locationRef(entry,root));
  const favorites=Array.from(item.favorites,entry=>checkedRef(entry,root));
  if(new Set(favorites.map(entry=>entry.id)).size!==favorites.length)throw invalid();
  return {history,cursor:item.cursor,favorites};
}
function workspace(value:unknown,root:string,layout:FileForgeLayout,right:unknown){
  if(!Array.isArray(value)||value.length!==layout.tabs.length)throw invalid();
  const tabs=Array.from(value,pane=>checkPaneSession(pane,root));
  const rightPane=right===null?null:checkPaneSession(right,root);
  if((rightPane===null)!==(layout.right_mode===null))throw invalid();
  return {tabs,right:rightPane};
}
export function checkResumeInput(value:unknown):FileForgeResumeInput{
  const item=record(value,["root_id","layout","tabs","right"]);
  const root=rootId(item.root_id),layout=checkLayout(item.layout);
  return {root_id:root,layout,...workspace(item.tabs,root,layout,item.right)};
}
const sameLocation=(left:EntryRef|null,right:EntryRef|null)=>left===null?right===null:right!==null&&left.root_id===right.root_id&&left.id===right.id;
// The native result is all-or-nothing. Refuse mismatched current entries,
// old generations and surplus fields, rather than fall back to a root.
export function checkResumeResult(value:unknown):FileForgeResumeResult{
  const item=record(value,["root_id","layout","tabs","right","tab_sessions","right_session"]);
  const root=rootId(item.root_id),layout=checkLayout(item.layout);
  const panes=workspace(item.tab_sessions,root,layout,item.right_session);
  if(!Array.isArray(item.tabs)||item.tabs.length!==panes.tabs.length)throw invalid();
  const tabs=Array.from(item.tabs,entry=>locationRef(entry,root));
  const right=locationRef(item.right,root);
  if(!tabs.every((entry,index)=>sameLocation(entry,panes.tabs[index].history[panes.tabs[index].cursor]))||
    !sameLocation(right,panes.right===null?null:panes.right.history[panes.right.cursor]))throw invalid();
  return {root_id:root,layout,tabs,right,tab_sessions:panes.tabs,right_session:panes.right};
}
// Common strict wire adapter. The product binds only its guarded IPC; the
// isolated fixture executable supplies its own transport, never an app path.
export function bindFileForgeResumeApi(transport:{
  save(request:FileForgeResumeInput):Promise<unknown>;
  choose():Promise<unknown>;
}):FileForgeResumeApi{
  return {
    async save(request){
      const value=await transport.save(checkResumeInput(request));
      if(typeof value!=="boolean")throw invalid();
      return value;
    },
    async choose(){
      const value=await transport.choose();
      return value===null?null:checkResumeResult(value);
    },
  };
}
export const fileForgeResumeApi=bindFileForgeResumeApi({
  save:request=>invoke<unknown>("fileforge_resume_save",{request}),
  choose:()=>invoke<unknown>("fileforge_resume_choose"),
});
