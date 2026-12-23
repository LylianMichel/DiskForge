import {invoke,isTauri} from "@tauri-apps/api/core";
import type {NativeApi} from "./nativeApi";

export interface DirectoryComparisonReport {
  entry_count:number;
  file_count:number;
  total_bytes:number;
}
export interface DirectoryComparisonApi {
  chooseDirectoryComparison():Promise<DirectoryComparisonReport|null>;
  cancelDirectoryComparison():Promise<void>;
}

function boundedInteger(value:unknown,max:number):value is number {
  return typeof value==="number"&&Number.isSafeInteger(value)&&value>=0&&value<=max;
}

// A malformed IPC payload must never produce a positive verification panel.
export function checkedDirectoryComparisonReport(value:unknown):DirectoryComparisonReport|null {
  if(value===null)return null;
  if(value&&typeof value==="object"){
    const row=value as Record<string,unknown>;
    if(boundedInteger(row.entry_count,250000)&&boundedInteger(row.file_count,row.entry_count)
      &&boundedInteger(row.total_bytes,512*1024*1024*1024)
      &&(row.file_count>0||row.total_bytes===0)){
      return {entry_count:row.entry_count,file_count:row.file_count,total_bytes:row.total_bytes};
    }
  }
  throw new Error("Réponse native invalide ; aucun résultat confirmé.");
}

const native:DirectoryComparisonApi={
  // No paths or renderer-provided limits: dialogs live in Rust.
  chooseDirectoryComparison:()=>invoke("choose_and_compare_directories"),
  cancelDirectoryComparison:()=>invoke("cancel_directory_comparison"),
};

export function directoryComparisonApiFor(adapter:NativeApi|null):DirectoryComparisonApi|null {
  if(!adapter)return null;
  const injected=adapter as NativeApi & Partial<DirectoryComparisonApi>;
  if(typeof injected.chooseDirectoryComparison==="function"
    &&typeof injected.cancelDirectoryComparison==="function")return injected as DirectoryComparisonApi;
  return isTauri()?native:null;
}
