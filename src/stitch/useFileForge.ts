import { checkLayout, type FileForgeLayout } from "./fileForgeSessionApi";
import { checkResumeInput,checkResumeResult,type FileForgeResumeInput,type FileForgeResumeResult } from "./fileForgeResumeApi";
import { checkedEditResult, type FileForgeEditApi, type NativeEditRequest, type NativeEditResult } from "./fileForgeEditApi";
import { useRef, useState, useLayoutEffect, useMemo } from "react";
import { checkSelection, type AnalysisOrigin, type FileForgeNativeApi, type LiveSelection } from "./fileForgeNativeApi";

// Mounted alongside existing scan state, not the route. Switching views does
// not select or expand a root. Only a trusted backend picker can do that.
export function useFileForge(api:FileForgeNativeApi|null,editApi:FileForgeEditApi|null=null,onMutation?: (result:NativeEditResult|null)=>Promise<void>|void,hostToken?:object){
  const [selection,setSelection]=useState<LiveSelection|null>(null);
  const [restoredLayout,setRestoredLayout]=useState<{root_id:string;layout:FileForgeLayout}|null>(null);
  const [restoredWorkspace,setRestoredWorkspace]=useState<FileForgeResumeResult|null>(null);
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const [operationMessage,setOperationMessage]=useState("");
  const lock=useRef(false);
  const mounted=useRef(false);
  useLayoutEffect(()=>{
    mounted.current=true;
    return()=>{mounted.current=false;};
  },[]);
  const adapterToken=useMemo(()=>({}),[api,editApi,hostToken]);
  const committed=useRef(adapterToken);
  const currentAdapter=()=>committed.current===adapterToken;
  useLayoutEffect(()=>{
    if(currentAdapter())return;
    committed.current=adapterToken;setSelection(null);setRestoredLayout(null);setRestoredWorkspace(null);
    setError(selection!==null||lock.current?"Moteur remplacé. Choisissez à nouveau la racine FileForge.":"");setOperationMessage("");
    // Do not release an in-flight edit/picker lock until its own result arrives.
  },[adapterToken]);
  const chooseInternal=async(origin:AnalysisOrigin|null,layout:FileForgeLayout|null)=>{
    if(!api||!mounted.current||!currentAdapter()||lock.current||(layout!==null&&(selection!==null||origin!==null)))return false;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=await api.choose(origin);
      if(answer===null)return false;
      const next=checkSelection(answer);
      if(!mounted.current||!currentAdapter()){
        await api.close(next.root_id).catch(()=>{});
        return false;
      }
      // A loaded layout is applied only to the independently selected fresh
      // root; it cannot suggest a path, root id or parent to the native picker.
      if(layout!==null&&next.initial_parent!==null){
        await api.close(next.root_id);
        throw new Error("La disposition nécessite une nouvelle sélection racine.");
      }
      if(!currentAdapter())return false;
      setSelection(next);setRestoredWorkspace(null);
      setRestoredLayout(layout===null?null:{root_id:next.root_id,layout});
      if(origin!==null)window.location.hash="#/explorateur";
      return true;
    }catch{
      if(mounted.current&&currentAdapter())setError(origin?"Sélection refusée. Choisissez à nouveau exactement la racine du scan complet et actuel.":"Dossier FileForge refusé ou indisponible.");
      return false;
    }finally{lock.current=false;if(mounted.current)setBusy(false);}
  };
  const choose=(origin:AnalysisOrigin|null=null)=>chooseInternal(origin,null);
  const chooseRestoredLayout=async(value:FileForgeLayout)=>{
    try{return await chooseInternal(null,checkLayout(value));}
    catch{return false;}
  };
  // No restore is attempted on mount, startup, layout load, route change,
  // or when a root is already open. The candidate API must be explicit.
  const resume=async()=>{
    if(!api?.resume||!mounted.current||!currentAdapter()||selection!==null||lock.current)return false;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=await api.resume.choose();
      if(answer===null){
        if(mounted.current&&currentAdapter())setOperationMessage("Aucune session enregistrée ou reprise annulée. Aucun accès n’a été accordé.");
        return false;
      }
      const next=checkResumeResult(answer);
      if(!mounted.current||!currentAdapter()){
        // An obsolete, freshly selected generation must not be published.
        await api.close(next.root_id).catch(()=>{});
        return false;
      }
      setSelection({root_id:next.root_id,initial_parent:next.tabs[next.layout.active]});
      setRestoredLayout(null);setRestoredWorkspace(next);
      setOperationMessage("Session reprise après sélection native. Toutes les références ont été renouvelées.");
      return true;
    }catch{
      if(mounted.current&&currentAdapter())setError("Reprise indisponible : disque absent, dossier déplacé, remplacé ou sélection refusée. La session enregistrée est conservée. Reconnectez le disque ou choisissez une nouvelle racine.");
      return false;
    }finally{lock.current=false;if(mounted.current)setBusy(false);}
  };
  const saveWorkspace=async(value:FileForgeResumeInput)=>{
    if(!api?.resume||!currentAdapter()||!selection||value.root_id!==selection.root_id||lock.current)return false;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const saved=await api.resume.save(checkResumeInput(value));
      if(currentAdapter())setOperationMessage(saved?"Session enregistrée localement. Aucun droit d’accès n’a été conservé.":"Enregistrement annulé. La session précédemment enregistrée est conservée.");
      return saved;
    }catch{
      if(currentAdapter())setError("Session refusée ou indisponible. Tous les dossiers doivent encore être valides ; l’enregistrement précédent n’est pas remplacé automatiquement.");
      return false;
    }finally{lock.current=false;setBusy(false);}
  };
  const close=async()=>{
    if(!api||!currentAdapter()||!selection||lock.current)return;
    lock.current=true;setBusy(true);setError("");
    try{await api.close(selection.root_id);if(currentAdapter()){setSelection(null);setRestoredLayout(null);setRestoredWorkspace(null);}}
    catch{if(currentAdapter())setError("La sélection n’a pas pu être fermée.");}
    finally{lock.current=false;setBusy(false);}
  };
  const performEdit=async(request:NativeEditRequest)=>{
    if(!editApi||!currentAdapter()||!selection||selection.root_id!==request.root_id||lock.current)return;
    lock.current=true;setBusy(true);setError("");setOperationMessage("");
    try{
      const answer=checkedEditResult(await editApi.edit(request),request.root_id);
      if(currentAdapter())setOperationMessage(answer.message);
      if(answer.selection_revoked){
        if(currentAdapter()){setSelection(current=>current?.root_id===request.root_id?null:current);setRestoredLayout(null);setRestoredWorkspace(null);}
        // Both applied and kernel-uncertain outcomes invalidate the exact
        // observation IDs returned by the native coordinator.
        await onMutation?.(answer);
      }
    }catch{
      // Native rejection may be before effect, or the renderer may have lost
      // the result after publication. Do not retain apparently valid entries.
      if(currentAdapter()){setSelection(current=>current?.root_id===request.root_id?null:current);setRestoredLayout(null);setRestoredWorkspace(null);
      setError("Action refusée ou non confirmée. Choisissez à nouveau la racine et vérifiez les noms.");}
      // A transport failure may also be before the kernel attempt. Let the
      // shared scan coordinator re-check the completed observation read-only.
      try{await onMutation?.(null);}catch{/* keep the error and revoked catalogue */}
    }finally{lock.current=false;setBusy(false);}
  };
  return {api,editApi,selection,busy,error,operationMessage,restoredLayout,restoredWorkspace,choose,chooseRestoredLayout,resume,saveWorkspace,close,performEdit};
}
export type NativeFileForge=ReturnType<typeof useFileForge>;
