import { useState, useRef, useEffect, useCallback } from "react";
import { errorText, type NativeApi, type NativeVolume, type ScanSnapshot, type ScanStart, type FileSort, type FileFilters } from "./nativeApi";

export function useNative(api: NativeApi | null) {
  const [volumes,setVolumes] = useState<NativeVolume[] | null>(null);
  const [volumeLoading,setVolumeLoading] = useState(false);
  const [volumeError,setVolumeError] = useState("");
  const [scan,setScan] = useState<ScanStart | null>(null);
  const [report,setReport] = useState<ScanSnapshot | null>(null);
  const [scanError,setScanError] = useState("");
  const [choosing,setChoosing] = useState(false);
  const [cancelling,setCancelling] = useState(false);
  const [retry,setRetry] = useState(0);
  const [pollError,setPollError] = useState(false);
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
      if (alive.current && volumeRequest.current===generation) setVolumes(result);
    } catch (error) {
      if (alive.current && volumeRequest.current===generation) {setVolumes(null);setVolumeError(errorText(error));}
    } finally { if (alive.current && volumeRequest.current===generation) setVolumeLoading(false); }
  }, [api]);
  useEffect(() => { void refresh(); }, [refresh]);
  const active = scan!==null && (report===null || report.status==="running");
  const choose = async () => {
    if (!api || active || choosingLock.current || cacheLock.current) return;
    choosingLock.current=true;setChoosing(true);setScanError("");
    try {
      const picked=await api.chooseAndStart();
      if (alive.current && picked!==null) {
        setReport(null);setPollError(false);setScan(picked);setCacheMessage("");setCacheError("");setRetry(v=>v+1);
      }
    } catch (error) {if (alive.current) setScanError(errorText(error));}
    finally {choosingLock.current=false;if (alive.current) setChoosing(false);}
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
        setReport(next);setPollError(false);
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
    if(!api||active||choosingLock.current||cacheLock.current)return;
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
            setScan({scan_id:cached.scan_id,root:cached.root});setReport(cached);setPollError(false);setScanError("");setRetry(v=>v+1);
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
  return {cacheBusy,cacheMessage,cacheError,cacheAction,files,volumes,volumeLoading,volumeError,refresh,scan,report,scanError,choosing,cancelling,active,choose,cancel,pollError,retryScan};
}
export type NativeState = ReturnType<typeof useNative>;
