import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {formatDisplayBytes} from "./displayFormatting";
import {transferHistoryLabels} from "./transferHistoryLocale";
import {nativeTransferCopyLabels} from "./nativeTransferCopyLocale";
import {NativeCopyQueue} from "./NativeCopyQueue";
import {NativeTransferPauseControls} from "./NativeTransferPauseControls";
import {NativeSyncForgePreview} from "./NativeSyncForgePreview";
import {localSyncPreviewApiFor} from "./localSyncPreviewApi";
import {useEffect,useState} from "react";
import type {NativeTransferState} from "./useTransfer";
import {ArrowRight,ShieldCheck,FolderSync,Loader2,RefreshCw} from "lucide-react";
import {errorText,type NativeApi,type TransferRecord} from "./nativeApi";
import {NativeDirectoryComparison} from "./NativeDirectoryComparison";
import {directoryComparisonApiFor} from "./directoryComparisonApi";
const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
// Historical journal rows may predate native path display validation.
function showLiteral(value:string):string {
  return value.replace(/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/g, c => "\\u{"+c.codePointAt(0)!.toString(16)+"}");
}
function TransferDetails({job,locale=DEFAULT_LOCALE}:{job:TransferRecord;locale?:DisplayLocale}) {
  const {text:t,status:statusLabel}=transferHistoryLabels(locale);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const percent=job.total_bytes>0?Math.min(100,Math.max(0,Math.floor(job.copied_bytes/job.total_bytes*100))):job.status==="published"?100:0;
  return <article className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <div className="grid grid-cols-1 lg:grid-cols-11 gap-gutter-md items-center"><div className="lg:col-span-5"><p className={muted+" uppercase text-label-sm"}>{t.source}</p><p className="font-mono break-all">{showLiteral(job.source)}</p></div><ArrowRight className="lg:col-span-1 text-accent w-6 h-6"/><div className="lg:col-span-5"><p className="text-accent uppercase text-label-sm">{t.destination}</p><p className="font-mono break-all">{showLiteral(job.destination)}</p></div></div>
    <div><p className="font-title text-title-md" role="status">#{job.id} • {statusLabel[job.status]}</p><p className={muted+" text-body-sm"}>{bytes(job.copied_bytes)} / {bytes(job.total_bytes)} {t.copied}</p><progress className="w-full h-2 accent-accent" value={percent} max={100} aria-label={t.bytesCopied}/></div>
    {job.partial_name&&<p className={muted+" text-body-sm break-all"}>{t.partial}{showLiteral(job.partial_name)}{t.partialWarning}</p>}
    {job.sha256&&<p className="font-mono text-mono-sm break-all">SHA-256 : {job.sha256}</p>}
    {job.error&&<p role="alert" className="text-light-error dark:text-dark-error break-all">{showLiteral(job.error)}</p>}
    {job.status==="published"&&<p className="text-light-success dark:text-dark-success">{t.publishedNote}</p>}
  </article>;
}
/** One copy panel, same NativeTransferState instance on both routes. */
export function NativeTransferCopyPanel({transfer,origin,blocked=false,locale=DEFAULT_LOCALE}:{transfer:NativeTransferState;origin:"fileforge"|"transfer";blocked?:boolean;locale?:DisplayLocale}) {
  const {job,busy,active,cancelling,directoryBusy,syncBusy,error,notice,unconfirmedAttempt,available,distinctAvailable,canCancel,observe,choose,cancel,refresh}=transfer;
  useEffect(()=>{observe();},[observe]);
  const fileforge=origin==="fileforge";
  const t=nativeTransferCopyLabels(locale);
  return <section id={fileforge?"fileforge-native-copy":undefined} tabIndex={fileforge?-1:undefined} aria-label={fileforge?t.fileforgeAria:t.transferAria} lang={safeDisplayLocale(locale)} className="flex flex-col gap-gutter-lg">
    <article className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}><div className="flex items-start gap-gutter-md"><ShieldCheck className="w-8 h-8 text-accent shrink-0"/><div><h2 className="font-headline text-headline-md">{fileforge?t.fileforgeTitle:t.transferTitle}</h2><p className={muted+" text-body-md"}>{t.description}</p>{fileforge&&<p className={muted+" text-body-sm"}>{t.fileforgeDescription}</p>}</div></div>
    <div className="flex flex-wrap gap-gutter-sm"><button type="button" className={button} disabled={!available||busy||active||cancelling||directoryBusy||syncBusy||blocked||transfer.queue.busy||transfer.queue.active} onClick={()=>void choose()}><FolderSync className="w-4 h-4"/>{fileforge?t.fileforgeChoose:t.transferChoose}</button>{!fileforge&&distinctAvailable&&<button type="button" className={secondary} disabled={busy||active||cancelling||directoryBusy||syncBusy||blocked||transfer.queue.busy||transfer.queue.active} onClick={()=>void choose(true)}>{t.distinct}</button>}{active&&<button type="button" className={secondary} disabled={cancelling||!canCancel||job?.phase==="publishing"} onClick={()=>void cancel()}>{cancelling?t.cancelling:t.cancel}</button>}<button type="button" className={secondary} disabled={busy||cancelling} onClick={refresh}>{t.refresh}</button>{fileforge&&<a href="#/transfert" className={secondary}>{t.follow}</a>}<a href="#/historique" className={secondary}>{t.history}</a></div>
    <NativeTransferPauseControls transfer={transfer} locale={locale}/>
    {busy&&<p role="status" className="flex gap-gutter-sm"><Loader2 className="w-4 h-4 animate-spin"/>{t.busy}</p>}
    {active&&job?.phase!=="paused"&&<p role="status" className={muted}>{t.active}</p>}
    {notice&&<p role="status" className={muted}>{notice}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error">{showLiteral(error)}</p>}</article>
    <NativeCopyQueue locale={locale} queue={transfer.queue} blocked={busy||cancelling||directoryBusy||syncBusy||blocked} sharedActive={active}/>
    {job&&<>{unconfirmedAttempt&&<p className={muted+" text-body-sm"}>{t.last}</p>}<TransferDetails job={job} locale={locale}/></>}
  </section>;
}
export function NativeTransfer({api,transfer,locale=DEFAULT_LOCALE}:{api:NativeApi|null;transfer:NativeTransferState;locale?:DisplayLocale}) {
  return <section aria-label={nativeTransferCopyLabels(locale).transferSection} className="flex flex-col gap-gutter-lg">
    <NativeTransferCopyPanel locale={locale} transfer={transfer} origin="transfer"/>
    <NativeDirectoryComparison locale={locale} api={directoryComparisonApiFor(api)} disabled={transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy||transfer.queue.busy||transfer.queue.active} onBusyChange={transfer.comparisonBusy}/>
    <NativeSyncForgePreview api={localSyncPreviewApiFor(api)} disabled={transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy||transfer.queue.busy||transfer.queue.active} onBusyChange={transfer.previewBusy}/>
  </section>;
}
export function NativeTransferHistory({api,locale=DEFAULT_LOCALE}:{api:NativeApi|null;locale?:DisplayLocale}) {
  const {text:t}=transferHistoryLabels(locale);
  const [rows,setRows]=useState<TransferRecord[]|null>(null),[error,setError]=useState(""),[retry,setRetry]=useState(0);
  useEffect(()=>{if(!api?.transferHistory)return;let stopped=false;setError("");api.transferHistory().then(value=>{if(!stopped)setRows(value);}).catch(e=>{if(!stopped)setError(errorText(e));});return()=>{stopped=true;};},[api,retry]);
  return <section aria-label={t.history} className="flex flex-col gap-gutter-sm [&>article]:gap-gutter-sm [&>article]:p-gutter-md"><article className={surface+" p-gutter-md flex flex-wrap justify-between items-center gap-gutter-sm"}><div><h2 className="font-headline text-headline-md">{t.local}</h2><p className={muted+" text-body-sm"}>{t.description}</p></div><button type="button" className={button} onClick={()=>setRetry(v=>v+1)}><RefreshCw className="w-4 h-4"/>{t.refresh}</button></article>{error&&<p role="alert">{error}</p>}{rows?.length===0&&<p className={muted}>{t.empty}</p>}{rows?.map(job=><TransferDetails locale={locale} key={job.id} job={job}/>)}</section>;
}
