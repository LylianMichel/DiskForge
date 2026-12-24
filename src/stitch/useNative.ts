import {useVolumeBrowse} from "./useVolumeBrowse";
import {isVolumeRoot} from "./volumeBrowseApi";
import { useTransfer } from "./useTransfer";
import { useFileForge } from "./useFileForge";
import { useState, useRef, useEffect, useCallback } from "react";
import { errorText, type NativeApi, type NativeVolume, type ScanSnapshot, type ScanStart, type FileSort, type FileFilters, type DuplicateSummary } from "./nativeApi";

export function useNative(api: NativeApi | null, transferAdapter:NativeApi|null=api) {
  const volumeBrowser=useVolumeBrowse(api?.volumeBrowseApi&&typeof api.volumeBrowseApi==="object"?api.volumeBrowseApi:null);
  const transfer=useTransfer(transferAdapter);
  const fileForge=useFileForge(api?.fileForgeApi && typeof api.fileForgeApi==="object"?api.fileForgeApi:null,api?.fileForgeEditApi&&typeof api.fileForgeEditApi==="object"?api.fileForgeEditApi:null);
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
  const volumeRequest = useRef(0);
  const choosingLock = useRef(false);
  const cancelLock = useRef(false);
  const cacheLock = useRef(false);
  useEffect(() => { alive.current=true; return () => {alive.current=false; volumeRequest.current++;}; }, []);
  const refresh = useCallback(async () => {
    if (!api) return;
    const generation=++volumeRequest.current;
    setVolumeLoading(true); setVolumeError("");
    try {
      const result=await api.listVolumes();
      if (alive.current && volumeRequest.current===generation) {setVolumes(result);setVolumeReceivedAt(Date.now());}
    } catch (error) {
      if (alive.current && volumeRequest.current===generation) {setVolumes(null);setVolumeReceivedAt(null);setVolumeError(errorText(error));}
    } finally { if (alive.current && volumeRequest.current===generation) setVolumeLoading(false); }
  }, [api]);
  useEffect(() => { void refresh(); }, [refresh]);
  const active = scan!==null && (report===null || report.status==="running");
  const choose = async () => {
    if (!api || active || duplicateBusy || choosingLock.current || cacheLock.current) return;
    choosingLock.current=true;setChoosing(true);setScanError("");
    try {
      const picked=await api.chooseAndStart();
      if (alive.current && picked!==null) {
        setDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");setReport(null);setReportReceivedAt(null);setPollError(false);setScan(picked);setCacheMessage("");setCacheError("");setRetry(v=>v+1);
      }
    } catch (error) {if (alive.current) setScanError(errorText(error));}
    finally {choosingLock.current=false;if (alive.current) setChoosing(false);}
  };
  const chooseVolume=async(id:string)=>{
    if(!api||active||duplicateBusy||choosingLock.current||cacheLock.current||fileForge.busy)return;
    choosingLock.current=true;setChoosing(true);setScanError("");
    try{
      const selected=await volumeBrowser.select(id);
      if(alive.current&&selected){setDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");setReport(null);setReportReceivedAt(null);setPollError(false);setScan(selected.scan);setCacheMessage("");setCacheError("");setRetry(v=>v+1);window.location.hash="#/explorateur";}
    }finally{choosingLock.current=false;if(alive.current)setChoosing(false);}
  };
  useEffect(() => {
    if (!api || scan===null) return;
    let stopped=false;
    let timer:number|undefined;
    async function poll() {
      try {
        const next=await api!.snapshot(scan!.scan_id);
        if (stopped) return;
        if (next.scan_id!==scan!.scan_id) throw new Error("Rapport reçu pour une autre analyse.");
        setReport(next);setReportReceivedAt(Date.now());setPollError(false);
        if (next.status==="running") timer=window.setTimeout(poll,400);
      } catch (error) {
        if (!stopped) {setScanError(errorText(error));setPollError(true);}
      }
    }
    void poll();
    return () => {stopped=true;window.clearTimeout(timer);};
  }, [api,scan,retry]);
  const cancel = async () => {
    if (!api || !scan || !active || cancelLock.current) return;
    cancelLock.current=true;setCancelling(true);setScanError("");
    try {
      await api.cancel(scan.scan_id);
      if (alive.current && pollError) {setPollError(false);setRetry(v=>v+1);}
    } catch (error) {if (alive.current) setScanError(errorText(error));}
    finally {cancelLock.current=false;if (alive.current) setCancelling(false);}
  };
  function retryScan() {setScanError("");setPollError(false);setRetry(v=>v+1);}
  const files = useCallback((scanId:number, sort:FileSort, page:number, largeOnly:boolean,filters:FileFilters) => api ? api.files(scanId,sort,page,largeOnly,filters) : Promise.reject("Moteur natif indisponible."),[api]);
  async function cacheAction(action:"save"|"load"|"clear") {
    if(!api||active||duplicateBusy||choosingLock.current||cacheLock.current)return;
    cacheLock.current=true;setCacheBusy(true);setCacheError("");setCacheMessage("");
    try {
      if(action==="save") {
        if(!report?.complete||report.status!=="completed")throw new Error("Seul un scan complet peut être enregistré.");
        await api.saveCache(report.scan_id);
        if(alive.current)setCacheMessage("Scan enregistré dans le cache local.");
      } else if(action==="load") {
        const cached=await api.loadCache();
        if(alive.current){
          if(cached){
            setDuplicate(null);setDuplicateReceivedAt(null);setDuplicateError("");setScan({scan_id:cached.scan_id,root:cached.root});setReport(cached);setReportReceivedAt(Date.now());setPollError(false);setScanError("");setRetry(v=>v+1);
            setCacheMessage("Rapport du cache chargé : les données peuvent être anciennes.");
          }else setCacheMessage("Aucun scan enregistré dans le cache.");
        }
      } else {
        await api.clearCache();
        if(alive.current)setCacheMessage("Cache local effacé. Le rapport affiché reste en mémoire.");
      }
    } catch(e) {if(alive.current)setCacheError(errorText(e));}
    finally{cacheLock.current=false;if(alive.current)setCacheBusy(false);}
  }
  const startDuplicates=async()=>{
    if(!api||!report||isVolumeRoot(report.root)||report.cached||report.status!=="completed"||active||duplicateBusy||duplicateLock.current||choosingLock.current||cacheLock.current)return;
    duplicateLock.current=true;setStartingDuplicate(true);setDuplicateError("");setDuplicate(null);setDuplicateReceivedAt(null);
    try{const result=await api.startDuplicates(report.scan_id);if(alive.current){if(result.scan_id!==report.scan_id)throw Error("Vérification reçue pour un autre scan.");setDuplicate(result);setDuplicateReceivedAt(Date.now());}}
    catch(e){if(alive.current)setDuplicateError(errorText(e));}
    finally{duplicateLock.current=false;if(alive.current)setStartingDuplicate(false);}
  };
  const jobId=duplicate?.job_id;
  const jobScan=duplicate?.scan_id;
  useEffect(()=>{
    if(!api||jobId===undefined)return;
    let stopped=false;let timer:number|undefined;
    const poll=async()=>{try{const result=await api.duplicateSummary(jobId);if(stopped)return;if(result.job_id!==jobId||result.scan_id!==jobScan)throw Error("Vérification obsolète.");setDuplicate(result);setDuplicateReceivedAt(Date.now());setDuplicateError("");if(result.status==="running")timer=window.setTimeout(poll,400);}catch(e){if(!stopped)setDuplicateError(errorText(e));}};
    void poll();return()=>{stopped=true;window.clearTimeout(timer);};
  },[api,jobId,jobScan,duplicateRetry]);
  const cancelDuplicates=async()=>{if(!api||jobId===undefined)return;try{await api.cancelDuplicates(jobId);if(alive.current)setDuplicateRetry(v=>v+1);}catch(e){if(alive.current)setDuplicateError(errorText(e));}};
  const duplicateGroups=useCallback((id:number,page:number)=>api?api.duplicateGroups(id,page):Promise.reject("Moteur natif indisponible."),[api]);
  const duplicatePaths=useCallback((id:number,index:number,page:number)=>api?api.duplicatePaths(id,index,page):Promise.reject("Moteur natif indisponible."),[api]);
  const reviewGroup=useCallback((id:number,index:number,keepIndex:number|null,confirmed:boolean)=>api?api.reviewGroup(id,index,keepIndex,confirmed):Promise.reject("Moteur natif indisponible."),[api]);
  return {volumeBrowser,chooseVolume,fileForge,transfer,reportsApi:api?.reportsApi??null,transferApi:api,reviewGroup,duplicate,duplicateBusy,duplicateError,startDuplicates,cancelDuplicates,duplicateGroups,duplicatePaths,retryDuplicates:()=>setDuplicateRetry(v=>v+1),duplicateReceivedAt,cacheBusy,cacheMessage,cacheError,cacheAction,files,volumes,volumeReceivedAt,volumeLoading,volumeError,refresh,scan,report,reportReceivedAt,scanError,choosing,cancelling,active,choose,cancel,pollError,retryScan};
}
export type NativeState = ReturnType<typeof useNative>;
