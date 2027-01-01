import {useEffect} from "react";
import {pending,running} from "./fileForgeQueueApi";
import type {CopyQueueState} from "./useCopyQueue";
import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {formatDisplayBytes} from "./displayFormatting";
import {nativeQueueLabels} from "./nativeTransferAuxLocale";
const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40 focus-visible:outline focus-visible:outline-2";
export function NativeCopyQueue({queue,blocked,sharedActive,locale=DEFAULT_LOCALE}:{queue:CopyQueueState;blocked:boolean;sharedActive:boolean;locale?:DisplayLocale}){
  const {observe,available}=queue;
  useEffect(()=>{if(available)observe();},[observe,available]);
  if(!available)return null;
  const {text:t,phase:labels}=nativeQueueLabels(locale);
  const rows=queue.view?.rows??[],head=rows.find(pending),waiting=rows.filter(pending).length;
  const active=rows.some(running),disabled=queue.busy||blocked||!queue.view;
  const observation=queue.busy?t.busy
    :!queue.view?t.unobserved
    :rows.length===0?t.empty:"";
  return <article aria-label={t.aria} className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <h3 className="font-title text-title-md">{t.title}</h3>
    <p className={muted+" text-body-sm"}>{t.description}</p>
    <div className="flex flex-wrap gap-gutter-sm">
      <button type="button" className={button} disabled={disabled||waiting>=16} onClick={()=>void queue.pick()}>{t.pick}</button>
      <button type="button" className={button} disabled={disabled||active||sharedActive||!head} onClick={()=>head&&void queue.dispatch(head.id)}>{t.dispatch}</button>
      <button type="button" className={button} disabled={queue.busy} onClick={()=>void queue.refresh()}>{t.refresh}</button>
    </div>
    <p role="status" className={queue.busy?undefined:observation?muted:"sr-only"}>{observation}</p>
    {queue.error&&<p role="alert" className="text-light-error dark:text-dark-error">{queue.error}</p>}
    {rows.length>0&&<ul className="flex flex-col gap-gutter-sm">{rows.map(row=><li key={row.id} className="flex flex-wrap justify-between items-center gap-gutter-sm">
      <span role="status">#{row.id} • {labels[row.phase]} • {row.copied_bytes===null?t.unknown:`${formatDisplayBytes(row.copied_bytes,locale)} / ${formatDisplayBytes(row.total_bytes,locale)}`}</span>
      {(pending(row)||row.phase==="running")&&<button type="button" className={button} disabled={disabled} onClick={()=>void queue.cancel(row.id)} aria-label={(pending(row)?t.removeAria:t.cancelAria)+` #${row.id}`}>{pending(row)?t.remove:t.cancel}</button>}
    </li>)}</ul>}
  </article>;
}
