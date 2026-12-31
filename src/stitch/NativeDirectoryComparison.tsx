import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {formatDisplayBytes} from "./displayFormatting";
import {nativeDirectoryComparisonLabels} from "./nativeDirectoryComparisonLocale";
import {useEffect,useRef,useState} from "react";
import {FolderCheck,Loader2} from "lucide-react";
import {errorText} from "./nativeApi";
import {checkedDirectoryComparisonReport,type DirectoryComparisonApi,type DirectoryComparisonReport} from "./directoryComparisonApi";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";

export function NativeDirectoryComparison({api,disabled,onBusyChange,locale=DEFAULT_LOCALE}:{api:DirectoryComparisonApi|null;disabled:boolean;onBusyChange:(value:boolean)=>void;locale?:DisplayLocale}) {
  const t=nativeDirectoryComparisonLabels(locale);
  const [busy,setBusy]=useState(false),[cancelling,setCancelling]=useState(false);
  const [report,setReport]=useState<DirectoryComparisonReport|null>(null),[error,setError]=useState(""),[message,setMessage]=useState("");
  const alive=useRef(false),lock=useRef(false),cancelRequested=useRef(false),currentApi=useRef(api);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(lock.current)void currentApi.current?.cancelDirectoryComparison().catch(()=>{});};},[]);
  const compare=async()=>{
    if(!api||disabled||lock.current)return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;setBusy(true);onBusyChange(true);setError("");setMessage("");setReport(null);setCancelling(false);
    try{
      const result=checkedDirectoryComparisonReport(await api.chooseDirectoryComparison());
      if(!alive.current)return;
      if(cancelRequested.current)setMessage("Annulation demandée. Aucun résultat positif affiché.");
      else if(result)setReport(result);
      else setMessage("Sélection ou confirmation annulée. Aucun résultat de vérification.");
    }catch(e){if(alive.current)setError(errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setCancelling(false);}}
  };
  const cancel=async()=>{
    if(!api||!lock.current||cancelling)return;
    cancelRequested.current=true;setCancelling(true);
    try{await api.cancelDirectoryComparison();}
    catch(e){if(alive.current){setError(errorText(e));setCancelling(false);}}
  };
  return <article aria-label={t.aria} lang={safeDisplayLocale(locale)} className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <div className="flex items-start gap-gutter-md"><FolderCheck className="w-8 h-8 text-accent shrink-0"/><div>
      <h2 className="font-headline text-headline-md">{t.heading}</h2>
      <p className={muted+" text-body-md"}>{t.description}</p>
      <p className={muted+" text-body-sm"}>{t.limits}</p>
    </div></div>
    <div className="flex flex-wrap gap-gutter-sm">
      <button type="button" className={button} disabled={!api||disabled||busy} onClick={()=>void compare()}>{t.choose}</button>
      {busy&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>{t.cancel}</button>}
    </div>
    {!api&&<p className={muted}>{t.nativeOnly}</p>}
    {busy&&<p role="status" className="flex gap-gutter-sm"><Loader2 className="w-4 h-4 animate-spin"/>{cancelling?t.cancelling:t.busy}</p>}
    {message&&<p role="status" className={muted}>{message==="Annulation demandée. Aucun résultat positif affiché."?t.cancelled:message==="Sélection ou confirmation annulée. Aucun résultat de vérification."?t.selectionCancelled:message}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error break-all">{t.error}{error}</p>}
    {report&&<div role="status" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md">
      <p className="font-title text-light-success dark:text-dark-success">{t.success}</p>
      <p>{report.entry_count} {report.entry_count===1?t.entry:t.entries} • {report.file_count} {report.file_count===1?t.file:t.files} • {formatDisplayBytes(report.total_bytes,locale)} {t.verified}</p>
      <p className={muted+" text-body-sm"}>{t.resultLimit}</p>
    </div>}
  </article>;
}
