import {FileStack,Filter} from "lucide-react";
import {useState} from "react";
import type {ScanSnapshot} from "./nativeApi";
import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {formatDisplayBytes,formatDisplayNumber} from "./displayFormatting";
import {dashboardDisplayMessage,type DashboardDisplayKey} from "./dashboardDisplayLocale";
import {storageTone} from "./storageVisuals";
const panel="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";

// V2 Smart Library layout, backed only by the existing report's actual type
// groups. It does NOT claim an app/game/dev project taxonomy, run a scanner,
// expose a filesystem path or treat a grouped observation as an EntryRef.
export function StorageTypeLibrary({report,locale=DEFAULT_LOCALE}:{report:ScanSnapshot|null;locale?:DisplayLocale}){
  const t=(key:DashboardDisplayKey)=>dashboardDisplayMessage(locale,key);
  const [query,setQuery]=useState("");
  const all=report&&report.status!=="running"?report.visualization?.types??[]:[];
  const matched=all.filter(group=>group.label.toLocaleLowerCase("fr-FR").includes(query.trim().toLocaleLowerCase("fr-FR")));
  const shown=matched.slice(0,48);
  return <section lang={safeDisplayLocale(locale)} aria-label={t("libraryAria")} className={panel+" p-gutter-md flex flex-col gap-gutter-md"}>
    <header className="flex items-start justify-between gap-gutter-md flex-wrap"><div><h2 className="font-headline text-headline-md flex gap-gutter-sm items-center"><FileStack className="w-5 h-5 text-accent" aria-hidden="true"/>{t("libraryTitle")}</h2><p className={muted+" text-body-sm"}>{t("libraryDescription")}</p></div>
      <label className="flex items-center gap-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant px-gutter-sm py-gutter-xs"><Filter className="w-4 h-4 text-accent" aria-hidden="true"/><input type="search" value={query} onChange={e=>setQuery(e.target.value)} aria-label={t("filterAria")} placeholder={t("filterPlaceholder")} className="bg-transparent border-0 p-0 text-body-sm placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant"/></label>
    </header>
    {report?.cached&&<p className="text-light-warning dark:text-dark-warning text-body-sm">{t("cacheDisk")}</p>}
    {report&&!report.complete&&<p className="text-light-warning dark:text-dark-warning text-body-sm">{t("partialGroups")}</p>}
    {all.length===0?<p className={muted+" text-body-sm py-gutter-md"}>{report?.status==="running"?t("scanRunning"):t("scanForGroups")}</p>:matched.length===0?<p role="status">{t("noMatching")}</p>:<>
      <div className="grid grid-cols-2 sm:grid-cols-3 2xl:grid-cols-6 gap-gutter-sm">
        {shown.map((group,i)=><article key={group.label+"-"+i} className={panel+" p-gutter-sm flex flex-col gap-gutter-xs "+storageTone(all.indexOf(group))}>
          <h3 className="font-title text-title-md break-words">{group.label}</h3>
          <p className="font-mono text-mono-md">{formatDisplayBytes(group.logical_bytes,locale)}</p>
          <p className="text-body-sm">{formatDisplayNumber(group.file_count,locale)}{t("observedFiles")}</p>
        </article>)}
      </div>
      <p className={muted+" text-body-sm"}>{shown.length} / {matched.length}{t("typesShown")}</p>
    </>}
    <a className="text-accent text-label-lg underline self-start" href="#/treemap">{t("inspectGroups")}</a>
  </section>;
}
