import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {nativePauseLabels} from "./nativeTransferAuxLocale";
import type {NativeTransferState} from "./useTransfer";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
export function NativeTransferPauseControls({transfer,expectedId,locale=DEFAULT_LOCALE}:{transfer:NativeTransferState;expectedId?:number;locale?:DisplayLocale}){
 const job=transfer.job,phase=job?.phase;
 if(!transfer.pauseAvailable||!transfer.active||!job||(expectedId!==undefined&&job.id!==expectedId)||!phase)return null;
 const t=nativePauseLabels(locale);
 const blocked=transfer.pauseBusy||transfer.cancelling||transfer.busy;
 return <div aria-label={t.aria} className="flex flex-col gap-gutter-xs">
  <div className="flex flex-wrap gap-gutter-sm">
   {phase==="copying"&&<button type="button" className={secondary} disabled={blocked} onClick={()=>void transfer.requestPause(true)}>{t.pause}</button>}
   {(phase==="pause_requested"||phase==="paused")&&<button type="button" className={secondary} disabled={blocked} onClick={()=>void transfer.requestPause(false)}>{phase==="paused"?t.resume:t.withdraw}</button>}
  </div>
  {phase==="pause_requested"&&<p role="status">{t.requested}</p>}
  {phase==="paused"&&<p role="status">{t.paused}</p>}
  {phase==="resume_requested"&&<p role="status">{t.resuming}</p>}
  {phase==="finalizing"&&<p role="status">{t.finalizing}</p>}
  {phase==="publishing"&&<p role="status">{t.publishing}</p>}
  {phase==="pause_expired"&&<p role="status">{t.expired}</p>}
 </div>;
}
