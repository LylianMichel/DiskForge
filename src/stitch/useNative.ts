import {useVolumeBrowse} from "./useVolumeBrowse";
import {isVolumeRoot} from "./volumeBrowseApi";
import { useTransfer } from "./useTransfer";
import { useFileForge } from "./useFileForge";
import type { InvalidatedAnalysis, NativeEditResult } from "./fileForgeEditApi";
import { useState, useRef, useEffect, useCallback, useLayoutEffect, useMemo } from "react";
import { errorText, type NativeApi, type NativeVolume, type ScanSnapshot, type ScanStart, type FileSort, type FileFilters, type DuplicateSummary } from "./nativeApi";

export function useNative(api: NativeApi | null, transferAdapter:NativeApi|null=api) {
  const volumeBrowser=useVolumeBrowse(api?.volumeBrowseApi&&typeof api.volumeBrowseApi==="object"?api.volumeBrowseApi:null);
  const transfer=useTransfer(transferAdapter);
  const [volumes,setVolumes] = useState<NativeVolume[] | null>(null);
  const [volumeReceivedAt,setVolumeReceivedAt] = useState<number|null>(null);
  const [volumeLoading,setVolumeLoading] = useState(false);
  const [volumeError,setVolumeError] = useState("");
  const [scan,setScan] = useState<ScanStart | null>(null);
  const [report,setReport] = useState<ScanSnapshot | null>(null);
  const [reportReceivedAt,setReportReceivedAt] = useState<number|null>(null);
  const [scanError,setScanError] = useState("");
  const [choosing,setChoosing] = useState(false);
  const [cancelling,setCancelling] = useState(false);
  const [retry,setRetry] = useState(0);
  const [pollError,setPollError] = useState(false);
  const [duplicate,setDuplicate]=useState<DuplicateSummary|null>(null);
  const [duplicateReceivedAt,setDuplicateReceivedAt]=useState<number|null>(null);
  const [startingDuplicate,setStartingDuplicate]=useState(false);
  const [duplicateError,setDuplicateError]=useState("");
  const [duplicateRetry,setDuplicateRetry]=useState(0);
  const duplicateLock=useRef(false);
  const duplicateBusy=startingDuplicate||duplicate?.status==="running";
  const [cacheBusy,setCacheBusy]=useState(false);
  const [cacheMessage,setCacheMessage]=useState("");
  const [cacheError,setCacheError]=useState("");
  const alive = useRef(false);
  const adapterToken=useMemo(()=>({}),[api]);
  const committedAdapter=useRef(adapterToken);
  const adapterCurrent=()=>alive.current&&committedAdapter.current===adapterToken;
  const volumeRequest = useRef(0);
  const choosingLock = useRef(false);
  const cancelLock = useRef(false);
  const cacheLock = useRef(false);
  // Native IDs are monotonic within this session. Keep bounded high-water
  // marks so old in-flight polling/selection responses cannot repopulate RAM.
  const revokedScanThrough=useRef(0),revokedDuplicateThrough=useRef(0);
  const shownScan=useRef<ScanStart|null>(null),shownDuplicate=useRef<DuplicateSummary|null>(null);
  const shownReport=useRef<ScanSnapshot|null>(null);
  const scanRevoked=(id:number)=>id<=revokedScanThrough.current;
  const duplicateRevoked=(id:number)=>id<=revokedDuplicateThrough.current;
  const scanMissing=(error:unknown)=>errorText(error)==="Identifiant de scan inconnu.";
  const publishScan=(next:ScanStart|null)=>{shownScan.current=next;setScan(next);};
  const publishReport=(next:ScanSnapshot|null)=>{shownReport.current=next;setReport(next);};
  const publishDuplicate=(next:DuplicateSummary|null)=>{shownDuplicate.current=next;setDuplicate(next);};
  const invalidateAnalysis=(ids:InvalidatedAnalysis)=>{
    const scanId=ids.scan_id,jobId=ids.duplicate_job_id;
    if(scanId!==null)revokedScanThrough.current=Math.max(revokedScanThrough.current,scanId);
    if(jobId!==null)revokedDuplicateThrough.current=Math.max(revokedDuplicateThrough.current,jobId);
    const currentJob=shownDuplicate.current;
    if(currentJob&&(duplicateRevoked(currentJob.job_id)||scanRevoked(currentJob.scan_id))){
      revokedDuplicateThrough.current=Math.max(revokedDuplicateThrough.current,currentJob.job_id);
      publishDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");
    }
    const current=shownScan.current;
    if(current&&scanRevoked(current.scan_id)){
      publishScan(null);publishReport(null);setReportReceivedAt(null);setPollError(false);
      setScanError("Analyse précédente devenue obsolète. Lancez un nouveau scan explicite ; un cache enregistré reste historique.");
      setCacheMessage("");setCacheError("");
    }else if(shownReport.current&&scanRevoked(shownReport.current.scan_id)){
      publishReport(null);setReportReceivedAt(null);
    }
  };
  async function onFileForgeMutation(result:NativeEditResult|null){
    if(result){if(alive.current)invalidateAnalysis(result.invalidated_analysis);return;}
    // IPC lost/refused: never assume an effect or hide a still-running scan.
    // Re-check the existing ID read-only. Native exact absence proves that
    // no worker/report with this ID remains; an ordinary communication error
    // only hides a completed stale/unknown observation, not a running one.
    const current=shownScan.current,observed=shownReport.current;
    if(!api||!current||!adapterCurrent())return;
    const completed=observed?.scan_id===current.scan_id&&observed.status!=="running";
    try{
      const answer=await api.snapshot(current.scan_id);
      if(answer.scan_id!==current.scan_id)throw Error("Rapport obsolète.");
    }catch(error){
      if(!adapterCurrent())return;
      if(scanMissing(error)||completed){
        const duplicate=shownDuplicate.current;
        invalidateAnalysis({scan_id:current.scan_id,duplicate_job_id:duplicate?.scan_id===current.scan_id?duplicate.job_id:null});
        if(shownScan.current===null)setScanError("État de l’analyse non confirmé après l’opération. Relancez un scan explicite si nécessaire ; le cache enregistré reste historique.");
      }else if(shownScan.current?.scan_id===current.scan_id){
        setScanError("État de l’analyse en cours à vérifier ; aucune annulation ni nouvelle analyse n’a été demandée.");
        setPollError(true);
      }
    }
  }
  const fileForge=useFileForge(api?.fileForgeApi && typeof api.fileForgeApi==="object"?api.fileForgeApi:null,api?.fileForgeEditApi&&typeof api.fileForgeEditApi==="object"?api.fileForgeEditApi:null,onFileForgeMutation,adapterToken);
  useEffect(() => { alive.current=true; return () => {alive.current=false; volumeRequest.current++;}; }, []);
  // An adapter replacement is not proof of a new native session. Preserve
  // the monotone revocation watermarks and forget all old authorities. A
  // lower/reused native ID requires a fresh process, not watermark reset.
  useLayoutEffect(()=>{
    if(committedAdapter.current===adapterToken)return;
    committedAdapter.current=adapterToken;volumeRequest.current++;
    const oldScan=shownScan.current,oldJob=shownDuplicate.current;
    const hadObservation=oldScan!==null||oldJob!==null||shownReport.current!==null;
    if(oldScan)revokedScanThrough.current=Math.max(revokedScanThrough.current,oldScan.scan_id);
    if(oldJob)revokedDuplicateThrough.current=Math.max(revokedDuplicateThrough.current,oldJob.job_id);
    publishScan(null);publishReport(null);publishDuplicate(null);
    setReportReceivedAt(null);setDuplicateReceivedAt(null);setPollError(false);
    // A cold deep-link activates null → native with no previous observation.
    // Do not announce a failed/lost scan that never existed.
    setScanError(hadObservation?"Moteur remplacé : choisissez une nouvelle analyse explicite ; les anciennes références sont refusées.":"");
    setDuplicateError("");setCacheMessage("");setCacheError("");setVolumes(null);setVolumeReceivedAt(null);setVolumeLoading(false);
  },[adapterToken]);
  const refresh = useCallback(async () => {
    if (!api||!adapterCurrent()) return;
    const generation=++volumeRequest.current;
    setVolumeLoading(true); setVolumeError("");
    try {
      const result=await api.listVolumes();
      if (adapterCurrent() && volumeRequest.current===generation) {setVolumes(result);setVolumeReceivedAt(Date.now());}
    } catch (error) {
      if (adapterCurrent() && volumeRequest.current===generation) {setVolumes(null);setVolumeReceivedAt(null);setVolumeError(errorText(error));}
    } finally { if (adapterCurrent() && volumeRequest.current===generation) setVolumeLoading(false); }
  }, [api]);
  useEffect(() => { void refresh(); }, [refresh]);
  const active = scan!==null && (report===null || report.status==="running");
  const choose = async () => {
    if (!api || !adapterCurrent() || active || duplicateBusy || choosingLock.current || cacheLock.current || fileForge.busy) return;
    choosingLock.current=true;setChoosing(true);setScanError("");
    try {
      const picked=await api.chooseAndStart();
      if (adapterCurrent() && picked!==null && !scanRevoked(picked.scan_id)) {
        publishDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");publishReport(null);setReportReceivedAt(null);setPollError(false);publishScan(picked);setCacheMessage("");setCacheError("");setRetry(v=>v+1);
      }
    } catch (error) {if (adapterCurrent()) setScanError(errorText(error));}
    finally {choosingLock.current=false;if (alive.current) setChoosing(false);}
  };
  const chooseVolume=async(id:string)=>{
    if(!api||!adapterCurrent()||active||duplicateBusy||choosingLock.current||cacheLock.current||fileForge.busy)return;
    choosingLock.current=true;setChoosing(true);setScanError("");
    try{
      const selected=await volumeBrowser.select(id);
      if(adapterCurrent()&&selected&&!scanRevoked(selected.scan.scan_id)){publishDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");publishReport(null);setReportReceivedAt(null);setPollError(false);publishScan(selected.scan);setCacheMessage("");setCacheError("");setRetry(v=>v+1);window.location.hash="#/explorateur";}
    }finally{choosingLock.current=false;if(alive.current)setChoosing(false);}
  };
  useEffect(() => {
    if (!api || scan===null) return;
    let stopped=false;
    let timer:number|undefined;
    async function poll() {
      if(!adapterCurrent()||scanRevoked(scan!.scan_id)||shownScan.current?.scan_id!==scan!.scan_id)return;
      try {
        const next=await api!.snapshot(scan!.scan_id);
        if (stopped||!adapterCurrent()||scanRevoked(scan!.scan_id)||shownScan.current?.scan_id!==scan!.scan_id) return;
        if (next.scan_id!==scan!.scan_id) throw new Error("Rapport reçu pour une autre analyse.");
        publishReport(next);setReportReceivedAt(Date.now());setPollError(false);
        if (next.status==="running") timer=window.setTimeout(poll,400);
      } catch (error) {
        if (!stopped&&adapterCurrent()&&!scanRevoked(scan!.scan_id)&&shownScan.current?.scan_id===scan!.scan_id) {
          if(scanMissing(error)){
            const job=shownDuplicate.current;
            invalidateAnalysis({scan_id:scan!.scan_id,duplicate_job_id:job?.scan_id===scan!.scan_id?job.job_id:null});
          }else{setScanError(errorText(error));setPollError(true);}
        }
      }
    }
    void poll();
    return () => {stopped=true;window.clearTimeout(timer);};
  }, [api,scan,retry]);
  const cancel = async () => {
    if (!api || !adapterCurrent() || !scan || shownScan.current?.scan_id!==scan.scan_id || !active || cancelLock.current || scanRevoked(scan.scan_id)) return;
    cancelLock.current=true;setCancelling(true);setScanError("");
    try {
      await api.cancel(scan.scan_id);
      if (adapterCurrent() && shownScan.current?.scan_id===scan.scan_id && !scanRevoked(scan.scan_id) && pollError) {setPollError(false);setRetry(v=>v+1);}
    } catch (error) {if (adapterCurrent()&&shownScan.current?.scan_id===scan.scan_id&&!scanRevoked(scan.scan_id)) setScanError(errorText(error));}
    finally {cancelLock.current=false;if (alive.current) setCancelling(false);}
  };
  function retryScan() {if(!adapterCurrent()||!scan||shownScan.current?.scan_id!==scan.scan_id||scanRevoked(scan.scan_id))return;setScanError("");setPollError(false);setRetry(v=>v+1);}
  const files = useCallback(async (scanId:number, sort:FileSort, page:number, largeOnly:boolean,filters:FileFilters) => {
    if(!api||!adapterCurrent()||shownScan.current?.scan_id!==scanId||scanRevoked(scanId))throw Error("Analyse obsolète ou moteur indisponible.");
    const result=await api.files(scanId,sort,page,largeOnly,filters);
    if(!adapterCurrent()||shownScan.current?.scan_id!==scanId||scanRevoked(scanId))throw Error("Analyse obsolète.");
    return result;
  },[api]);
  async function cacheAction(action:"save"|"load"|"clear") {
    if(!api||!adapterCurrent()||active||duplicateBusy||choosingLock.current||cacheLock.current||fileForge.busy)return;
    cacheLock.current=true;setCacheBusy(true);setCacheError("");setCacheMessage("");
    try {
      if(action==="save") {
        if(!report?.complete||shownScan.current?.scan_id!==report.scan_id||report.status!=="completed"||scanRevoked(report.scan_id))throw new Error("Seul un scan complet peut être enregistré.");
        await api.saveCache(report.scan_id);
        if(adapterCurrent()&&shownScan.current?.scan_id===report.scan_id&&!scanRevoked(report.scan_id))setCacheMessage("Scan enregistré dans le cache local.");
      } else if(action==="load") {
        const cached=await api.loadCache();
        if(adapterCurrent()){
          if(cached&&!scanRevoked(cached.scan_id)){
            publishDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");publishScan({scan_id:cached.scan_id,root:cached.root});publishReport(cached);setReportReceivedAt(Date.now());setPollError(false);setScanError("");setRetry(v=>v+1);
            setCacheMessage("Rapport du cache chargé : les données peuvent être anciennes.");
          }else if(cached)setCacheMessage("Rapport devenu obsolète. Choisissez à nouveau le cache si nécessaire.");
          else setCacheMessage("Aucun scan enregistré dans le cache.");
        }
      } else {
        await api.clearCache();
        if(adapterCurrent())setCacheMessage("Cache local effacé. Le rapport affiché reste en mémoire.");
      }
    } catch(e) {if(adapterCurrent())setCacheError(errorText(e));}
    finally{cacheLock.current=false;if(alive.current)setCacheBusy(false);}
  }
  const startDuplicates=async()=>{
    if(!api||!adapterCurrent()||!report||shownScan.current?.scan_id!==report.scan_id||scanRevoked(report.scan_id)||isVolumeRoot(report.root)||report.cached||report.status!=="completed"||active||duplicateBusy||duplicateLock.current||choosingLock.current||cacheLock.current||fileForge.busy)return;
    duplicateLock.current=true;setStartingDuplicate(true);setDuplicateError("");publishDuplicate(null);setDuplicateReceivedAt(null);
    try{const result=await api.startDuplicates(report.scan_id);if(adapterCurrent()){if(result.scan_id!==report.scan_id)throw Error("Vérification reçue pour un autre scan.");if(!scanRevoked(result.scan_id)&&!duplicateRevoked(result.job_id)&&shownScan.current?.scan_id===result.scan_id){publishDuplicate(result);setDuplicateReceivedAt(Date.now());}}}
    catch(e){if(adapterCurrent()&&shownScan.current?.scan_id===report.scan_id&&!scanRevoked(report.scan_id))setDuplicateError(errorText(e));}
    finally{duplicateLock.current=false;if(alive.current)setStartingDuplicate(false);}
  };
  const jobId=duplicate?.job_id;
  const jobScan=duplicate?.scan_id;
  useEffect(()=>{
    if(!api||jobId===undefined||jobScan===undefined)return;
    let stopped=false;let timer:number|undefined;
    const poll=async()=>{if(!adapterCurrent()||duplicateRevoked(jobId)||scanRevoked(jobScan)||shownDuplicate.current?.job_id!==jobId||shownScan.current?.scan_id!==jobScan)return;try{const result=await api.duplicateSummary(jobId);if(stopped||!adapterCurrent()||duplicateRevoked(jobId)||scanRevoked(jobScan)||shownDuplicate.current?.job_id!==jobId||shownScan.current?.scan_id!==jobScan)return;if(result.job_id!==jobId||result.scan_id!==jobScan)throw Error("Vérification obsolète.");publishDuplicate(result);setDuplicateReceivedAt(Date.now());setDuplicateError("");if(result.status==="running")timer=window.setTimeout(poll,400);}catch(e){if(!stopped&&adapterCurrent()&&!duplicateRevoked(jobId)&&!scanRevoked(jobScan)&&shownDuplicate.current?.job_id===jobId&&shownScan.current?.scan_id===jobScan)setDuplicateError(errorText(e));}};
    void poll();return()=>{stopped=true;window.clearTimeout(timer);};
  },[api,jobId,jobScan,duplicateRetry]);
  const cancelDuplicates=async()=>{if(!api||!adapterCurrent()||jobId===undefined||shownDuplicate.current?.job_id!==jobId||duplicateRevoked(jobId))return;try{await api.cancelDuplicates(jobId);if(adapterCurrent()&&shownDuplicate.current?.job_id===jobId&&!duplicateRevoked(jobId))setDuplicateRetry(v=>v+1);}catch(e){if(adapterCurrent()&&shownDuplicate.current?.job_id===jobId&&!duplicateRevoked(jobId))setDuplicateError(errorText(e));}};
  async function currentDuplicate<T>(id:number,read:()=>Promise<T>):Promise<T>{
    if(!api||!adapterCurrent()||shownDuplicate.current?.job_id!==id||duplicateRevoked(id))throw Error("Vérification obsolète ou moteur indisponible.");
    const result=await read();
    if(!adapterCurrent()||shownDuplicate.current?.job_id!==id||duplicateRevoked(id))throw Error("Vérification obsolète.");
    return result;
  }
  const duplicateGroups=useCallback((id:number,page:number)=>currentDuplicate(id,()=>api!.duplicateGroups(id,page)),[api]);
  const duplicatePaths=useCallback((id:number,index:number,page:number)=>currentDuplicate(id,()=>api!.duplicatePaths(id,index,page)),[api]);
  const reviewGroup=useCallback((id:number,index:number,keepIndex:number|null,confirmed:boolean)=>currentDuplicate(id,()=>api!.reviewGroup(id,index,keepIndex,confirmed)),[api]);
  return {volumeBrowser,chooseVolume,fileForge,transfer,reportsApi:api?.reportsApi??null,transferApi:api,reviewGroup,duplicate,duplicateBusy,duplicateError,startDuplicates,cancelDuplicates,duplicateGroups,duplicatePaths,retryDuplicates:()=>setDuplicateRetry(v=>v+1),duplicateReceivedAt,cacheBusy,cacheMessage,cacheError,cacheAction,files,volumes,volumeReceivedAt,volumeLoading,volumeError,refresh,scan,report,reportReceivedAt,scanError,choosing,cancelling,active,choose,cancel,pollError,retryScan};
}
export type NativeState = ReturnType<typeof useNative>;
