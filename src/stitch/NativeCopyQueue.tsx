import {useEffect} from "react";
import {pending,running,type QueuePhase} from "./fileForgeQueueApi";
import type {CopyQueueState} from "./useCopyQueue";
import {bytes} from "./nativeApi";
const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40 focus-visible:outline focus-visible:outline-2";
const labels:Record<QueuePhase,string>={waiting_for_confirmation:"En attente de confirmation native",running:"Copie en cours",cancel_requested:"Annulation demandée",copy_published:"Copie vérifiée et publiée",cancelled_before_start:"Retirée avant copie",declined:"Confirmation refusée",expired:"Sélection expirée",refused:"Démarrage refusé",interrupted:"Interrompue",failed:"Échec",verified_unpublished:"Vérifiée, non publiée",uncertain:"Résultat non confirmé"};
export function NativeCopyQueue({queue,blocked,sharedActive}:{queue:CopyQueueState;blocked:boolean;sharedActive:boolean}){
  const {observe,available}=queue;
  useEffect(()=>{if(available)observe();},[observe,available]);
  if(!available)return null;
  const rows=queue.view?.rows??[],head=rows.find(pending),waiting=rows.filter(pending).length;
  const active=rows.some(running),disabled=queue.busy||blocked||!queue.view;
  const observation=queue.busy?"Observation ou dialogue natif en cours…"
    :!queue.view?"File non observée ; actualisez avant une commande."
    :rows.length===0?"Aucune sélection ni opération observée.":"";
  return <article aria-label="File native de copies" className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <h3 className="font-title text-title-md">File de copies — confirmation individuelle</h3>
    <p className={muted+" text-body-sm"}>16 sélections en attente au maximum, valables 2 minutes. Aucun démarrage automatique ni réessai. Choisissez à nouveau les deux chemins dans les fenêtres natives pour chaque ajout, puis confirmez la première sélection avant chaque copie. Une sélection ne constitue pas un transfert ; aucune autorité issue du catalogue.</p>
    <div className="flex flex-wrap gap-gutter-sm">
      <button type="button" className={button} disabled={disabled||waiting>=16} onClick={()=>void queue.pick()}>Ajouter une copie en attente (sélection native)</button>
      <button type="button" className={button} disabled={disabled||active||sharedActive||!head} onClick={()=>head&&void queue.dispatch(head.id)}>Confirmer et démarrer la première copie</button>
      <button type="button" className={button} disabled={queue.busy} onClick={()=>void queue.refresh()}>Actualiser la file</button>
    </div>
    <p role="status" className={queue.busy?undefined:observation?muted:"sr-only"}>{observation}</p>
    {queue.error&&<p role="alert" className="text-light-error dark:text-dark-error">{queue.error}</p>}
    {rows.length>0&&<ul className="flex flex-col gap-gutter-sm">{rows.map(row=><li key={row.id} className="flex flex-wrap justify-between items-center gap-gutter-sm">
      <span role="status">#{row.id} • {labels[row.phase]} • {row.copied_bytes===null?"Progression inconnue":`${bytes(row.copied_bytes)} / ${bytes(row.total_bytes)}`}</span>
      {(pending(row)||row.phase==="running")&&<button type="button" className={button} disabled={disabled} onClick={()=>void queue.cancel(row.id)} aria-label={(pending(row)?"Retirer la sélection":"Demander annulation de la copie")+` #${row.id}`}>{pending(row)?"Retirer":"Demander annulation"}</button>}
    </li>)}</ul>}
  </article>;
}
