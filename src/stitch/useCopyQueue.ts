import {useCallback,useEffect,useRef,useState} from "react";
import {decodeQueue,pending,running,type FileForgeQueueApi,type QueueView} from "./fileForgeQueueApi";
import {errorText} from "./nativeApi";

type Scope={api:FileForgeQueueApi;view:QueueView|null;locked:boolean};
type Projection={owner:Scope;view:QueueView|null;busy:boolean;error:string};

/** One queue observer shared by the existing transfer owner and both routes.
 * Polling is observation ONLY. Every mutation originates from a UI event,
 * and native pick/confirm remain the only source of file-operation authority.
 */
export function useCopyQueue(api:FileForgeQueueApi|undefined,onAction:()=>void){
  const [projection,setProjection]=useState<Projection|null>(null);
  const [observing,setObserving]=useState(false);
  const scope=useRef<Scope|null>(null);
  const currentProjection=projection?.owner.api===api?projection:null;
  const view=currentProjection?.view??null,busy=currentProjection?.busy??false,error=currentProjection?.error??"";
  useEffect(()=>{
    // A replacement adapter gets its own lock and observation. Old native
    // calls cannot be presumed cancelled, but their results cannot act on
    // this renderer scope nor unlock a newer request.
    const current=api?{api,view:null,locked:false}:null;
    scope.current=current;
    setProjection(current?{owner:current,view:null,busy:false,error:""}:null);
    return()=>{if(scope.current===current)scope.current=null;};
  },[api]);
  const refresh=useCallback(async()=>{
    const current=scope.current;
    if(!current||current.api!==api||current.locked)return;
    current.locked=true;
    setProjection({owner:current,view:current.view,busy:true,error:""});
    try{
      const next=decodeQueue(await current.api.snapshot());
      if(scope.current===current){current.view=next;setProjection({owner:current,view:next,busy:false,error:""});}
    }catch(e){
      if(scope.current===current){current.view=null;setProjection({owner:current,view:null,busy:false,error:errorText(e)});}
    }finally{current.locked=false;}
  },[api]);
  const observe=useCallback(()=>{if(api)setObserving(true);},[api]);
  useEffect(()=>{if(observing)void refresh();},[observing,refresh]);
  useEffect(()=>{
    if(!observing||busy||!view||!view.rows.some(running))return;
    const timer=window.setTimeout(()=>void refresh(),600);
    return()=>window.clearTimeout(timer);
  },[observing,busy,view,refresh]);
  async function action(kind:"pick"|"dispatch"|"cancel",id?:number){
    const current=scope.current;
    if(!current||current.api!==api||current!==currentProjection?.owner||current.locked)return;
    const old=current.view;
    if(!old)return;
    if(kind==="pick"&&old.rows.filter(pending).length>=16)return;
    if(kind==="dispatch"&&(old.rows.some(running)||old.rows.find(pending)?.id!==id))return;
    if(kind==="cancel"&&!old.rows.some(r=>r.id===id&&(pending(r)||r.phase==="running")))return;
    current.locked=true;
    setProjection({owner:current,view:old,busy:true,error:""});
    // Do not display actionable stale state after a failed/uncertain result.
    current.view=null;
    try{
      const forwarded=kind==="pick"?current.api.pick(old.epoch,old.revision):kind==="dispatch"?current.api.dispatch(old.epoch,old.revision,id!):current.api.cancel(old.epoch,old.revision,id!);
      const next=decodeQueue(await forwarded);
      if(next.epoch!==old.epoch||next.revision<=old.revision)throw new Error("Observation de la file expirée.");
      if(scope.current===current){current.view=next;setProjection({owner:current,view:next,busy:false,error:""});}
    }catch(e){
      if(scope.current!==current)return;
      let observed:QueueView|null=null;
      if(kind==="cancel"&&old.rows.some(row=>row.id===id&&row.phase==="running")){
        // The shared worker may have crossed its publication barrier while
        // cancellation was in flight. Reobserve once; never retry the command.
        try{
          const next=decodeQueue(await current.api.snapshot());
          if(next.epoch===old.epoch&&next.revision>old.revision)observed=next;
        }catch{/* no actionable observation */}
      }
      if(scope.current===current){
        current.view=observed;
        setProjection({owner:current,view:observed,busy:false,error:errorText(e)});
      }
    }finally{
      current.locked=false;
      if(scope.current===current)onAction();
    }
  }
  return {available:!!api,view,busy,active:!!view?.rows.some(running),error,observe,refresh,pick:()=>action("pick"),dispatch:(id:number)=>action("dispatch",id),cancel:(id:number)=>action("cancel",id)};
}
export type CopyQueueState=ReturnType<typeof useCopyQueue>;
