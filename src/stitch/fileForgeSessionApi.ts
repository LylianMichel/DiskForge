import { invoke } from "@tauri-apps/api/core";
import type { FileForgeViewMode } from "./fileforge/FileForgePresentation";

// Strictly presentation metadata. No field identifying a directory, file,
// generation, permission or operation is accepted or stored.
export type FileForgeLayout = {
  version: 1;
  tabs: FileForgeViewMode[];
  active: number;
  right_mode: FileForgeViewMode|null;
};
export interface FileForgeLayoutApi {
  load():Promise<FileForgeLayout|null>;
  save(layout:FileForgeLayout):Promise<void>;
  clear():Promise<void>;
}
export const MAX_LAYOUT_TABS=8;
function isMode(value:unknown):value is FileForgeViewMode{
  return value==="list"||value==="grid";
}
export function checkLayout(value:unknown):FileForgeLayout{
  if(typeof value!=="object"||value===null||Array.isArray(value))throw new Error("Disposition incohérente.");
  const item=value as Record<string,unknown>;
  if(Object.keys(item).length!==4||!Object.prototype.hasOwnProperty.call(item,"version")||!Object.prototype.hasOwnProperty.call(item,"tabs")||
    !Object.prototype.hasOwnProperty.call(item,"active")||!Object.prototype.hasOwnProperty.call(item,"right_mode")||item.version!==1||
    !Array.isArray(item.tabs)||item.tabs.length<1||item.tabs.length>MAX_LAYOUT_TABS||
    !Array.from(item.tabs).every(isMode)||typeof item.active!=="number"||
    !Number.isSafeInteger(item.active)||item.active<0||item.active>=item.tabs.length||
    !(item.right_mode===null||isMode(item.right_mode)))throw new Error("Disposition incohérente.");
  return {version:1,tabs:[...item.tabs],active:item.active,right_mode:item.right_mode};
}
export const fileForgeLayoutApi:FileForgeLayoutApi={
  async load(){
    const value=await invoke<unknown>("fileforge_layout_load");
    return value===null?null:checkLayout(value);
  },
  async save(layout){await invoke("fileforge_layout_save",{layout:checkLayout(layout)});},
  async clear(){await invoke("fileforge_layout_clear");},
};
