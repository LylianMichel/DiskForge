import {storageTone} from "./storageVisuals";
import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {nativeFileTableLabels} from "./nativeFileTableLocale";
import {formatDisplayBytes,formatDisplayNumber,formatDisplayDate} from "./displayFormatting";
import {treemapMessage,type TreemapMessageKey} from "./treemapLocale";
import type { NativeFileForge } from "./useFileForge";
import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { ArrowDownUp, ChevronLeft, ChevronRight, Crosshair, FolderTree } from "lucide-react";
import { errorText, type FilePage, type FileSort, type FileFilters, type ScanSnapshot, type VisualBlock } from "./nativeApi";
import type { NativeState } from "./useNative";

const surface = "rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted = "text-light-on-surface-variant dark:text-dark-on-surface-variant";
const secondary = "px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
const fieldClass = "rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant text-body-sm px-gutter-sm py-gutter-xs w-full placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant";
const primary = "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg";
type Rectangle = { block: VisualBlock; index: number; x: number; y: number; w: number; h: number };

// Recursive binary partition: areas reflect the proportions of measured bytes.
export function layoutTreemap(blocks: VisualBlock[]): Rectangle[] {
  const values = blocks.map((block, index) => ({block,index,weight:block.logical_bytes??0}))
    .filter(b => Number.isSafeInteger(b.weight) && b.weight > 0);
  const sum = values.reduce((n,b)=>n+b.weight,0);
  if (!Number.isSafeInteger(sum) || sum<=0) return [];
  const rectangles: Rectangle[] = [];
  function split(rows: typeof values,x:number,y:number,w:number,h:number,total:number) {
    if (rows.length === 1) {
      rectangles.push({block:rows[0].block,index:rows[0].index,x,y,w,h});
      return;
    }
    let count=1, first=rows[0].weight;
    while(count < rows.length-1 && first + rows[count].weight/2 < total/2) first += rows[count++].weight;
    const ratio=first/total;
    if(w >= h) {
      split(rows.slice(0,count),x,y,w*ratio,h,first);
      split(rows.slice(count),x+w*ratio,y,w*(1-ratio),h,total-first);
    } else {
      split(rows.slice(0,count),x,y,w,h*ratio,first);
      split(rows.slice(count),x,y+h*ratio,w,h*(1-ratio),total-first);
    }
  }
  split(values,0,0,100,100,sum);
  return rectangles;
}

function TerminalNotice({report,locale=DEFAULT_LOCALE}: {report:ScanSnapshot;locale?:DisplayLocale}) {
  const t=(key:TreemapMessageKey)=>treemapMessage(locale,key);
  return <div className={surface+" p-gutter-md text-body-sm"}>
    <p className="font-mono break-all">{report.root}</p>
    {!report.complete&&<p className="text-light-warning dark:text-dark-warning font-medium">{t("partial")}</p>}
    <p className={muted}>{t("logicalOnly")}</p>
  </div>;
}

export function NativeTreemap({report,fileForge,locale=DEFAULT_LOCALE}: {report:ScanSnapshot|null;fileForge?:NativeFileForge;locale?:DisplayLocale}) {
  const t=(key:TreemapMessageKey)=>treemapMessage(locale,key);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const [mode,setMode]=useState<"folders"|"types">("folders");
  const [selection,setSelection]=useState<{report:ScanSnapshot;index:number}|null>(null);
  // An index identifies a block only within the exact observed report.
  const selected=selection?.report===report?selection.index:null;
  if(selection!==null&&selection.report!==report)setSelection(null);
  const blocks=report?.visualization?.[mode]??[];
  const rectangles=useMemo(()=>layoutTreemap(blocks),[blocks]);
  const total=rectangles.reduce((sum,r)=>sum+(r.block.logical_bytes??0),0);
  const detail=selected===null?null:blocks[selected];
  if (!report || report.status==="running") return <section lang={safeDisplayLocale(locale)} className={surface+" p-gutter-xl min-h-64 flex flex-col gap-gutter-md items-center justify-center text-center"}><FolderTree className="w-10 h-10 text-accent"/><h2 className="font-headline text-headline-md">{report?t("running"):t("noFolder")}</h2><p className={muted}>{t("chooseFolder")}</p></section>;
  if (!report.visualization) return <section lang={safeDisplayLocale(locale)} role="status" className={surface+" p-gutter-xl"}>{t("missingTreemap")}</section>;
  return <section lang={safeDisplayLocale(locale)} className="flex min-w-0 flex-col gap-gutter-md">
    <TerminalNotice report={report} locale={locale}/>
    <div className={surface+" flex items-center justify-between flex-wrap gap-gutter-md px-gutter-lg py-gutter-sm"}>
      <span className="font-mono break-all text-accent">{report.root}</span>
      <div role="group" aria-label={t("groupMode")} className="flex flex-wrap gap-gutter-sm">
        {([["folders","folders"],["types","types"]] as const).map(([id,label])=><button type="button" key={id} aria-pressed={mode===id} className={mode===id?primary:secondary} onClick={()=>{setMode(id);setSelection(null);}}>{t(label)}</button>)}
      </div>
    </div>
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-gutter-lg">
      <div className={surface+" min-w-0 lg:col-span-8 p-gutter-md flex flex-col gap-gutter-sm"}>
        <div className="relative min-h-80 h-96 rounded-md bg-light-surface-container-low dark:bg-dark-surface-container-low overflow-hidden" aria-label={t("knownSizeMap")}>
          {rectangles.map(({block,index,x,y,w,h})=><button key={index} type="button" data-native-block={index} aria-pressed={selected===index} aria-label={block.label+" : "+bytes(block.logical_bytes)} className={"absolute border rounded-sm overflow-hidden p-gutter-sm text-left flex flex-col justify-between hover:border-accent focus-visible:ring-2 focus-visible:ring-accent "+storageTone(index)+" "+(selected===index?"border-accent ring-2 ring-accent":"border-light-outline-variant dark:border-dark-outline-variant")} style={{left:x+"%",top:y+"%",width:w+"%",height:h+"%"}} onClick={()=>setSelection({report,index})}>
            <span className="font-title text-title-md truncate w-full">{block.label}</span><span className="font-mono text-mono-sm whitespace-nowrap">{bytes(block.logical_bytes)}</span>
          </button>)}
          {rectangles.length===0&&<p className={muted+" p-gutter-lg"}>{t("noPositive")}</p>}
        </div>
        <p className={muted+" text-body-sm"}>{t("proportional")}</p>
      </div>
      <aside className={surface+" min-w-0 lg:col-span-4 p-gutter-md flex flex-col gap-gutter-md"}>
        <header className="flex items-center justify-between border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-md"><span className={"uppercase text-label-sm "+muted}>{t("inspector")}</span><Crosshair className="w-4 h-4 text-accent"/></header>
        {detail?<><h2 className="font-headline text-headline-md break-words">{detail.label}</h2><p className={"font-mono break-all "+muted}>{detail.path??t("fileGroup")}</p><dl className="grid grid-cols-2 gap-gutter-md">
          <div className={surface+" p-gutter-sm"}><dt className={muted}>{t("logicalSize")}</dt><dd className="font-mono text-accent">{bytes(detail.logical_bytes)}</dd></div>
          <div className={surface+" p-gutter-sm"}><dt className={muted}>{t("share")}</dt><dd className="font-mono">{detail.logical_bytes!==null&&total>0?formatDisplayNumber(detail.logical_bytes/total*100,locale,{maximumFractionDigits:1})+" %":t("unavailable")}</dd></div>
          <div className={surface+" p-gutter-sm col-span-2"}><dt className={muted}>{t("observedFiles")}</dt><dd className="font-mono">{formatDisplayNumber(detail.file_count,locale)}</dd></div>
        </dl>{fileForge?.api&&mode==="folders"&&detail.path!==null&&selected!==null&&report.complete&&!report.cached&&report.status==="completed"&&<button className={secondary} disabled={fileForge.busy} type="button" onClick={()=>void fileForge.choose({kind:"treemap",scan_id:report.scan_id,block_index:selected})}>{t("openFileForge")}</button>}</>:<p className={muted}>{t("selectBlock")}</p>}
      </aside>
    </div>
    <div className={surface+" overflow-auto"}><table className="w-full text-left text-body-sm"><thead><tr><th className="p-gutter-md">{t("group")}</th><th className="px-gutter-md py-gutter-sm text-right">{t("files")}</th><th className="px-gutter-md py-gutter-sm text-right">{t("logicalSize")}</th></tr></thead><tbody>
      {blocks.map((b,index)=><tr key={index} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="p-gutter-md"><button type="button" className="text-accent hover:underline text-left" onClick={()=>setSelection({report,index})}>{b.label}</button></td><td className="px-gutter-md py-gutter-sm text-right font-mono tabular-nums">{b.file_count}</td><td className="px-gutter-md py-gutter-sm text-right font-mono tabular-nums whitespace-nowrap">{bytes(b.logical_bytes)}</td></tr>)}
    </tbody></table>{blocks.length===0&&<p className={muted+" p-gutter-md"}>{t("noGroup")}</p>}</div>
  </section>;
}

function dateLabel(seconds:number|null,locale:DisplayLocale):string {
  const t=nativeFileTableLabels(locale);
  if(seconds===null) return t.unavailable;
  const date=new Date(seconds*1000);
  return formatDisplayDate(date,locale,{timeZone:"UTC"})??t.unavailable;
}
export function NativeFileTable({state,largeOnly=false,locale=DEFAULT_LOCALE}: {state:NativeState;largeOnly?:boolean;locale?:DisplayLocale}) {
  const t=nativeFileTableLabels(locale);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const report=state.report;
  const [sort,setSort]=useState<FileSort>("size-desc");
  const [applied,setApplied]=useState<FileFilters>({});
  const [filterError,setFilterError]=useState("");
  const [page,setPage]=useState(0);
  const [response,setResponse]=useState<{key:string;value:FilePage}|null>(null);
  const [error,setError]=useState("");
  const [retry,setRetry]=useState(0);
  const resultsHeading=useRef<HTMLHeadingElement>(null);
  // Sort, pagination and retry controls unmount during a new observation.
  // Move only the focused trigger, before the request, never on reply.
  const preserveResultFocus=(trigger:HTMLButtonElement)=>{
    if(document.activeElement===trigger)resultsHeading.current?.focus();
  };
  const scanId=report?.scan_id;
  const ready=!!report&&report.status!=="running"&&report.status!=="failed";
  const requestKey=JSON.stringify([scanId,ready,sort,page,largeOnly,applied,retry]);
  const result=response?.key===requestKey?response.value:null;
  useEffect(()=>{
    let cancelled=false;
    setResponse(null);setError("");
    if(scanId!==undefined&&ready) state.files(scanId,sort,page,largeOnly,applied).then(data=>{
      if(!cancelled) {
        if(data.scan_id!==scanId||data.page!==page) setError("Page reçue pour un autre scan.");
        else setResponse({key:requestKey,value:data});
      }
    }).catch(e=>{if(!cancelled)setError(errorText(e));});
    return()=>{cancelled=true;};
  },[state.files,scanId,ready,sort,page,largeOnly,applied,retry,requestKey]);
  const changeSort=(field:"size"|"path"|"date",trigger:HTMLButtonElement)=>{
    preserveResultFocus(trigger);
    const current=sort.startsWith(field);
    setSort((field+"-"+(current&&sort.endsWith("desc")?"asc":field==="size"||field==="date"?"desc":current?"desc":"asc")) as FileSort);
    setPage(0);
  };
  const applyFilters=(event:FormEvent<HTMLFormElement>)=>{
    event.preventDefault();
    const form=new window.FormData(event.currentTarget);
    const extension=String(form.get("extension")??"").trim();
    const path=String(form.get("path")??"").trim();
    const noExtension=form.get("no_extension")==="on";
    const from=String(form.get("modified_from")??"");
    const until=String(form.get("modified_until")??"");
    const start=from?Date.parse(from+"T00:00:00Z")/1000:undefined;
    const before=until?Date.parse(until+"T00:00:00Z")/1000+86400:undefined;
    if((noExtension&&extension)|| (start!==undefined&&!Number.isSafeInteger(start)) ||
        (before!==undefined&&!Number.isSafeInteger(before)) || (start!==undefined&&before!==undefined&&start>=before)){
      setFilterError("Vérifiez l’extension et la période de modification.");return;
    }
    setFilterError("");setPage(0);
    setApplied({extension:extension||undefined,no_extension:noExtension||undefined,path_contains:path||undefined,modified_from:start,modified_before:before});
  };
  if(!report||!ready) return <section lang={safeDisplayLocale(locale)} className={surface+" p-gutter-xl"}>{report?.status==="running"?t.running:t.noResult}</section>;
  return <section lang={safeDisplayLocale(locale)} className="flex min-w-0 flex-col gap-gutter-md">
    <TerminalNotice report={report} locale={locale}/>
    <form aria-label={t.filters} onSubmit={applyFilters} onReset={()=>{setFilterError("");setPage(0);setApplied({});}} className={surface+" p-gutter-md flex flex-col gap-gutter-md"}>
      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-gutter-md">
        <label className="flex flex-col gap-gutter-xs text-label-sm">{t.path}<input className={fieldClass} type="search" name="path" maxLength={256} placeholder={t.pathPlaceholder}/></label>
        <label className="flex flex-col gap-gutter-xs text-label-sm">{t.extension}<input className={fieldClass} name="extension" maxLength={128} placeholder={t.extensionPlaceholder}/></label>
        <label className="flex flex-col gap-gutter-xs text-label-sm">{t.modifiedFrom}<input className={fieldClass} type="date" name="modified_from" min="1970-01-01" max="9999-12-31"/></label>
        <label className="flex flex-col gap-gutter-xs text-label-sm">{t.modifiedUntil}<input className={fieldClass} type="date" name="modified_until" min="1970-01-01" max="9999-12-31"/></label>
      </div>
      <div className="flex items-center justify-between flex-wrap gap-gutter-md">
        <label className="flex items-center gap-gutter-sm text-body-sm"><input type="checkbox" name="no_extension" className="rounded border-light-outline dark:border-dark-outline text-accent"/>{t.noExtension}</label>
        <div className="flex flex-wrap gap-gutter-sm"><button type="reset" className={secondary}>{t.reset}</button><button type="submit" className={primary}>{t.search}</button></div>
      </div>
      {filterError&&<p role="alert" className="text-light-warning dark:text-dark-warning">{t.filterError}</p>}
      <p className={muted+" text-body-sm"}>{t.filterHelp}</p>
    </form>
    <div className={surface+" overflow-auto"}>
      <div className="p-gutter-md flex flex-wrap items-center justify-between gap-gutter-md"><h2 ref={resultsHeading} tabIndex={-1} className="font-title text-title-md focus-visible:ring-2 focus-visible:ring-accent">{largeOnly?t.large:t.all} {result&&"("+formatDisplayNumber(result.total,locale)+")"}</h2><p className={muted+" text-body-sm"}>{largeOnly?t.largeHelp:t.allHelp}</p></div>
      {error?<div role="alert" className="p-gutter-md text-light-warning dark:text-dark-warning">{error} <button type="button" className={secondary} onClick={event=>{preserveResultFocus(event.currentTarget);setRetry(r=>r+1);}}>{t.retry}</button></div>:!result?<p role="status" className={muted+" p-gutter-md"}>{t.loading}</p>:<>
      <table className="w-full min-w-[34rem] text-left"><thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low"><tr>
        <th className="p-gutter-md" aria-sort={sort==="path-asc"?"ascending":sort==="path-desc"?"descending":"none"}><button type="button" className="inline-flex items-center gap-gutter-xs" onClick={event=>changeSort("path",event.currentTarget)}>{t.filePath} <ArrowDownUp className="w-4 h-4"/></button></th>
        <th className="p-gutter-md" aria-sort={sort==="date-asc"?"ascending":sort==="date-desc"?"descending":"none"}><button type="button" className="inline-flex items-center gap-gutter-xs" onClick={event=>changeSort("date",event.currentTarget)}>{t.modified} <ArrowDownUp className="w-4 h-4"/></button></th>
        <th className="p-gutter-md text-right" aria-sort={sort==="size-asc"?"ascending":sort==="size-desc"?"descending":"none"}><button type="button" className="inline-flex items-center gap-gutter-xs text-accent" onClick={event=>changeSort("size",event.currentTarget)}>{t.size} <ArrowDownUp className="w-4 h-4"/></button></th>
      </tr></thead><tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
        {result.files.map((file,rowIndex)=><tr key={file.path} className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high"><td className="p-gutter-md"><span className="text-body-md font-medium break-all">{file.path.split(/[\\/]/).pop()}</span><p className={"font-mono text-mono-sm break-all "+muted}>{file.path}</p>{state.fileForge.api&&report.complete&&!report.cached&&report.status==="completed"&&<button className={secondary} type="button" disabled={state.fileForge.busy} onClick={()=>void state.fileForge.choose({kind:"file_result",scan_id:report.scan_id,sort,page,large_only:largeOnly,filters:applied,row_index:rowIndex})}>Dossier dans FileForge</button>}</td><td className="p-gutter-md whitespace-nowrap font-mono text-mono-sm">{dateLabel(file.mtime,locale)}</td><td className="p-gutter-md text-right whitespace-nowrap font-mono tabular-nums font-semibold">{bytes(file.size)}</td></tr>)}
      </tbody></table>
      {result.files.length===0&&<p className={muted+" p-gutter-lg"}>{t.empty}</p>}
      <footer className="flex flex-wrap items-center justify-between p-gutter-md gap-gutter-sm">
        <button type="button" className={secondary} disabled={page===0} onClick={event=>{preserveResultFocus(event.currentTarget);setPage(p=>p-1);}} aria-label={t.previous}><ChevronLeft className="w-4 h-4"/></button>
        <span className={muted+" font-mono"}>{t.page} {page+1} / {Math.max(1,Math.ceil(result.total/result.page_size))}</span>
        <button type="button" className={secondary} disabled={(page+1)*result.page_size>=result.total} onClick={event=>{preserveResultFocus(event.currentTarget);setPage(p=>p+1);}} aria-label={t.next}><ChevronRight className="w-4 h-4"/></button>
      </footer></>}
    </div>
  </section>;
}
