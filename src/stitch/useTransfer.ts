import {useCopyQueue} from "./useCopyQueue";
import {fileForgeQueueApiFor} from "./fileForgeQueueApi";
import {useCallback,useEffect,useRef,useState} from "react";
import {errorText,type NativeApi,type TransferRecord,type BackupQuotaMiB} from "./nativeApi";

/**
 * One renderer state for the native transfer owner, shared by Explorer and
 * Transferts. A route change neither starts a job nor creates another worker.
 * Every copy uses the native picker; backup accepts only an explicit numeric quota.
 */
export type BackupRefusal="quota"|"capacity"|"destination"|"other";
export type TransferAttempt={kind:"started";id:number}|{kind:"cancelled"|"refused"|"blocked";reason?:BackupRefusal};
export function backupRefusal(error:string):BackupRefusal{
  if(error==="Quota de sauvegarde dépassé."||error==="Quota de sauvegarde invalide.")return "quota";
  if(error==="Espace disponible insuffisant pour la sauvegarde (marge incluse).")return "capacity";
  if(error.startsWith("Destination refusée :")||error.startsWith("Aucun nom distinct libre parmi les 100 candidats."))return "destination";
  return "other";
}
export function useTransfer(api:NativeApi|null) {
  const available=typeof api?.chooseTransfer==="function";
  const distinctAvailable=typeof api?.chooseDistinctCopy==="function";
  const backupAvailable=typeof api?.chooseSyncBackup==="function";
  const canCancel=typeof api?.cancelTransfer==="function";
  const pauseAvailable=canCancel&&typeof api?.setTransferPaused==="function";
  const [observing,setObserving]=useState(false);
  const [job,setJob]=useState<TransferRecord|null>(null);
  const [busy,setBusy]=useState(false);
  const [cancelling,setCancelling]=useState(false);
  const [pauseBusy,setPauseBusy]=useState(false);
  const [directoryBusy,setDirectoryBusy]=useState(false);
  const [syncBusy,setSyncBusy]=useState(false);
  const [operationError,setOperationError]=useState("");
  const [statusError,setStatusError]=useState("");
  const [notice,setNotice]=useState("");
  const [unconfirmedAttempt,setUnconfirmedAttempt]=useState(false);
  const [retry,setRetry]=useState(0);
  const alive=useRef(false);
  const lock=useRef(false), cancelLock=useRef(false), pauseLock=useRef(false), directoryLock=useRef(false), syncLock=useRef(false);
  const generation=useRef(0);
  const active=job?.status==="copying";
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;generation.current++;};},[]);

  // Observe only once a copy panel is visited; dashboard and inactive module
  // deep links retain their existing cold-start IPC behavior.
  const observe=useCallback(()=>{setObserving(true);setRetry(v=>v+1);},[]);
  const queue=useCopyQueue(fileForgeQueueApiFor(api),observe);
  useEffect(()=>{
    if(!api?.transferStatus||!observing||busy||cancelling||pauseBusy)return;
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
  },[api,observing,busy,cancelling,pauseBusy,retry]);

  async function choose(distinct=false,backupQuota:BackupQuotaMiB|null=null):Promise<TransferAttempt> {
    const backup=backupQuota!==null;
    if(!api||!(backup?backupAvailable:distinct?distinctAvailable:available)||lock.current||cancelLock.current||active||directoryLock.current||syncLock.current||queue.busy||queue.active)return {kind:"blocked"};
    lock.current=true;generation.current++;setObserving(true);setBusy(true);
    setOperationError("");setStatusError("");setNotice("");setUnconfirmedAttempt(true);
    try{
      // Do not pass an EntryRef, search result, root, filename or confirmation
      // boolean. The backend must pick source and destination and confirm again.
      const current=await (backup?api.chooseSyncBackup!(backupQuota!):distinct?api.chooseDistinctCopy!():api.chooseTransfer());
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
    }catch(e){const message=errorText(e);const reason=backup?backupRefusal(message):undefined;if(alive.current)setOperationError(backup?(reason==="quota"?"Quota logique de sauvegarde refusé.":reason==="capacity"?"Capacité disponible insuffisante pour la sauvegarde.":reason==="destination"?"Destination de sauvegarde indisponible ou collision.":"Sauvegarde refusée ; vérifier la sélection et la capacité."):message);return {kind:"refused",...(reason?{reason}:{})};}
    finally{lock.current=false;if(alive.current)setBusy(false);}
  }
  async function requestPause(paused:boolean){
    if(!api?.setTransferPaused||!job||!active||pauseLock.current||cancelLock.current||lock.current)return;
    if(paused?job.phase!=="copying":job.phase!=="paused"&&job.phase!=="pause_requested")return;
    pauseLock.current=true;const controlGeneration=++generation.current;setPauseBusy(true);setOperationError("");setNotice("");
    try{
      await api.setTransferPaused(job.id,paused);
      if(alive.current&&generation.current===controlGeneration&&!cancelLock.current)setNotice(paused?"Pause demandée ; attente de l’arrêt effectif au prochain bloc.":"Reprise demandée ; attente de la revalidation native.");
    }catch{if(alive.current&&generation.current===controlGeneration&&!cancelLock.current)setOperationError("Commande de pause ou reprise refusée ; actualisez l’état natif.");}
    finally{pauseLock.current=false;if(alive.current)setPauseBusy(false);}
  }
  async function cancel() {
    if(!api||!canCancel||!job||!active||job.phase==="publishing"||cancelLock.current||lock.current)return;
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
  return {queue,available,distinctAvailable,backupAvailable,chooseBackup:(quota:BackupQuotaMiB)=>choose(true,quota),canCancel,pauseAvailable,pauseBusy,requestPause,job,busy,active,cancelling,directoryBusy,syncBusy,error:operationError||statusError,notice,unconfirmedAttempt,observe,choose,cancel,refresh,comparisonBusy,previewBusy};
}
export type NativeTransferState=ReturnType<typeof useTransfer>;
