import {useCallback,useEffect,useRef,useState} from "react";
import {errorText,type NativeApi,type TransferRecord} from "./nativeApi";

/**
 * One renderer state for the native transfer owner, shared by Explorer and
 * Transferts. A route change neither starts a job nor creates another worker.
 * The only way to propose a copy is the argument-free native picker.
 */
export type TransferAttempt={kind:"started";id:number}|{kind:"cancelled"|"refused"|"blocked"};
export function useTransfer(api:NativeApi|null) {
  const available=typeof api?.chooseTransfer==="function";
  const distinctAvailable=typeof api?.chooseDistinctCopy==="function";
  const backupAvailable=typeof api?.chooseSyncBackup==="function";
  const canCancel=typeof api?.cancelTransfer==="function";
  const [observing,setObserving]=useState(false);
  const [job,setJob]=useState<TransferRecord|null>(null);
  const [busy,setBusy]=useState(false);
  const [cancelling,setCancelling]=useState(false);
  const [directoryBusy,setDirectoryBusy]=useState(false);
  const [syncBusy,setSyncBusy]=useState(false);
  const [operationError,setOperationError]=useState("");
  const [statusError,setStatusError]=useState("");
  const [notice,setNotice]=useState("");
  const [unconfirmedAttempt,setUnconfirmedAttempt]=useState(false);
  const [retry,setRetry]=useState(0);
  const alive=useRef(false);
  const lock=useRef(false), cancelLock=useRef(false), directoryLock=useRef(false), syncLock=useRef(false);
  const generation=useRef(0);
  const active=job?.status==="copying";
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;generation.current++;};},[]);

  // Observe only once a copy panel is visited; dashboard and inactive module
  // deep links retain their existing cold-start IPC behavior.
  const observe=useCallback(()=>{setObserving(true);setRetry(v=>v+1);},[]);
  useEffect(()=>{
    if(!api?.transferStatus||!observing||busy||cancelling)return;
    const currentGeneration=++generation.current;
    let stopped=false;let timer:number|undefined;
    const valid=()=>!stopped&&currentGeneration===generation.current;
    const poll=async()=>{
      try{
        const result=await api.transferStatus();
        if(!valid())return;
        setJob(result);setStatusError("");
        if(result?.status==="copying")timer=window.setTimeout(poll,400);
      }catch(e){if(valid())setStatusError(errorText(e));}
    };
    void poll();
    return()=>{stopped=true;window.clearTimeout(timer);};
  },[api,observing,busy,cancelling,retry]);

  async function choose(distinct=false,backup=false):Promise<TransferAttempt> {
    if(!api||!(backup?backupAvailable:distinct?distinctAvailable:available)||lock.current||cancelLock.current||active||directoryLock.current||syncLock.current)return {kind:"blocked"};
    lock.current=true;generation.current++;setObserving(true);setBusy(true);
    setOperationError("");setStatusError("");setNotice("");setUnconfirmedAttempt(true);
    try{
      // Do not pass an EntryRef, search result, root, filename or confirmation
      // boolean. The backend must pick source and destination and confirm again.
      const current=await (backup?api.chooseSyncBackup!():distinct?api.chooseDistinctCopy!():api.chooseTransfer());
      if(!alive.current)return {kind:"blocked"};
      if(current){
        if(!Number.isSafeInteger(current.id)||current.id<=0||current.id===job?.id){
          setOperationError("Identifiant de nouvelle tâche non confirmé.");
          return {kind:"refused"};
        }
        setJob(current);setUnconfirmedAttempt(false);
        return {kind:"started",id:current.id};
      }
      setNotice("Sélection ou confirmation annulée. Aucune nouvelle copie.");
      return {kind:"cancelled"};
    }catch(e){if(alive.current)setOperationError(errorText(e));return {kind:"refused"};}
    finally{lock.current=false;if(alive.current)setBusy(false);}
  }
  async function cancel() {
    if(!api||!canCancel||!job||!active||cancelLock.current||lock.current)return;
    cancelLock.current=true;generation.current++;setCancelling(true);setOperationError("");
    try{
      await api.cancelTransfer(job.id);
      if(alive.current)setNotice("Annulation demandée ; attendre l’état confirmé par le moteur.");
    }catch(e){if(alive.current)setOperationError(errorText(e));}
    finally{cancelLock.current=false;if(alive.current)setCancelling(false);}
  }
  const comparisonBusy=useCallback((value:boolean)=>{
    directoryLock.current=value;
    setDirectoryBusy(value);
  },[]);
  const previewBusy=useCallback((value:boolean)=>{
    syncLock.current=value;
    setSyncBusy(value);
  },[]);
  const refresh=()=>{
    if(lock.current||cancelLock.current)return;
    generation.current++;setOperationError("");setStatusError("");setNotice("");setObserving(true);setRetry(v=>v+1);
  };
  return {available,distinctAvailable,backupAvailable,chooseBackup:()=>choose(true,true),canCancel,job,busy,active,cancelling,directoryBusy,syncBusy,error:operationError||statusError,notice,unconfirmedAttempt,observe,choose,cancel,refresh,comparisonBusy,previewBusy};
}
export type NativeTransferState=ReturnType<typeof useTransfer>;
