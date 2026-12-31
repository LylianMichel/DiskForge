import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {formatDisplayBytes,formatDisplayNumber} from "./displayFormatting";
import {nativeScreenLabels} from "./nativeScreenLocale";
import {nativeCapacityLabels} from "./nativeCapacityLocale";
import {nativeCacheLabels} from "./nativeCacheLocale";
import {nativeScanLabels} from "./nativeScanLocale";
import {StorageTypeLibrary} from "./StorageTypeLibrary";
import {StorageDashboardPanels} from "./StorageDashboardPanels";
import {DashboardObservationTime,DashboardReportTime} from "./DashboardObservationTime";
import {NativeVolumeBrowser} from "./NativeVolumeBrowser";
import { NativeFileForge } from "./NativeFileForge";
import { NativeGames } from "./NativeGames";
import { NativeTransfer, NativeTransferCopyPanel, NativeTransferHistory } from "./NativeTransfer";
import { NativeReports } from "./NativeReports";
import { NativeFileForgeSearch } from "./NativeFileForgeSearch";
import { useEffect, useState } from "react";
import { AlertOctagon, Database, Clock, Save, Trash2, FolderOpen, HardDrive, RefreshCw, ScanLine, Sun } from "lucide-react";
import type { NativeVolume } from "./nativeApi";
import type { NativeState } from "./useNative";
import { NativeFileTable, NativeTreemap } from "./NativeVisualization";
import { NativeDuplicates } from "./NativeDuplicates";
import type { Page, Theme } from "./viewState";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const mono="font-mono text-mono-sm tabular-nums";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
function StatusError({message,locale=DEFAULT_LOCALE}:{message:string;locale?:DisplayLocale}) {
  return <div role="alert" className="flex items-start gap-gutter-md rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-lg text-light-on-error-container dark:text-dark-on-error-container"><AlertOctagon className="w-5 h-5 shrink-0" aria-hidden="true"/><div><h2 className="font-title text-title-md">{nativeScanLabels(locale).error}</h2><p className="text-body-sm break-all">{message}</p></div></div>;
}
export function ScanPanel({state,explorer,locale=DEFAULT_LOCALE}:{state:NativeState;explorer:boolean;locale?:DisplayLocale}) {
  const t=nativeScanLabels(locale);
  const {scan,report,choosing,cancelling,active,scanError,pollError,choose,cancel,retryScan}=state;
  const filtered=report?.entries??[];
  return <section lang={safeDisplayLocale(locale)} aria-label={t.aria} className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <header className="flex items-center justify-between gap-gutter-md flex-wrap">
      <div>
        <h2 className="font-headline text-headline-md">{t.title}</h2>
        <p className={"text-body-sm "+muted}>{t.readOnly}</p>
      </div>
      <div className="flex gap-gutter-sm">
        <button type="button" className={button} disabled={choosing||active||state.cacheBusy||state.duplicateBusy||state.fileForge.busy} onClick={()=>void choose()}><FolderOpen className="w-4 h-4" aria-hidden="true"/>{choosing?t.selecting:t.choose}</button>
        {active&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>{cancelling?t.cancelling:t.cancel}</button>}
      </div>
    </header>
    {scanError&&<StatusError message={scanError} locale={locale}/>}
    {pollError&&<button type="button" className={secondary+" self-start"} onClick={retryScan}>{t.refresh}</button>}
    {scan&&<div className={surface+" p-gutter-md"} aria-live="polite">
      <p className="font-title text-title-md">{report?t[report.status]:t.started}</p>
      <p className={mono+" break-all"}>{scan.root}</p>
      {report&&(!report.complete||report.status!=="completed")&&<p className="text-label-lg text-light-warning dark:text-dark-warning">{t.partial}</p>}
    </div>}
    {!scan&&!choosing&&<p className={"text-body-md "+muted}>{t.none}</p>}
    {report&&<>
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-gutter-md">
        {[["entries",t.entries,formatDisplayNumber(report.entry_count,locale)],["files",t.files,formatDisplayNumber(report.file_count,locale)],["logical",t.logical,formatDisplayBytes(report.logical_bytes,locale)],["allocated",t.allocated,formatDisplayBytes(report.allocated_bytes,locale)]].map(([key,label,value])=><article key={key} className={surface+" p-gutter-md"}><p className={"uppercase text-label-sm "+muted}>{label}</p><p className="font-display text-headline-lg tabular-nums">{value}</p></article>)}
      </div>
      <div className={surface+" overflow-auto"}>
        <div className="p-gutter-md flex items-center justify-between gap-gutter-sm">
          <h3 className="font-title text-title-md">{t.received} ({report.entries.length})</h3>
        </div>
        <p className={"px-gutter-md pb-gutter-sm text-body-sm "+muted}>{t.sample} {explorer&&t.search}</p>
        <table className="w-full text-body-sm text-left"><thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low"><tr><th className="p-gutter-md">{t.path}</th><th className="p-gutter-md">{t.type}</th><th className="p-gutter-md">{t.size}</th></tr></thead>
          <tbody>{filtered.map((entry,i)=><tr key={entry.path+"-"+i} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className={mono+" p-gutter-md break-all"}>{entry.path}</td><td className="p-gutter-md">{entry.kind}</td><td className={mono+" p-gutter-md whitespace-nowrap"}>{formatDisplayBytes(entry.size,locale)}</td></tr>)}</tbody>
        </table>
        {filtered.length===0&&<p className={"p-gutter-md text-body-sm "+muted}>{t.empty}</p>}
      </div>
      <div className={surface+" p-gutter-md"}>
        <h3 className="font-title text-title-md">{t.issues} ({report.issue_count})</h3>
        <p className={"text-body-sm "+muted}>{t.examples} {report.issues.length}</p>
        {report.issues.map((issue,i)=><p key={i} className={mono+" break-all mt-gutter-xs text-light-warning dark:text-dark-warning"}>{issue.kind} : {issue.path}</p>)}
      </div>
    </>}
  </section>;
}
export function VolumeCard({volume,locale=DEFAULT_LOCALE}:{volume:NativeVolume;locale?:DisplayLocale}) {
  const t=nativeCapacityLabels(locale);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const total=volume.total_bytes,free=volume.free_bytes;
  const used=total!==null&&free!==null&&total>=free&&free>=0?total-free:null;
  const percent=total!==null&&total>0&&used!==null?used/total*100:null;
  return <article data-native-volume={volume.id} className={surface+" p-gutter-lg flex flex-col justify-between gap-gutter-lg"}>
    <header className="flex items-start justify-between gap-gutter-md">
      <div className="flex items-center gap-gutter-md">
        <span className="w-10 h-10 rounded bg-light-primary-container dark:bg-dark-primary-container text-accent flex items-center justify-center font-mono font-bold"><HardDrive className="w-5 h-5" aria-hidden="true"/></span>
        <div className="min-w-0"><h2 className="font-title text-title-md break-all">{volume.name||volume.root}</h2><p className={mono+" "+muted+" break-all"}>{volume.root} • {volume.filesystem??t.unknownFilesystem} • {volume.kind??t.unknownMedium}</p></div>
      </div>
      {percent!==null&&<span className={"px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm "+(percent>80?"text-light-warning dark:text-dark-warning":"text-light-success dark:text-dark-success")}>{formatDisplayNumber(percent,locale,{maximumFractionDigits:1})} %</span>}
    </header>
    <div className="flex flex-col gap-gutter-sm">
      <div className={"flex justify-between gap-gutter-md "+mono}><span>{used===null?t.usageUnavailable:bytes(used)+t.usedSuffix}</span><span>{free===null?t.freeUnavailable:bytes(free)+t.freeSuffix} / {bytes(total)}</span></div>
      {percent!==null&&<div className="w-full h-2.5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden" role="progressbar" aria-label={t.occupancy} aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}><div className="h-full bg-accent" style={{width:percent+"%"}}/></div>}
      <p className={mono+" "+muted}>{volume.removable===null?t.unknownDrive:volume.removable?t.removable:t.fixed}</p>
    </div>
    <footer className={"flex items-center justify-between gap-gutter-md pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant text-label-sm "+muted}>{t.smartUnavailable} <a href="#/explorateur" className={secondary}>{t.openExplorer}</a></footer>
  </article>;
}
export function DrivePanel({state,locale=DEFAULT_LOCALE}:{state:NativeState;locale?:DisplayLocale}) {
  const t=nativeCapacityLabels(locale);
  const [filter,setFilter]=useState("all");
  const volumes=state.volumes??[];
  const filters=[["all",t.all],["fixed",t.nonRemovable],["removable",t.removableFilter],["unknown",t.unknownRemovability]] as const;
  const matches=(volume:NativeVolume,key:string)=>key==="all"||(key==="fixed"&&volume.removable===false)||(key==="removable"&&volume.removable===true)||(key==="unknown"&&volume.removable===null);
  const shown=volumes.filter(volume=>matches(volume,filter));
  return <>
    <div className="flex flex-wrap items-center justify-between gap-gutter-md">
      <div className="flex flex-wrap gap-gutter-sm" role="group" aria-label={t.filters}>{filters.map(([id,label])=><button type="button" key={id} aria-pressed={filter===id} className={filter===id?button:secondary} onClick={()=>setFilter(id)}>{label} ({state.volumes===null?"—":volumes.filter(v=>matches(v,id)).length})</button>)}</div>
      <span className={"text-label-sm "+muted}>{t.localInventory}</span>
    </div>
    {state.volumeLoading&&<p role="status" className={mono+" "+muted}>{t.loading}</p>}
    {state.volumeError&&<StatusError message={state.volumeError} locale={locale}/>}
    {!state.volumeLoading&&!state.volumeError&&state.volumes!==null&&shown.length===0&&<p className={surface+" p-gutter-lg text-body-md "+muted}>{volumes.length===0?t.none:t.noMatch}</p>}
    {!state.volumeError&&<section className="grid grid-cols-1 lg:grid-cols-2 gap-gutter-lg items-stretch">{shown.map(volume=><VolumeCard key={volume.id} volume={volume} locale={locale}/>)}</section>}
  </>;
}
export function Capacity({state,locale=DEFAULT_LOCALE}:{state:NativeState;locale?:DisplayLocale}) {
  const t=nativeCapacityLabels(locale);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const vols=state.volumes;
  const sum=(field:"total_bytes"|"free_bytes")=>{
    if(!vols?.length||!vols.every(v=>Number.isSafeInteger(v[field])&&v[field]!>=0))return null;
    const value=vols.reduce((n,v)=>n+v[field]!,0);
    return Number.isSafeInteger(value)?value:null;
  };
  const total=sum("total_bytes"),free=sum("free_bytes");
  const occupied=total!==null&&free!==null&&total>=free?total-free:null;
  const duplicateMeasured=!!(state.duplicate?.complete&&state.duplicate.scan_id===state.report?.scan_id&&state.duplicate.status==="completed");
  const volumeDate=<DashboardObservationTime locale={locale} label={t.received} value={vols===null?null:state.volumeReceivedAt}/>;
  const cards=[
    {key:nativeCapacityLabels("fr").total,label:t.total,value:bytes(total),time:volumeDate},
    {key:nativeCapacityLabels("fr").occupied,label:t.occupied,value:bytes(occupied),time:volumeDate},
    {key:nativeCapacityLabels("fr").free,label:t.free,value:bytes(free),time:volumeDate},
    {key:nativeCapacityLabels("fr").detected,label:t.detected,value:vols===null?t.unmeasured:String(vols.length),time:volumeDate},
    {key:nativeCapacityLabels("fr").scanned,label:t.scanned,value:state.report===null?t.unmeasured:formatDisplayNumber(state.report.file_count,locale),time:<DashboardReportTime locale={locale} report={state.report} receivedAt={state.reportReceivedAt}/>},
    {key:nativeCapacityLabels("fr").duplicateGroups,label:t.duplicateGroups,value:duplicateMeasured?formatDisplayNumber(state.duplicate!.group_count,locale):t.unmeasured,time:<DashboardObservationTime locale={locale} label={t.verification} value={duplicateMeasured?state.duplicateReceivedAt:null}/>}
  ];
  return <section aria-label={t.summary} className="grid grid-cols-2 lg:grid-cols-3 xl:grid-cols-6 gap-gutter-md">{cards.map(({key,label,value,time})=><article key={key} className={surface+" p-gutter-md flex flex-col gap-gutter-sm"}><div className="flex items-center justify-between gap-gutter-xs"><span className={"uppercase text-label-sm "+muted}>{label}</span><Database className="w-4 h-4 text-accent" aria-hidden="true"/></div><p className="font-display text-headline-lg tabular-nums break-words">{value}</p>{time}</article>)}</section>;
}
export function scanAge(timestamp:number|null|undefined,now:number,locale:DisplayLocale=DEFAULT_LOCALE):string {
  const t=nativeCacheLabels(locale);
  if(timestamp===null||timestamp===undefined||!Number.isFinite(timestamp))return t.unknownDate;
  const elapsed=Math.floor(now/1000)-timestamp;
  if(elapsed<0)return t.futureDate;
  if(elapsed<60)return t.justNow;
  if(elapsed<3600)return t.age(Math.floor(elapsed/60), "min");
  if(elapsed<86400)return t.age(Math.floor(elapsed/3600), "h");
  return t.age(Math.floor(elapsed/86400), "d");
}
export function CachePanel({state,locale=DEFAULT_LOCALE}:{state:NativeState;locale?:DisplayLocale}) {
  const t=nativeCacheLabels(locale);
  const [,setClockTick]=useState(0);
  useEffect(()=>{const timer=window.setInterval(()=>setClockTick(tick=>tick+1),60000);return()=>window.clearInterval(timer);},[]);
  // Re-evaluate the clock when a fresh report renders, not only on the next timer tick.
  const now=Date.now();
  const report=state.report;
  const disabled=state.choosing||state.active||state.cacheBusy||state.duplicateBusy||state.fileForge.busy;
  return <section lang={safeDisplayLocale(locale)} aria-label={t.aria} className={surface+" p-gutter-md flex flex-col gap-gutter-sm"}>
    <div className="flex items-center justify-between flex-wrap gap-gutter-md">
      <div className="flex gap-gutter-sm items-start"><Clock className="w-5 h-5 text-accent shrink-0" aria-hidden="true"/><div>
        <h2 className="font-title text-title-md">{t.lastScan}{scanAge(report?.scanned_at,now,locale)}</h2>
        <p className={mono+" "+muted}>{report?.scanned_at!=null?new Date(report.scanned_at*1000).toLocaleString(safeDisplayLocale(locale)==="en"?"en-GB":"fr-FR"):t.noTimestamp}{report?.cached?t.cachedSuffix:""}</p>
      </div></div>
      <div className="flex flex-wrap gap-gutter-sm">
        <button type="button" className={secondary+" inline-flex items-center gap-gutter-xs"} disabled={disabled||!report?.complete||report.status!=="completed"} onClick={()=>void state.cacheAction("save")}><Save className="w-4 h-4 text-accent"/>{t.save}</button>
        <button type="button" className={secondary} disabled={disabled} onClick={()=>void state.cacheAction("load")}>{t.load}</button>
        <button type="button" className={secondary+" inline-flex items-center gap-gutter-xs"} disabled={disabled} onClick={()=>void state.cacheAction("clear")}><Trash2 className="w-4 h-4"/>{t.clear}</button>
      </div>
    </div>
    <p className={muted+" text-body-sm"}>{t.description}</p>
    {report?.cached&&<p className="text-light-warning dark:text-dark-warning font-medium text-body-sm">{t.stale}</p>}
    {state.cacheBusy&&<p role="status" className={muted}>{t.busy}</p>}
    {state.cacheMessage&&<p role="status" className="text-light-success dark:text-dark-success">{state.cacheMessage}</p>}
    {state.cacheError&&<StatusError message={state.cacheError} locale={locale}/>}
  </section>;
}
export function NativeScreen({page,theme,toggleTheme,state,locale=DEFAULT_LOCALE}:{page:Page;theme:Theme;toggleTheme:()=>void;state:NativeState;locale?:DisplayLocale}) {
  const {titles,text:t}=nativeScreenLabels(locale);
  const scanSupported=page==="dashboard"||page==="disques"||page==="explorateur"||page==="treemap"||page==="fichiers-volumineux"||page==="doublons";
  const supported=scanSupported||page==="transfert"||page==="historique"||page==="jeux"||page==="rapports";
  return <div className="flex-1 flex flex-col min-w-0">
    <header className="h-14 px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md">
      <div className="flex items-center gap-gutter-md min-w-0"><h1 className="font-headline text-headline-md">{titles[page]}</h1><span className={"inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-label-sm "+muted}>{supported?t.nativeData:t.unavailable}</span></div>
      <div className="flex gap-gutter-sm items-center">
        <button id="theme-toggle" type="button" aria-label={t.toggleTheme} className={secondary+" inline-flex items-center gap-gutter-xs"} onClick={toggleTheme}><Sun className="w-4 h-4 text-accent" aria-hidden="true"/>{theme==="dark"?t.light:t.dark}</button>
        {(page==="treemap"||page==="fichiers-volumineux")&&state.active&&<button type="button" className={secondary} disabled={state.cancelling} onClick={()=>void state.cancel()}>{t.cancelScan}</button>}
        {page==="disques"?<button type="button" className={button} disabled={state.volumeLoading} onClick={()=>void state.refresh()}><RefreshCw className="w-4 h-4" aria-hidden="true"/>{t.refresh}</button>:scanSupported?<button type="button" className={button} disabled={state.active||state.choosing||state.cacheBusy||state.duplicateBusy} onClick={()=>void state.choose()}><ScanLine className="w-4 h-4" aria-hidden="true"/>{state.report&&state.report.status!=="running"?t.refreshScan:t.analyzeFolder}</button>:null}
      </div>
    </header>
    <main className="flex-1 p-gutter-xl flex flex-col gap-gutter-xl">
      {scanSupported&&page!=="disques"&&<CachePanel state={state} locale={locale}/>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.scanError&&<StatusError message={state.scanError} locale={locale}/>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.pollError&&<button type="button" className={secondary+" self-start"} onClick={state.retryScan}>{t.refreshReport}</button>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.active&&!state.report&&<p role="status" className={muted}>{t.scanStarted}</p>}
      {page!=="explorateur"&&state.fileForge.error&&<p role="alert" className="text-light-error dark:text-dark-error">{state.fileForge.error}</p>}
      {page==="dashboard"&&<>{state.volumeError&&<StatusError message={state.volumeError} locale={locale}/>}<StorageDashboardPanels locale={locale} state={state} capacity={<Capacity state={state} locale={locale}/>} volumeCards={(state.volumes??[]).slice(0,6).map(volume=><VolumeCard key={volume.id} volume={volume} locale={locale}/>)}/><ScanPanel state={state} explorer={false} locale={locale}/></>}
      {page==="disques"&&<><NativeVolumeBrowser locale={locale} session={state.volumeBrowser} choose={state.chooseVolume} blocked={state.active||state.choosing||state.duplicateBusy||state.cacheBusy||state.fileForge.busy} showCatalog={false}/><DrivePanel state={state} locale={locale}/></>}
      {page==="explorateur"&&<><NativeVolumeBrowser locale={locale} session={state.volumeBrowser} choose={state.chooseVolume} blocked={state.active||state.choosing||state.duplicateBusy||state.cacheBusy||state.fileForge.busy} showCatalog copyIntentAvailable={Boolean(state.fileForge.api&&state.transfer.available)}/>
      {state.fileForge.selection&&!state.fileForge.busy&&state.transferApi?.fileForgeSearchApi&&typeof state.transferApi.fileForgeSearchApi==="object"&&<NativeFileForgeSearch locale={locale} key={state.fileForge.selection.root_id} api={state.transferApi.fileForgeSearchApi} rootId={state.fileForge.selection.root_id} report={state.report}/>}
      <NativeFileForge locale={locale} session={state.fileForge} copyIntentAvailable={Boolean(state.fileForge.api&&state.transfer.available)}/>{state.fileForge.api&&state.transfer.available&&<NativeTransferCopyPanel locale={locale} transfer={state.transfer} origin="fileforge" blocked={state.fileForge.busy||state.choosing}/>}<StorageTypeLibrary locale={locale} report={state.report}/><ScanPanel state={state} explorer locale={locale}/><NativeFileTable locale={locale} key={state.report?.scan_id??0} state={state}/></>}
      {page==="treemap"&&<NativeTreemap locale={locale} key={state.report?.scan_id??0} report={state.report} fileForge={state.fileForge}/>}
      {page==="fichiers-volumineux"&&<NativeFileTable locale={locale} key={state.report?.scan_id??0} state={state} largeOnly/>}
      {page==="doublons"&&<NativeDuplicates locale={locale} key={state.report?.scan_id??0} state={state}/>}
      {page==="transfert"&&<NativeTransfer locale={locale} api={state.transferApi} transfer={state.transfer}/>}
      {page==="historique"&&<NativeTransferHistory locale={locale} api={state.transferApi}/>}
      {page==="jeux"&&<NativeGames locale={locale} api={state.transferApi}/>}
      {page==="rapports"&&<NativeReports locale={locale} api={state.reportsApi}/>}
      {!supported&&<section className={surface+" p-gutter-xl flex flex-col gap-gutter-md items-center text-center"}><HardDrive className="w-10 h-10 text-accent" aria-hidden="true"/><h2 className="font-headline text-headline-md">{t.nativeUnavailable}</h2><p className={"text-body-md "+muted}>{t.previewOnly}</p><a className={button} href="#/explorateur">{t.backExplorer}</a></section>}
    </main>
    <footer className="sticky bottom-0 flex flex-wrap items-center justify-between gap-gutter-sm px-gutter-lg py-gutter-xs border-t border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-label={t.footer}>
      <span>{t.nativeMode}{state.active?t.scanning:state.report?.cached?t.cached:state.report?t.observed:t.none}</span><span>{t.localActions}</span>
    </footer>
  </div>;
}
