import { useId, useState, type KeyboardEvent, type ReactNode } from "react";
import { File, Folder, LayoutGrid, List, Link2, FlaskConical } from "lucide-react";
import type { EntryRef, FileItem } from "../fileForgeCatalog";
import { entryName } from "../fileForgeIntelligence";
import {DEFAULT_LOCALE,type DisplayLocale} from "../locale";
import {fileForgeDisplay,fileForgeOctets} from "../fileForgeDisplayLocale";
import {formatDisplayDateTime} from "../displayFormatting";

export type FileForgeViewMode = "list" | "grid";
export type FileForgePresentationEntry = FileItem;
export type FileForgePresentationState =
  | {kind:"ready";items:readonly FileForgePresentationEntry[]}
  | {kind:"loading"}
  | {kind:"error"}
  | {kind:"unavailable"};

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex min-h-6 min-w-6 max-w-full items-center gap-gutter-xs rounded px-gutter-sm py-gutter-xs text-label-lg [overflow-wrap:anywhere] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent";
const active=" bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container";

const key=(entry:FileForgePresentationEntry)=>JSON.stringify([entry.entry_ref.root_id,entry.entry_ref.id]);
function size(value:number|null,locale:DisplayLocale){
  const t=fileForgeDisplay(locale);
  return value!==null&&Number.isSafeInteger(value)&&value>=0?fileForgeOctets(locale,value):t.sizeUnavailable;
}
function modified(value:number|null,locale:DisplayLocale){
  const t=fileForgeDisplay(locale);
  if(value===null||!Number.isSafeInteger(value))return t.dateUnavailable;
  const date=new Date(value*1000);
  return Number.isFinite(date.getTime())?formatDisplayDateTime(date,locale,{timeZone:"UTC"})+" UTC":t.dateUnavailable;
}

/** Roving selection for both projections. Arrow navigation never opens a folder
 * or dispatches an operation; it only selects an already observed scoped entry. */
export function navigateFileForgeEntries(event:KeyboardEvent<HTMLButtonElement>,index:number,items:readonly FileItem[],container:string,selector:string,onSelect:(entry:FileItem)=>void){
  let target=index;
  switch(event.key){
    case "ArrowDown":case "ArrowRight":target=Math.min(items.length-1,index+1);break;
    case "ArrowUp":case "ArrowLeft":target=Math.max(0,index-1);break;
    case "Home":target=0;break;
    case "End":target=items.length-1;break;
    default:return;
  }
  event.preventDefault();
  const next=event.currentTarget.closest(container)?.querySelectorAll<HTMLButtonElement>(selector)[target];
  if(next){onSelect(items[target]);next.focus();}
}

/** Read-only projection of an explicitly supplied, already validated page.
 * Defaults to prominently labelled fixtures. Native callers provide provenance,
 * actions and capability gates; this renderer makes no additional list request. */
export function FileForgePresentation({state,mode,onModeChange,showModePicker=true,filteredEmpty=false,selectedRef,onSelect,onEnter,onInspect,provenance="fixture",renderActions,locale=DEFAULT_LOCALE}:{
  locale?:DisplayLocale;
  state:FileForgePresentationState;
  mode:FileForgeViewMode;
  onModeChange:(mode:FileForgeViewMode)=>void;
  showModePicker?:boolean;
  filteredEmpty?:boolean;
  selectedRef?:EntryRef|null;
  onSelect?:(ref:EntryRef)=>void;
  onEnter?:(ref:EntryRef)=>void;
  onInspect?:(ref:EntryRef)=>void;
  provenance?:"fixture"|"native";
  renderActions?:(entry:FileForgePresentationEntry)=>ReactNode;
}){
  const t=fileForgeDisplay(locale);
  const label={file:t.file,directory:t.directory,symlink:t.symlink,unknown:t.unknown};
  const native=provenance==="native";
  const metadataId=useId();
  const [picked,setPicked]=useState<string|null>(null);
  const items=state.kind==="ready"?state.items:[];
  const controlled=selectedRef!==undefined;
  const selected=items.find(entry=>controlled?!!selectedRef&&selectedRef.root_id===entry.entry_ref.root_id&&selectedRef.id===entry.entry_ref.id:key(entry)===picked);
  const select=(entry:FileForgePresentationEntry)=>{if(!controlled)setPicked(key(entry));onSelect?.(entry.entry_ref);};
  const selectedIndex=selected?items.indexOf(selected):0;
  return <section aria-label={t.presentation} className={"min-w-0 flex flex-col gap-gutter-sm "+(native?"":" "+surface+" p-gutter-md")}>
    <div className="flex flex-wrap items-start justify-between gap-gutter-sm">
      <div className="min-w-0 flex-1">
        <h2 className="font-title text-title-md">{t.filePresentation}</h2>
        <p className={muted+" text-body-sm flex flex-wrap items-center gap-gutter-xs"}>{native?t.catalogueObserved:<><FlaskConical className="w-4 h-4 shrink-0 text-accent" aria-hidden="true"/>{t.mock}</>}</p>
      </div>
      {showModePicker&&<div role="group" aria-label={t.modeShort} className={surface+" p-gutter-xs flex flex-wrap gap-gutter-xs max-w-full"}>
        <button type="button" className={button+(mode==="list"?active:" "+muted)} aria-pressed={mode==="list"} onClick={()=>onModeChange("list")}><List className="w-4 h-4 shrink-0" aria-hidden="true"/>{t.list}</button>
        <button type="button" className={button+(mode==="grid"?active:" "+muted)} aria-pressed={mode==="grid"} onClick={()=>onModeChange("grid")}><LayoutGrid className="w-4 h-4 shrink-0" aria-hidden="true"/>{t.grid}</button>
      </div>}
    </div>
    {state.kind==="loading"&&<p role="status" aria-busy="true" className={muted}>{native?t.readCatalogue:t.readFixture}</p>}
    {state.kind==="error"&&<p role="alert" className="text-light-error dark:text-dark-error">{t.readError}</p>}
    {state.kind==="unavailable"&&<p role="status" className={muted}>{t.folderUnavailable}</p>}
    {state.kind==="ready"&&items.length===0&&<p role="status" className={muted}>{filteredEmpty?t.emptyFiltered:native?t.empty:t.emptyFixture}</p>}
    {state.kind==="ready"&&items.length>0&&<ul aria-label={native?t.localEntries:t.fixtureEntries} data-fileforge-mode={mode} className={mode==="grid"?"fileforge-card-grid":"flex flex-col gap-gutter-xs"}>
      {items.map((entry,index)=>{
        const Icon=entry.kind==="directory"?Folder:entry.kind==="symlink"?Link2:File;
        const isSelected=selected===entry;
        const descriptionId=metadataId+"-"+index;
        return <li key={key(entry)} className="min-w-0 flex flex-col gap-gutter-xs">
          <button type="button" data-fileforge-item="" tabIndex={index===selectedIndex?0:-1} aria-pressed={isSelected}
            title={entry.display_path} aria-label={t.selectPrefix+entry.display_path} aria-describedby={descriptionId} onKeyDown={event=>navigateFileForgeEntries(event,index,items,"ul","[data-fileforge-item]",select)} onClick={()=>select(entry)}
            className={surface+" w-full h-full min-w-0 text-left p-gutter-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent flex gap-gutter-sm "+(mode==="grid"?"items-start":"items-center")+(isSelected?active:"")}>
            <Icon className={(mode==="grid"?"w-6 h-6":"w-5 h-5")+" shrink-0 "+(isSelected?"":"text-accent")} aria-hidden="true"/>
            <span className="min-w-0 flex-1">
              <span data-fileforge-name="" className="font-title text-body-md font-semibold block [overflow-wrap:anywhere]">{entryName(entry)}</span>
              <span id={descriptionId} className={(isSelected?"":muted)+" text-body-sm block leading-snug [overflow-wrap:anywhere]"}>{label[entry.kind]} • {size(entry.size_bytes,locale)} • {modified(entry.modified_unix_seconds,locale)}</span>
            </span>
          </button>
          {(onEnter||onInspect||renderActions)&&<div className="flex flex-wrap items-center gap-gutter-xs min-w-0">
            {entry.kind==="directory"&&onEnter&&<button type="button" className={button+" text-accent"} data-fileforge-enter={entry.entry_ref.id} aria-label={t.openPrefix+entry.display_path} onClick={()=>onEnter(entry.entry_ref)}>{t.openFolder}</button>}
            <button type="button" className={button+" "+muted+" disabled:opacity-40"} data-fileforge-details={entry.entry_ref.id} aria-label={t.detailsPrefix+entry.display_path} disabled={!onInspect} onClick={()=>onInspect?.(entry.entry_ref)}>{t.details}</button>
            {renderActions?.(entry)}
          </div>}
        </li>;
      })}
    </ul>}
    <p className={muted+" border-t border-light-outline-variant dark:border-dark-outline-variant pt-gutter-xs text-body-sm [overflow-wrap:anywhere]"} title={selected?.display_path}>{selected?(native?t.observedSelection:t.fixtureSelection)+entryName(selected):t.noSystemAction}</p>
  </section>;
}
