import {useEffect,useState,type ReactNode} from "react";
import {ChevronRight,Info} from "lucide-react";
import {isEntryRef,validateBreadcrumb,validateMetadata,type EntryRef,type FileDetailsCatalog,type BreadcrumbItem,type DisplayMetadata} from "./fileForgeCatalog";

import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {fileForgeDisplay,fileForgeOctets} from "./fileForgeDisplayLocale";
import {formatDisplayDateTime} from "./displayFormatting";

const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="text-accent rounded-sm px-gutter-xs min-h-6 min-w-6 max-w-full text-left whitespace-normal [overflow-wrap:anywhere] focus-visible:ring-2 focus-visible:ring-accent";
type ReadResult<T>={adapter:FileDetailsCatalog;key:string;value:T;error?:never}|{adapter:FileDetailsCatalog;key:string;error:true;value?:never};
export function FileForgeMetadata({catalog,rootId,parent,selected,onNavigate,revision=0,children,observedPath,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;catalog?:FileDetailsCatalog;rootId:string;parent:EntryRef|null;selected:EntryRef|null;onNavigate:(ref:EntryRef|null)=>void;revision?:number;children?:ReactNode;observedPath?:string}) {
  const t=fileForgeDisplay(locale);
  const parentKey=JSON.stringify([rootId,parent?.root_id,parent?.id,revision]);
  const selectedKey=JSON.stringify([rootId,selected?.root_id,selected?.id,revision]);
  const [trail,setTrail]=useState<ReadResult<BreadcrumbItem[]>|null>(null);
  const [metadata,setMetadata]=useState<ReadResult<DisplayMetadata>|null>(null);
  const latestTrail=trail&&trail.adapter===catalog&&trail.key===parentKey?trail:null;
  const latestMetadata=metadata&&metadata.adapter===catalog&&metadata.key===selectedKey?metadata:null;
  useEffect(()=>{
    if(!catalog)return;
    let active=true;
    const adapter=catalog;
    void Promise.resolve().then(()=>adapter.breadcrumb(rootId,parent)).then(value=>{
      const checked=validateBreadcrumb(value,rootId,parent);
      if(active)setTrail({adapter,key:parentKey,value:checked});
    }).catch(()=>{if(active)setTrail({adapter,key:parentKey,error:true});});
    return()=>{active=false;};
  },[catalog,rootId,parent,parentKey]);
  useEffect(()=>{
    if(!catalog||selected===null||!isEntryRef(selected,rootId))return;
    let active=true;
    const adapter=catalog,ref=selected;
    void Promise.resolve().then(()=>adapter.inspect(ref)).then(value=>{
      const checked=validateMetadata(value,ref);
      if(active)setMetadata({adapter,key:selectedKey,value:checked});
    }).catch(()=>{if(active)setMetadata({adapter,key:selectedKey,error:true});});
    return()=>{active=false;};
  },[catalog,rootId,selected,selectedKey]);
  const m=selected!==null?latestMetadata?.value:undefined;
  const typeName=m?.kind==="directory"?t.directory:m?.kind==="file"?t.file:m?.kind==="symlink"?t.symlink:t.other;
  const candidateDate=m?.modified_unix_seconds===null||m?.modified_unix_seconds===undefined?null:new Date(m.modified_unix_seconds*1000);
  // validateMetadata already rejects values beyond the ECMAScript Date range;
  // keep this presentation guard as defense in depth.
  const date=candidateDate!==null&&Number.isFinite(candidateDate.getTime())?candidateDate:null;
  // Keep the exact UTC instant in the DOM and show a readable localised UTC
  // date. Extended/negative years retain ISO to avoid ambiguous eras.
  const isoDate=date?.toISOString();
  const readableDate=date&&date.getUTCFullYear()>=1&&date.getUTCFullYear()<=9999
    ?formatDisplayDateTime(date,locale,{timeZone:"UTC",year:"numeric",month:"2-digit",day:"2-digit",hour:"2-digit",minute:"2-digit",second:"2-digit",hourCycle:"h23"})??isoDate
    :isoDate;
  // Keep the live nodes mounted across asynchronous reads. Announcements are
  // derived only from the same validated, current-generation DTO used on screen.
  // Errors already have a separate role=alert; avoid announcing them twice.
  const trailMessage=!catalog||latestTrail?.error?"":!latestTrail?t.breadcrumbLoading:t.breadcrumbAvailable+latestTrail.value[latestTrail.value.length-1].label+".";
  const metadataMessage=!catalog||selected===null||!isEntryRef(selected,rootId)||latestMetadata?.error?"":!m?t.metadataLoading:t.metadataAvailable+m.label+".";
  return <section aria-label={t.metadataBreadcrumb} className="flex flex-col gap-gutter-sm">
    <nav aria-label={t.breadcrumbAria} className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-sm">
      <p role="status" aria-live="polite" aria-atomic="true" className="sr-only">{trailMessage}</p>
      {!catalog?<p className={muted}>{t.breadcrumbUnavailable}</p>:!latestTrail?<p>{t.breadcrumbLoading}</p>:latestTrail.error?<p role="alert">{t.breadcrumbUnavailable}</p>:<ol className="flex flex-wrap items-center gap-gutter-xs">{latestTrail.value.map((crumb,i)=><li className="flex items-center gap-gutter-xs min-w-0 max-w-full" key={crumb.entry_ref?.id??"root"}>{i>0&&<ChevronRight aria-hidden="true" className="w-4 h-4 shrink-0"/>}{i===latestTrail.value.length-1?<span aria-current="location" className="min-w-0 [overflow-wrap:anywhere]">{crumb.label}</span>:<button type="button" className={button} onClick={()=>onNavigate(crumb.entry_ref)}>{crumb.label}</button>}</li>)}</ol>}
    </nav>
    <div className={children?"fileforge-catalog-body":""}>
    {children&&<div className="min-w-0" aria-label={t.catalogueAria}>{children}</div>}
    <aside aria-label={t.detailsAria} className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md">
      <h3 className="font-title text-title-md flex items-center gap-gutter-xs"><Info aria-hidden="true" className="w-4 h-4 text-accent"/>{t.metadata}</h3>
      <p role="status" aria-live="polite" aria-atomic="true" className="sr-only">{metadataMessage}</p>
      {!catalog?<p className={muted}>{t.metadataUnavailable}</p>:selected===null?<p className={muted}>{t.selectMetadata}</p>:!isEntryRef(selected,rootId)||latestMetadata?.error?<p role="alert">{t.metadataUnavailable}</p>:!m?<p>{t.metadataLoading}</p>:<dl className="grid grid-cols-2 gap-gutter-xs text-body-sm">
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>{t.name}</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{m.label}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>{t.type}</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{typeName}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>{t.logicalSize}</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{m.size_bytes===null?t.unavailable:fileForgeOctets(locale,m.size_bytes)}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>{t.modified}</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{date?<time dateTime={isoDate} title={isoDate} className="tabular-nums">{readableDate}</time>:t.unavailable}</dd>
      </dl>}
      {selected!==null&&isEntryRef(selected,rootId)&&observedPath!==undefined&&<div className="mt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant pt-gutter-sm text-body-sm">
        <p className={muted}>{t.observedPath}</p>
        <p data-fileforge-observed-path="" className="min-w-0 [overflow-wrap:anywhere]">{observedPath}</p>
      </div>}
    </aside>
    </div>
  </section>;
}
