import {invoke} from "@tauri-apps/api/core";
import {validateListRequest,validateMetadata,validateBreadcrumb,type FileDetailsCatalog,type ListPage,type DisplayMetadata,type BreadcrumbItem} from "./fileForgeCatalog";
import type {ScanStart} from "./nativeApi";
export const volumeUnavailableMessages = {
  invalid_root:"Lecteur non pris en charge",
  not_local:"Lecteur local non confirmé",
  mount_guid:"Identité de montage indisponible",
  root_open:"Racine inaccessible",
  final_guid:"Identité du volume par handle non confirmée",
  root_info:"Métadonnées de racine indisponibles",
  filesystem_info:"Système de fichiers par handle non confirmé",
  unsupported_format:"Format NTFS local requis",
  root_attributes:"Attributs de racine non autorisés",
  root_identity:"Identité de racine indisponible",
  volume_changed:"Le lecteur a changé",
} as const;
export type VolumeUnavailableReason=keyof typeof volumeUnavailableMessages;
export interface VolumeOption {id:string;root:string;name:string;filesystem:string|null;removable:boolean|null;selectable:boolean;unavailable_reason:VolumeUnavailableReason|null}
export interface VolumeSelection {root_id:string;root:string;scan:ScanStart;profile_included:boolean}
export interface VolumeBrowseApi extends FileDetailsCatalog {
  options():Promise<VolumeOption[]>;
  select(id:string):Promise<VolumeSelection|null>;
  close(rootId:string):Promise<void>;
}
export function isVolumeRoot(value:unknown):value is string {
  return typeof value==="string"&&/^[A-Z]:\\$/.test(value);
}
export function checkedOptions(value:unknown):VolumeOption[]{
  if(!Array.isArray(value)||value.length>26)throw Error("Inventaire de volumes incohérent.");
  const ids=new Set<string>(),roots=new Set<string>();
  return value.map(v=>{
    if(!v||typeof v!=="object"||Object.keys(v).length!==7||typeof v.id!=="string"||!/^volume-[0-9]+-[0-9]+$/.test(v.id)||v.id.length>64||ids.has(v.id)||!isVolumeRoot(v.root)||roots.has(v.root)||typeof v.name!=="string"||v.name.length>261||
      !(v.filesystem===null||typeof v.filesystem==="string"&&v.filesystem.length<=261)||
      !(v.removable===null||typeof v.removable==="boolean")||typeof v.selectable!=="boolean"||
      (v.selectable?(v.filesystem!=="NTFS"||v.unavailable_reason!==null):(typeof v.unavailable_reason!=="string"||!Object.prototype.hasOwnProperty.call(volumeUnavailableMessages,v.unavailable_reason))))throw Error("Inventaire de volumes incohérent.");
    ids.add(v.id);roots.add(v.root);
    return {id:v.id,root:v.root,name:v.name,filesystem:v.filesystem,removable:v.removable,selectable:v.selectable,unavailable_reason:v.unavailable_reason};
  });
}
export function checkedVolumeSelection(value:unknown,expectedRoot:string):VolumeSelection|null{
  if(value===null)return null;
  if(!value||typeof value!=="object")throw Error("Sélection de volume incohérente.");
  const v=value as VolumeSelection;
  if(Object.keys(v).length!==4||typeof v.root_id!=="string"||!/^root-[0-9]+$/.test(v.root_id)||v.root_id.length>64||v.root!==expectedRoot||!isVolumeRoot(v.root)||typeof v.profile_included!=="boolean"||!v.scan||Object.keys(v.scan).length!==2||!Number.isSafeInteger(v.scan.scan_id)||v.scan.scan_id<=0||v.scan.root!==expectedRoot)throw Error("Sélection de volume incohérente.");
  return v;
}
export const volumeBrowseApi:VolumeBrowseApi={
  options:()=>invoke("fileforge_volume_options"),
  select:volumeId=>invoke("fileforge_select_volume",{volumeId}),
  async list(request){validateListRequest(request);return invoke<ListPage>("fileforge_volume_list",{request});},
  async inspect(entry){return validateMetadata(await invoke<DisplayMetadata>("fileforge_volume_inspect",{entry}),entry);},
  async breadcrumb(root_id,parent){return validateBreadcrumb(await invoke<BreadcrumbItem[]>("fileforge_volume_breadcrumb",{rootId:root_id,parent}),root_id,parent);},
  close:rootId=>invoke("fileforge_volume_close",{rootId}),
};
