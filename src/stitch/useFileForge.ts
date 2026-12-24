import { checkLayout, type FileForgeLayout } from "./fileForgeSessionApi";
import { checkedEditResult, type FileForgeEditApi, type NativeEditRequest } from "./fileForgeEditApi";
import { useRef, useState } from "react";
import { checkSelection, type AnalysisOrigin, type FileForgeNativeApi, type LiveSelection } from "./fileForgeNativeApi";

// Mounted alongside existing scan state, not the route. Switching views does
// not select or expand a root. Only a trusted backend picker can do that.
export function useFileForge(api:FileForgeNativeApi|null,editApi:FileForgeEditApi|null=null){
  const [selection,setSelection]=useState<LiveSelection|null>(null);
  const [restoredLayout,setRestoredLayout]=useState<{root_id:string;layout:FileForgeLayout}|null>(null);
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const [operationMessage,setOperationMessage]=useState("");
  const lock=useRef(false);
  const chooseInternal=async(origin:AnalysisOrigin|null,layout:FileForgeLayout|null)=>{
    if(!api||lock.current||(layout!==null&&(selection!==null||origin!==null)))return false;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=await api.choose(origin);
      if(answer===null)return false;
      const next=checkSelection(answer);
      // A loaded layout is applied only to the independently selected fresh
      // root; it cannot suggest a path, root id or parent to the native picker.
      if(layout!==null&&next.initial_parent!==null){
        await api.close(next.root_id);
        throw new Error("La disposition nécessite une nouvelle sélection racine.");
      }
      setSelection(next);
      setRestoredLayout(layout===null?null:{root_id:next.root_id,layout});
      if(origin!==null)window.location.hash="#/explorateur";
      return true;
    }catch{
      setError(origin?"Sélection refusée. Choisissez à nouveau exactement la racine du scan complet et actuel.":"Dossier FileForge refusé ou indisponible.");
      return false;
    }finally{lock.current=false;setBusy(false);}
  };
  const choose=(origin:AnalysisOrigin|null=null)=>chooseInternal(origin,null);
  const chooseRestoredLayout=async(value:FileForgeLayout)=>{
    try{return await chooseInternal(null,checkLayout(value));}
    catch{return false;}
  };
  const close=async()=>{
    if(!api||!selection||lock.current)return;
    lock.current=true;setBusy(true);setError("");
    try{await api.close(selection.root_id);setSelection(null);setRestoredLayout(null);}
    catch{setError("La sélection n’a pas pu être fermée.");}
    finally{lock.current=false;setBusy(false);}
  };
  const performEdit=async(request:NativeEditRequest)=>{
    if(!editApi||!selection||selection.root_id!==request.root_id||lock.current)return;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=checkedEditResult(await editApi.edit(request),request.root_id);
      setOperationMessage(answer.message);
      if(answer.selection_revoked){setSelection(current=>current?.root_id===request.root_id?null:current);setRestoredLayout(null);}
    }catch{
      // Native rejection may be before effect, or the renderer may have lost
      // the result after publication. Do not retain apparently valid entries.
      setSelection(current=>current?.root_id===request.root_id?null:current);setRestoredLayout(null);
      setError("Action refusée ou non confirmée. Choisissez à nouveau la racine et vérifiez les noms.");
    }finally{lock.current=false;setBusy(false);}
  };
  return {api,editApi,selection,busy,error,operationMessage,restoredLayout,choose,chooseRestoredLayout,close,performEdit};
}
export type NativeFileForge=ReturnType<typeof useFileForge>;
