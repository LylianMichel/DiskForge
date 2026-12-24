import type {NativeTransferState} from "./useTransfer";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
export function NativeTransferPauseControls({transfer,expectedId}:{transfer:NativeTransferState;expectedId?:number}){
 const job=transfer.job,phase=job?.phase;
 if(!transfer.pauseAvailable||!transfer.active||!job||(expectedId!==undefined&&job.id!==expectedId)||!phase)return null;
 const blocked=transfer.pauseBusy||transfer.cancelling||transfer.busy;
 return <div aria-label="Pause de copie native" className="flex flex-col gap-gutter-xs">
  <div className="flex flex-wrap gap-gutter-sm">
   {phase==="copying"&&<button type="button" className={secondary} disabled={blocked} onClick={()=>void transfer.requestPause(true)}>Mettre la copie en pause</button>}
   {(phase==="pause_requested"||phase==="paused")&&<button type="button" className={secondary} disabled={blocked} onClick={()=>void transfer.requestPause(false)}>{phase==="paused"?"Reprendre la copie":"Retirer la demande de pause"}</button>}
  </div>
  {phase==="pause_requested"&&<p role="status">Pause demandée : au prochain point sûr entre blocs, pas encore confirmée.</p>}
  {phase==="paused"&&<p role="status">Copie réellement en pause, progression figée. Reprise dans cette session uniquement ; 2 minutes de pause cumulées maximum.</p>}
  {phase==="resume_requested"&&<p role="status">Reprise demandée ; vérification native des identités, du partiel et de la capacité en cours.</p>}
  {phase==="finalizing"&&<p role="status">Vérification et préparation : pause indisponible pendant cette phase.</p>}
  {phase==="publishing"&&<p role="status">Publication engagée : annulation désormais indisponible, attendre le résultat confirmé.</p>}
  {phase==="pause_expired"&&<p role="status">Délai de pause expiré ; arrêt de la copie en cours, aucune reprise automatique.</p>}
 </div>;
}
