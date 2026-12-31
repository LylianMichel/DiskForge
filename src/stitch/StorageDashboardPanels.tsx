import {ArrowRight,ShieldCheck} from "lucide-react";
import type {VisualBlock} from "./nativeApi";
import {formatDisplayBytes} from "./displayFormatting";
import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {dashboardDisplayMessage,type DashboardDisplayKey} from "./dashboardDisplayLocale";
import {layoutTreemap} from "./NativeVisualization";
import type {NativeState} from "./useNative";
import {STORAGE_SERIES,storageTone} from "./storageVisuals";
import type {ReactNode} from "react";
import {DashboardFavorites,DashboardPersonalization,useDashboardPreferences} from "./DashboardPersonalization";
import {DashboardObservationTime,DashboardReportTime} from "./DashboardObservationTime";
import type {DashboardWidget} from "./dashboardPreferences";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const link="flex shrink-0 items-center gap-gutter-xs text-accent text-label-lg underline-offset-2 hover:underline";
const mono="font-mono text-mono-sm tabular-nums";
function PanelTitle({title,description,route,linkLabel,locale=DEFAULT_LOCALE}:{title:string;description:string;route?:string;linkLabel?:string;locale?:DisplayLocale}){
  return <header className="flex items-start justify-between gap-x-gutter-sm gap-y-gutter-xs flex-wrap"><div className="min-w-0 flex-1"><h2 className="font-headline text-headline-md">{title}</h2><p className={muted+" text-body-sm"}>{description}</p></div>{route&&<a href={route} className={link}>{linkLabel??dashboardDisplayMessage(locale,"view")}<ArrowRight className="w-4 h-4" aria-hidden="true"/></a>}</header>;
}
function knownPositive(rows:VisualBlock[]){return rows.filter(r=>Number.isSafeInteger(r.logical_bytes)&&r.logical_bytes!>0);}
function totalKnown(rows:VisualBlock[]){const total=rows.reduce((n,r)=>n+(r.logical_bytes??0),0);return Number.isSafeInteger(total)&&total>0?total:null;}
function Distribution({types,locale=DEFAULT_LOCALE}:{types:VisualBlock[];locale?:DisplayLocale}){
  const t=(key:DashboardDisplayKey)=>dashboardDisplayMessage(locale,key);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const values=knownPositive(types),total=totalKnown(values);
  const rows=values.slice(0,7);const shown=totalKnown(rows);
  if(!total||shown===null)return <p className={muted+" text-body-sm py-gutter-lg"}>{t("noPositive")}</p>;
  let start=0;
  // Fixed series for a chart of measured type groups, not Smart Library
  // categories inferred from filenames. Additional groups remain an explicit
  // remainder with no invented category or volume.
  const segments=rows.map((r,i)=>{
    const from=start;start+=r.logical_bytes!/total*100;
    return `${STORAGE_SERIES[i]} ${from}% ${Math.min(100,start)}%`;
  });
  const remainder=Math.max(0,total-shown);
  if(remainder>0)segments.push(`#59616C ${Math.min(100,start)}% 100%`);
  return <div className="grid gap-gutter-md sm:grid-cols-[112px_minmax(0,1fr)] items-center min-w-0">
    <div aria-hidden="true" className="relative w-28 h-28 rounded-full justify-self-center" style={{background:`conic-gradient(${segments.join(",")})`}}><span className="absolute inset-3 rounded-full bg-light-surface-container dark:bg-dark-surface-container flex flex-col items-center justify-center px-1 text-center"><span className="font-mono text-mono-sm tabular-nums break-words max-w-full">{bytes(total)}</span><span className={muted+" text-label-sm leading-tight"}>{t("known")}</span></span></div>
    <ul className="min-w-0 flex flex-col gap-gutter-xs text-body-sm">
      {rows.map((r,i)=><li className="flex justify-between gap-gutter-sm" key={i}><span className="min-w-0 flex gap-gutter-xs items-center"><span aria-hidden="true" className="shrink-0 w-2 h-2 rounded-sm" style={{backgroundColor:STORAGE_SERIES[i]}}/><span className="truncate" title={r.label}>{r.label}</span></span><span className={mono+" shrink-0 text-right whitespace-nowrap"}>{bytes(r.logical_bytes)}</span></li>)}
      {remainder>0&&<li className="flex justify-between gap-gutter-sm"><span className="min-w-0">{t("otherGroups")}</span><span className={mono+" shrink-0 text-right whitespace-nowrap"}>{bytes(remainder)}</span></li>}
      {types.some(t=>t.logical_bytes===null)&&<li className={muted}>{t("unknownSizes")}</li>}
    </ul>
  </div>;
}
export function StorageDashboardPanels({state,volumeCards,capacity,locale=DEFAULT_LOCALE}:{state:NativeState;volumeCards:ReactNode;capacity:ReactNode;locale?:DisplayLocale}){
  const t=(key:DashboardDisplayKey)=>dashboardDisplayMessage(locale,key);
  const bytes=(value:number|null)=>formatDisplayBytes(value,locale);
  const configuration=useDashboardPreferences();
  const {preferences}=configuration;
  const report=state.report,terminal=report!==null&&report.status!=="running";
  const folders=terminal?report.visualization?.folders??[]:[];
  const types=terminal?report.visualization?.types??[]:[];
  const rectangles=layoutTreemap(folders);const largest=knownPositive(folders).sort((a,b)=>b.logical_bytes!-a.logical_bytes!).slice(0,6);
  const observed=state.transfer.job;
  const widgets:Record<DashboardWidget,ReactNode>={
    capacity,
    volumes: <section className="flex flex-col gap-gutter-sm" aria-label={t("volumesAria")}>
      <PanelTitle locale={locale} title={t("volumes")} description={t("volumesDescription")} route="#/disques" linkLabel={t("viewVolumes")}/>
      <DashboardObservationTime locale={locale} label={t("inventoryTime")} value={state.volumes===null?null:state.volumeReceivedAt}/>
      {state.volumes===null?<p className={surface+" p-gutter-md "+muted}>{state.volumeLoading?t("inventoryLoading"):t("inventoryUnavailable")}</p>:state.volumes.length===0?<p className={surface+" p-gutter-md "+muted}>{t("noVolumes")}</p>:<div className="grid grid-cols-1 lg:grid-cols-2 xl:grid-cols-3 gap-gutter-md">{volumeCards}</div>}{(state.volumes?.length??0)>6&&<p className={muted+" text-body-sm"}>{t("firstVolumes")}{state.volumes!.length}{t("openFullList")}</p>}
    </section>,
    treemap: <section className={surface+" p-gutter-md flex flex-col gap-gutter-md"} lang={safeDisplayLocale(locale)} aria-label={t("mapAria")}>
        <PanelTitle locale={locale} title={t("mapTitle")} description={t("mapDescription")} route="#/treemap" linkLabel={t("open")}/>
        <DashboardReportTime locale={locale} report={terminal?report:null} receivedAt={terminal?state.reportReceivedAt:null}/>
        {rectangles.length>0?<a className="relative block min-h-44 h-48 rounded overflow-hidden bg-light-surface-container-low dark:bg-dark-surface-container-low" href="#/treemap" aria-label={t("mapOpenAria")}>
          {rectangles.map(({block,index,x,y,w,h})=><div key={index} className={"absolute border border-light-outline-variant dark:border-dark-outline-variant rounded-sm overflow-hidden flex flex-col justify-between p-gutter-xs "+storageTone(index)} style={{left:x+"%",top:y+"%",width:w+"%",height:h+"%"}} title={block.label+" : "+bytes(block.logical_bytes)}><span className="text-label-lg truncate">{block.label}</span><span className={mono+" truncate"}>{bytes(block.logical_bytes)}</span></div>)}
        </a>:<div className="min-h-44 grid place-items-center border border-light-outline-variant dark:border-dark-outline-variant rounded text-body-md text-center p-gutter-md"><p className={muted}>{report?.status==="running"?t("scanRunning"):t("scanForMap")}</p></div>}
        {terminal&&<p className={muted+" text-body-sm"}>{report.cached?t("cacheStale"):""}{report.complete?t("observedGroups"):t("partialMap")}{t("noReclaimable")}</p>}
      </section>,
    types: <section className={surface+" p-gutter-md flex flex-col gap-gutter-md"} lang={safeDisplayLocale(locale)} aria-label={t("typesAria")}>
        <PanelTitle locale={locale} title={t("typesTitle")} description={t("typesDescription")} route="#/treemap" linkLabel={t("inspect")}/>
        <DashboardReportTime locale={locale} report={terminal?report:null} receivedAt={terminal?state.reportReceivedAt:null}/>
        <Distribution types={types} locale={locale}/><p className={muted+" text-body-sm"}>{t("stableColours")}</p>
      </section>,
    largest: <section className={surface+" p-gutter-md flex flex-col gap-gutter-sm"} lang={safeDisplayLocale(locale)} aria-label={t("largestAria")}>
        <PanelTitle locale={locale} title={t("largestTitle")} description={t("largestDescription")} route="#/treemap" linkLabel={t("view")}/>
        <DashboardReportTime locale={locale} report={terminal?report:null} receivedAt={terminal?state.reportReceivedAt:null}/>
        {largest.length>0?<div className="overflow-auto"><table className="w-full text-left text-body-sm"><thead className={muted+" bg-light-surface-container-low dark:bg-dark-surface-container-low"}><tr><th scope="col" className="p-gutter-sm">{t("group")}</th><th scope="col" className="p-gutter-sm text-right">{t("logicalSize")}</th></tr></thead><tbody>{largest.map((r,i)=><tr key={i} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="p-gutter-sm break-all">{r.label}</td><td className={"p-gutter-sm text-right whitespace-nowrap "+mono}>{bytes(r.logical_bytes)}</td></tr>)}</tbody></table></div>:<p className={muted+" text-body-sm py-gutter-md"}>{t("noFolderSizes")}</p>}
      </section>,
    operations: <section className={surface+" p-gutter-md flex flex-col gap-gutter-sm"} lang={safeDisplayLocale(locale)} aria-label={t("operationsAria")}>
        <PanelTitle locale={locale} title={t("operationsTitle")} description={t("operationsDescription")} route="#/historique" linkLabel={t("journal")}/>
        <DashboardObservationTime locale={locale} label={t("transferUpdate")} value={observed?.updated_at} unit="seconds"/>
        <div className="flex items-center gap-gutter-sm"><ShieldCheck className="w-5 h-5 text-accent shrink-0" aria-hidden="true"/><p className="text-body-sm">{t("separateConfirmation")}</p></div>
        {observed?<div className="p-gutter-sm bg-light-surface-container-low dark:bg-dark-surface-container-low rounded"><p className="text-label-lg break-words">{t("transferPrefix")}{observed.id} • {observed.status==="published"?t("published"):observed.status==="copying"?t("copying"):t("statePrefix")+observed.status}</p><p className={mono+" "+muted+" break-words"}>{bytes(observed.copied_bytes)} / {bytes(observed.total_bytes)}</p></div>:<p className={muted+" text-body-sm"}>{t("noTransfer")}</p>}
        <p className={muted+" text-body-sm"}>{t("syncUnavailable")}</p>
      </section>
  };
  const spans:Record<DashboardWidget,string>={
    capacity:"xl:col-span-5",volumes:"xl:col-span-5",treemap:"xl:col-span-3",
    types:"xl:col-span-2",largest:"xl:col-span-3",operations:"xl:col-span-2"
  };
  const visible=preferences.order.filter(id=>!preferences.hidden.includes(id));
  return <div className="flex flex-col gap-gutter-md">
    <div className="grid grid-cols-1 xl:grid-cols-5 gap-gutter-md items-start" aria-label={t("widgetsAria")}>
      {visible.map(id=><div key={id} data-dashboard-widget={id} className={"min-w-0 "+spans[id]}>{widgets[id]}</div>)}
      {!visible.length&&<p className={muted+" xl:col-span-5"}>{t("allHidden")}</p>}
    </div>
    <div className="grid grid-cols-1 gap-gutter-sm min-w-0">
      <DashboardFavorites favorites={preferences.favorites}/>
      <DashboardPersonalization {...configuration}/>
    </div>
  </div>;
}
