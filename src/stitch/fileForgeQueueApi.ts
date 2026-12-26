import {invoke} from "@tauri-apps/api/core";
export type QueuePhase = "waiting_for_confirmation"|"running"|"cancel_requested"|"copy_published"|"cancelled_before_start"|"declined"|"expired"|"refused"|"interrupted"|"failed"|"verified_unpublished"|"uncertain";
export interface QueueRow {id:number;phase:QueuePhase;total_bytes:number;copied_bytes:number|null}
export interface QueueView {epoch:number;revision:number;rows:QueueRow[]}
export interface FileForgeQueueApi {
  snapshot():Promise<QueueView>;
  pick(epoch:number,revision:number):Promise<QueueView>;
  dispatch(epoch:number,revision:number,id:number):Promise<QueueView>;
  cancel(epoch:number,revision:number,id:number):Promise<QueueView>;
}
const phases:QueuePhase[]=["waiting_for_confirmation","running","cancel_requested","copy_published","cancelled_before_start","declined","expired","refused","interrupted","failed","verified_unpublished","uncertain"];
const object=(value:unknown):value is Record<string,unknown>=>typeof value==="object"&&value!==null&&!Array.isArray(value);
const exact=(value:Record<string,unknown>,keys:string[])=>Object.keys(value).length===keys.length&&keys.every(k=>Object.prototype.hasOwnProperty.call(value,k));
const integer=(value:unknown,min:number):value is number=>typeof value==="number"&&Number.isSafeInteger(value)&&value>=min;
export const pending=(r:QueueRow)=>r.phase==="waiting_for_confirmation";
export const running=(r:QueueRow)=>r.phase==="running"||r.phase==="cancel_requested";
export function decodeQueue(value:unknown):QueueView{
  const fail=()=>{throw new Error("Observation de la file native incohérente.");};
  if(!object(value)||!exact(value,["epoch","revision","rows"])||!integer(value.epoch,1)||!integer(value.revision,1)||!Array.isArray(value.rows)||value.rows.length>33)return fail();
  const ids=new Set<number>();let waiting=0,active=0,terminal=0,order=0;
  const rows:QueueRow[]=value.rows.map((r:unknown)=>{
    if(!object(r)||!exact(r,["id","phase","total_bytes","copied_bytes"])||!integer(r.id,1)||ids.has(r.id)||!phases.includes(r.phase as QueuePhase)||!integer(r.total_bytes,0)||!(r.copied_bytes===null||integer(r.copied_bytes,0)&&r.copied_bytes<=r.total_bytes))return fail();
    const row:QueueRow={id:r.id,phase:r.phase as QueuePhase,total_bytes:r.total_bytes,copied_bytes:r.copied_bytes};ids.add(row.id);
    if(pending(row)){if(row.copied_bytes!==0||++waiting>16)return fail();order=2;}
    else if(running(row)){if(order>1||row.copied_bytes===null||++active>1)return fail();order=1;}
    else{if(order!==0||++terminal>16)return fail();if((row.phase==="copy_published"||row.phase==="verified_unpublished")&&row.copied_bytes!==row.total_bytes)return fail();}
    return row;
  });
  return {epoch:value.epoch,revision:value.revision,rows};
}
/** Optional native integration: absent/invalid adapters must not create
 * a renderer queue scope or start observation. Read data descriptors only;
 * capability getters and arbitrary callable fallback values are refused. */
export function fileForgeQueueApiFor(adapter:unknown):FileForgeQueueApi|undefined {
  try {
    if(typeof adapter!=="object"||adapter===null)return undefined;
    const slot=Object.getOwnPropertyDescriptor(adapter,"fileForgeQueueApi");
    const candidate=slot&&"value" in slot?slot.value:undefined;
    if(typeof candidate!=="object"||candidate===null||Array.isArray(candidate))return undefined;
    for(const key of ["snapshot","pick","dispatch","cancel"]){
      const method=Object.getOwnPropertyDescriptor(candidate,key);
      if(!method||!("value" in method)||typeof method.value!=="function")return undefined;
    }
    return candidate as FileForgeQueueApi;
  }catch{return undefined;}
}
export const fileForgeQueueApi:FileForgeQueueApi={
  snapshot:async()=>decodeQueue(await invoke("fileforge_queue_snapshot")),
  pick:async(epoch,revision)=>decodeQueue(await invoke("fileforge_queue_pick",{epoch,revision})),
  dispatch:async(epoch,revision,id)=>decodeQueue(await invoke("fileforge_queue_dispatch",{epoch,revision,id})),
  cancel:async(epoch,revision,id)=>decodeQueue(await invoke("fileforge_queue_cancel",{epoch,revision,id})),
};
// Candidate only; no ordinary renderer IPC until approved hosted Windows
// compilation AND the native modal/reload/collision/expiry recipe are proven.
export const NATIVE_QUEUE_CANDIDATE=false;
