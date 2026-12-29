import type {ConflictRow} from "./localSyncConflictApi";
import type {TransferRecord} from "./nativeApi";
export type HumanChoice="undecided"|"deferred"|"preserve"|"acknowledged"|"cancelled";
export type ReceiptStatus="published"|"verified_unpublished"|"interrupted"|"failed"|"unconfirmed"|"cancelled"|"blocked"|"refused";
export interface CopyReceipt {id:number|null;status:ReceiptStatus;bytes:number|null;digest:string|null}
export interface RowDecision {choice:HumanChoice;receipts:CopyReceipt[];checked:boolean}
export function emptyDecision():RowDecision{return {choice:"undecided",receipts:[],checked:false};}
export const MAX_ATTEMPTS=10;
/** Known common base and a non-structural difference between two present
 * entries proves ordinary file contents (equal directories are excluded).
 * No path, entry ID, or authority passes to the copy picker. */
export function canPreserve(row:ConflictRow):boolean{
  return row.source!==null&&row.destination!==null&&row.base_revision!==null&&["source_changed","destination_changed","concurrent_change"].includes(row.kind);
}
function safeInt(n:unknown):n is number{return typeof n==="number"&&Number.isSafeInteger(n)&&n>=0;}
export function terminalReceipt(job:TransferRecord,expected:number):CopyReceipt|null{
  if(job.id!==expected||!safeInt(expected)||expected===0)return null;
  if(["planned","copying","verified"].includes(job.status)){
    return job.error===null?null:{id:expected,status:"unconfirmed",bytes:null,digest:null};
  }
  if(job.status!=="published"&&job.status!=="verified_unpublished"&&job.status!=="interrupted"&&job.status!=="failed")return {id:expected,status:"unconfirmed",bytes:null,digest:null};
  const verified=job.status==="published"&&job.error===null&&job.partial_name===null&&safeInt(job.total_bytes)&&job.copied_bytes===job.total_bytes&&typeof job.sha256==="string"&&/^[a-f0-9]{64}$/i.test(job.sha256);
  if(job.status==="published"&&!verified)return {id:expected,status:"unconfirmed",bytes:null,digest:null};
  return {id:expected,status:job.status,bytes:safeInt(job.copied_bytes)?job.copied_bytes:null,digest:verified?job.sha256!.toLowerCase():null};
}
export function distinctProofs(receipts:CopyReceipt[]):number{
  const verified=new Map<number,string|null>();
  for(const receipt of receipts){
    if(receipt.status!=="published"||receipt.digest===null||receipt.id===null||!safeInt(receipt.id)||receipt.id===0)continue;
    const former=verified.get(receipt.id);
    // A task cannot prove two different digests. Contradictory claims lose
    // all status as a confirmed proof of distinct content.
    verified.set(receipt.id,former===undefined||former===receipt.digest?receipt.digest:null);
  }
  return new Set([...verified.values()].filter((digest):digest is string=>digest!==null)).size;
}
