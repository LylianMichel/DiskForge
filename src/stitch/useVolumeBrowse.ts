import {useCallback,useRef,useState} from "react";
import {checkedOptions,checkedVolumeSelection,type VolumeBrowseApi,type VolumeOption,type VolumeSelection} from "./volumeBrowseApi";
/** Inventory metadata only on visit; no selection or scan on mount. */
export function useVolumeBrowse(api:VolumeBrowseApi|null){
  const [options,setOptions]=useState<VolumeOption[]|null>(null);
  const [selection,setSelection]=useState<VolumeSelection|null>(null);
  const [loading,setLoading]=useState(false),[busy,setBusy]=useState(false),[error,setError]=useState("");
  const lock=useRef(false),inventory=useRef(false);
  const refresh=useCallback(async()=>{
    if(!api||lock.current||inventory.current)return;
    inventory.current=true;setLoading(true);setError("");setOptions(null);
    try{setOptions(checkedOptions(await api.options()));}
    catch{setError("Inventaire des volumes indisponible.");}
    finally{inventory.current=false;setLoading(false);}
  },[api]);
  const select=async(id:string)=>{
    const option=options?.find(o=>o.id===id&&o.selectable);
    if(!api||!option||lock.current||inventory.current)return null;
    lock.current=true;setBusy(true);setError("");
    try{const answer=checkedVolumeSelection(await api.select(id),option.root);if(answer)setSelection(answer);return answer;}
    catch{setError("Volume indisponible, remplacé ou sélection refusée. Actualisez les lecteurs.");return null;}
    finally{lock.current=false;setBusy(false);}
  };
  const close=async()=>{
    if(!api||!selection||lock.current)return;
    lock.current=true;setBusy(true);setError("");
    try{await api.close(selection.root_id);setSelection(null);}
    catch{setError("Fermeture de la navigation refusée.");}
    finally{lock.current=false;setBusy(false);}
  };
  return {api,options,selection,loading,busy,error,refresh,select,close};
}
export type NativeVolumeBrowse=ReturnType<typeof useVolumeBrowse>;
