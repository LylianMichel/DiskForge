import {useEffect} from "react";
import {HardDrive,RefreshCw,FolderOpen} from "lucide-react";
import {FileForgeWorkspace} from "./NativeFileForge";
import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {nativeVolumeBrowserLabels,nativeVolumeUnavailableLabel} from "./nativeVolumeBrowserLocale";
import type {NativeVolumeBrowse} from "./useVolumeBrowse";
const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
export function NativeVolumeBrowser({session,choose,blocked,showCatalog,copyIntentAvailable=false,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;session:NativeVolumeBrowse;choose:(id:string)=>Promise<void>;blocked:boolean;showCatalog:boolean;copyIntentAvailable?:boolean}){
  const t=nativeVolumeBrowserLabels(locale);
  useEffect(()=>{if(session.api&&session.options===null&&!session.loading&&!session.error)void session.refresh();},[session.api,session.options,session.loading,session.error,session.refresh]);
  if(!session.api)return null;
  const disabled=blocked||session.busy||session.loading;
  return <section aria-label={t.aria} className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <header className="flex items-start justify-between gap-gutter-md flex-wrap">
      <div><h2 className="font-headline text-headline-md">{t.title}</h2><p className={muted+" text-body-sm"}>{t.description}</p>
      <p className={muted+" text-body-sm"}>{t.limits}</p></div>
      <button type="button" className={button} disabled={disabled} onClick={()=>void session.refresh()}><RefreshCw className="w-4 h-4"/>{t.refresh}</button>
    </header>
    {session.loading&&<p role="status">{t.loading}</p>}
    {session.busy&&<p role="status">{t.busy}</p>}
    {session.error&&<p role="alert" className="text-light-warning dark:text-dark-warning">{session.error}</p>}
    {session.options?.length===0&&<p className={muted}>{t.empty}</p>}
    <div role="group" aria-label={t.available} className="grid gap-gutter-sm grid-cols-1 sm:grid-cols-2 lg:grid-cols-3">
      {session.options?.map(option=><button key={option.id} type="button" aria-pressed={session.selection?.root===option.root} className={button+" justify-start text-left "+(session.selection?.root===option.root?"border-accent bg-light-primary-container dark:bg-dark-primary-container":"")} disabled={disabled||!option.selectable} onClick={()=>void choose(option.id)}>
        <HardDrive className="w-6 h-6 text-accent shrink-0" aria-hidden="true"/><span><strong className="font-mono">{option.root}</strong> {option.name}<br/><span className={muted+" text-label-sm"}>{option.filesystem??t.unknown} • {option.selectable?t.open:option.unavailable_reason?nativeVolumeUnavailableLabel(locale,option.unavailable_reason):t.unsupported}</span></span>
      </button>)}
    </div>
    {session.selection&&<div className="flex flex-col gap-gutter-md">
      <div className="flex items-center justify-between flex-wrap gap-gutter-xs"><p className="font-title"><FolderOpen className="inline w-4 h-4 text-accent"/> {session.selection.root} • {t.readOnly}</p>
      {showCatalog?<button type="button" className={button} disabled={session.busy} onClick={()=>void session.close()}>{t.close}</button>:<a href="#/explorateur" className={button}>{t.back}</a>}</div>
      <p className={muted+" text-body-sm"}>{session.selection.profile_included?t.profileIncluded:t.profileExcluded} {t.noWrite}</p>
      {showCatalog&&!session.busy&&<FileForgeWorkspace locale={locale} key={session.selection.root_id} api={session.api} selection={{root_id:session.selection.root_id,initial_parent:null}} copyIntentAvailable={copyIntentAvailable}/>}
    </div>}
  </section>;
}
