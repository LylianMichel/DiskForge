import { checkedEditResult, type FileForgeEditApi, type NativeEditRequest } from "./fileForgeEditApi";
import { useRef, useState } from "react";
import { checkSelection, type AnalysisOrigin, type FileForgeNativeApi, type LiveSelection } from "./fileForgeNativeApi";

// Mounted alongside existing scan state, not the route. Switching views does
// not select or expand a root. Only a trusted backend picker can do that.
export function useFileForge(api:FileForgeNativeApi|null,editApi:FileForgeEditApi|null=null){
  const [selection,setSelection]=useState<LiveSelection|null>(null);
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const [operationMessage,setOperationMessage]=useState("");
  const lock=useRef(false);
  const choose=async(origin:AnalysisOrigin|null=null)=>{
    if(!api||lock.current)return false;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=await api.choose(origin);
      if(answer===null)return false;
      const next=checkSelection(answer);
      setSelection(next);
      if(origin!==null)window.location.hash="#/explorateur";
      return true;
    }catch{
      setError(origin?"Sélection refusée. Choisissez à nouveau exactement la racine du scan complet et actuel.":"Dossier FileForge refusé ou indisponible.");
      return false;
    }finally{lock.current=false;setBusy(false);}
  };
  const close=async()=>{
    if(!api||!selection||lock.current)return;
    lock.current=true;setBusy(true);setError("");
    try{await api.close(selection.root_id);setSelection(null);}
    catch{setError("La sélection n’a pas pu être fermée.");}
    finally{lock.current=false;setBusy(false);}
  };
  const performEdit=async(request:NativeEditRequest)=>{
    if(!editApi||!selection||selection.root_id!==request.root_id||lock.current)return;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=checkedEditResult(await editApi.edit(request),request.root_id);
      setOperationMessage(answer.message);
      if(answer.selection_revoked)setSelection(current=>current?.root_id===request.root_id?null:current);
    }catch{
      // Native rejection may be before effect, or the renderer may have lost
      // the result after publication. Do not retain apparently valid entries.
      setSelection(current=>current?.root_id===request.root_id?null:current);
      setError("Action refusée ou non confirmée. Choisissez à nouveau la racine et vérifiez les noms.");
    }finally{lock.current=false;setBusy(false);}
  };
  return {api,editApi,selection,busy,error,operationMessage,choose,close,performEdit};
}
export type NativeFileForge=ReturnType<typeof useFileForge>;
