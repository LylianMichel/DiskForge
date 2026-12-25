import {useCallback,useEffect,useRef,useState} from "react";
import {decodeQueue,pending,running,type FileForgeQueueApi,type QueueView} from "./fileForgeQueueApi";
import {errorText} from "./nativeApi";

/** One queue observer shared by the existing transfer owner and both routes.
 * Polling is observation ONLY. Every mutation originates from a UI event,
 * and native pick/confirm remain the only source of file-operation authority.
 */
export function useCopyQueue(api:FileForgeQueueApi|undefined,onAction:()=>void){
  const [view,setView]=useState<QueueView|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState("");
  const [observing,setObserving]=useState(false);
  const ref=useRef<QueueView|null>(null),lock=useRef(false),alive=useRef(false),generation=useRef(0);
  useEffect(()=>{alive.current=true;generation.current++;ref.current=null;setView(null);setBusy(false);setError("");return()=>{alive.current=false;generation.current++;};},[api]);
  const refresh=useCallback(async()=>{
    if(!api||lock.current)return;
    lock.current=true;setBusy(true);setError("");const g=++generation.current;
    try{const next=decodeQueue(await api.snapshot());if(alive.current&&g===generation.current){ref.current=next;setView(next);}}
    catch(e){if(alive.current&&g===generation.current){ref.current=null;setView(null);setError(errorText(e));}}
    finally{lock.current=false;if(alive.current&&g===generation.current)setBusy(false);}
  },[api]);
  const observe=useCallback(()=>{if(api)setObserving(true);},[api]);
  useEffect(()=>{if(observing)void refresh();},[observing,refresh]);
  useEffect(()=>{
    if(!observing||busy||!view||!view.rows.some(running))return;
    const timer=window.setTimeout(()=>void refresh(),600);
    return()=>window.clearTimeout(timer);
  },[observing,busy,view,refresh]);
  async function action(kind:"pick"|"dispatch"|"cancel",id?:number){
    const old=ref.current;
    if(!api||lock.current||!old)return;
    if(kind==="pick"&&old.rows.filter(pending).length>=16)return;
    if(kind==="dispatch"&&(old.rows.some(running)||old.rows.find(pending)?.id!==id))return;
    if(kind==="cancel"&&!old.rows.some(r=>r.id===id&&(pending(r)||r.phase==="running")))return;
    lock.current=true;setBusy(true);setError("");const g=++generation.current;
    // Do not display actionable stale state after a failed/uncertain result.
    ref.current=null;
    try{const forwarded=kind==="pick"?api.pick(old.epoch,old.revision):kind==="dispatch"?api.dispatch(old.epoch,old.revision,id!):api.cancel(old.epoch,old.revision,id!);
      const next=decodeQueue(await forwarded);
      if(next.epoch!==old.epoch||next.revision<=old.revision)throw new Error("Observation de la file expirée.");
      if(alive.current&&g===generation.current){ref.current=next;setView(next);}
    }catch(e){if(alive.current&&g===generation.current){setView(null);setError(errorText(e));}}
    finally{lock.current=false;if(alive.current&&g===generation.current){setBusy(false);onAction();}}
  }
  return {available:!!api,view,busy,active:!!view?.rows.some(running),error,observe,refresh,pick:()=>action("pick"),dispatch:(id:number)=>action("dispatch",id),cancel:(id:number)=>action("cancel",id)};
}
export type CopyQueueState=ReturnType<typeof useCopyQueue>;
