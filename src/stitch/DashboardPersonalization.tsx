import {useEffect,useRef,useState,type KeyboardEvent} from "react";
import {ArrowDown,ArrowUp,ArrowRight,ChevronDown,Settings2} from "lucide-react";
import {
  DASHBOARD_WIDGETS,FAVORITE_ENTRIES,defaultDashboardPreferences,
  readDashboardPreferences,resetDashboardPreferences,saveDashboardPreferences,
  type DashboardPreferences,type DashboardWidget,type FavoritePage
} from "./dashboardPreferences";
import {safeDisplayLocale,type DisplayLocale} from "./locale";
import {dashboardPersonalizationMessages,dashboardWidgetLabel,dashboardFavoriteLabel,dashboardPreferenceNotice,type DashboardPreferenceChange,type DashboardPreferenceNotice} from "./dashboardPersonalizationLocale";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const checkbox="rounded-sm border-light-outline dark:border-dark-outline bg-light-surface-container-lowest dark:bg-dark-surface-container-high checked:bg-light-primary dark:checked:bg-dark-primary text-accent focus-visible:ring-accent";
const link="inline-flex items-center gap-gutter-xs rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-high dark:bg-dark-surface-container-high px-gutter-sm py-gutter-xs text-label-lg focus-visible:ring-2 focus-visible:ring-accent";

export function useDashboardPreferences(locale:DisplayLocale="fr") {
  const [preferences,setPreferences]=useState(readDashboardPreferences);
  const [notice,setNotice]=useState<{event:DashboardPreferenceNotice;saved:boolean}|null>(null);
  const displayLocale=safeDisplayLocale(locale);
  const change=(next:DashboardPreferences,event:DashboardPreferenceChange)=>{
    setPreferences(next);
    setNotice({event,saved:saveDashboardPreferences(next)});
  };
  const reset=()=>{
    setPreferences(defaultDashboardPreferences());
    setNotice({event:"reset",saved:resetDashboardPreferences()});
  };
  return {preferences,notice:notice?dashboardPreferenceNotice(displayLocale,notice.event,notice.saved):"",change,reset,locale:displayLocale};
}
export function DashboardPersonalization({preferences,notice,change,reset,locale="fr"}:ReturnType<typeof useDashboardPreferences>){
  const t=dashboardPersonalizationMessages(locale);
  const controlRefs=useRef(new Map<string,HTMLButtonElement>());
  const pendingFocus=useRef<string|null>(null);
  useEffect(()=>{
    if(pendingFocus.current){controlRefs.current.get(pendingFocus.current)?.focus();pendingFocus.current=null;}
  },[preferences.order]);
  const remember=(key:string,element:HTMLButtonElement|null)=>{
    if(element)controlRefs.current.set(key,element);else controlRefs.current.delete(key);
  };
  const move=(id:DashboardWidget,delta:number)=>{
    const at=preferences.order.indexOf(id),to=at+delta;
    if(at<0||to<0||to>=preferences.order.length)return;
    const order=[...preferences.order];
    [order[at],order[to]]=[order[to],order[at]];
    // If the focused move button becomes disabled at an edge, keep keyboard
    // focus on the other move button of this same card, never on a hidden card.
    if(document.activeElement===controlRefs.current.get(id+(delta<0?":up":":down"))){
      const atEdge=delta<0?to===0:to===order.length-1;
      pendingFocus.current=id+(atEdge?(delta<0?":down":":up"):(delta<0?":up":":down"));
    }
    change({...preferences,order},"order");
  };
  const toggleWidget=(id:DashboardWidget)=>{
    const hidden=preferences.hidden.includes(id)?preferences.hidden.filter(w=>w!==id):[...preferences.hidden,id];
    change({...preferences,hidden},"visibility");
  };
  const toggleFavorite=(page:FavoritePage)=>{
    const favorites=preferences.favorites.includes(page)?preferences.favorites.filter(p=>p!==page):[...preferences.favorites,page];
    change({...preferences,favorites},"favorites");
  };
  return <details className={surface+" p-gutter-md group"} lang={safeDisplayLocale(locale)}>
    <summary className="flex items-center gap-gutter-sm cursor-pointer font-title text-title-md focus-visible:ring-2 focus-visible:ring-accent">
      <Settings2 className="w-4 h-4 text-accent" aria-hidden="true"/> {t.summary} <ChevronDown className="w-4 h-4 ms-auto text-accent group-open:rotate-180" aria-hidden="true"/>
    </summary>
    <div className="grid gap-gutter-md pt-gutter-md md:grid-cols-2">
      <fieldset className="flex flex-col gap-gutter-sm min-w-0">
        <legend className="font-title text-title-md mb-gutter-sm">{t.widgetsLegend}</legend>
        <p className={muted+" text-body-sm"}>{t.widgetsHint}</p>
        <ol className="flex flex-col gap-gutter-xs">
          {preferences.order.map((id,index)=>{
            const label=dashboardWidgetLabel(locale,id,DASHBOARD_WIDGETS.find(w=>w.id===id)!.label);
            return <li key={id} className="flex items-center justify-between flex-wrap gap-gutter-sm border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-xs">
              <label className="flex gap-gutter-sm items-center min-w-0"><input type="checkbox" className={checkbox} checked={!preferences.hidden.includes(id)} onChange={()=>toggleWidget(id)}/> {t.showPrefix}{label}</label>
              <div className="flex gap-gutter-xs">
                <button type="button" ref={element=>remember(id+":up",element)} className={button} aria-label={t.moveUpPrefix+label} disabled={index===0} onClick={()=>move(id,-1)}><ArrowUp className="w-4 h-4" aria-hidden="true"/></button>
                <button type="button" ref={element=>remember(id+":down",element)} className={button} aria-label={t.moveDownPrefix+label} disabled={index===preferences.order.length-1} onClick={()=>move(id,1)}><ArrowDown className="w-4 h-4" aria-hidden="true"/></button>
              </div>
            </li>;
          })}
        </ol>
      </fieldset>
      <fieldset className="flex flex-col gap-gutter-sm min-w-0">
        <legend className="font-title text-title-md mb-gutter-sm">{t.favoritesLegend}</legend>
        <p className={muted+" text-body-sm"}>{t.favoritesHint}</p>
        {FAVORITE_ENTRIES.map(entry=><label key={entry.page} className="flex gap-gutter-sm items-center"><input type="checkbox" className={checkbox} checked={preferences.favorites.includes(entry.page)} onChange={()=>toggleFavorite(entry.page)}/> {t.favoritePrefix}{dashboardFavoriteLabel(locale,entry.page,entry.label)}</label>)}
      </fieldset>
      <div className="md:col-span-2 flex flex-wrap items-center gap-gutter-md">
        <button type="button" className={button} onClick={reset}>{t.reset}</button>
        {notice&&<p role="status" className={muted+" text-body-sm"}>{notice}</p>}
      </div>
    </div>
  </details>;
}
export function DashboardFavorites({favorites,locale="fr"}:{favorites:FavoritePage[];locale?:DisplayLocale}){
  const t=dashboardPersonalizationMessages(locale);
  const selected=favorites.map(page=>FAVORITE_ENTRIES.find(entry=>entry.page===page)).filter((entry):entry is typeof FAVORITE_ENTRIES[number]=>!!entry);
  const onKeyDown=(event:KeyboardEvent<HTMLElement>)=>{
    // Scoped to the focusable favorites region and its actual links. No app-
    // wide listener, no modifiers (including AltGr), no input interception.
    if(event.defaultPrevented||event.repeat||event.altKey||event.ctrlKey||event.metaKey||event.shiftKey||!["1","2","3","4","5","6","7","8","9"].includes(event.key))return;
    if(event.target!==event.currentTarget&&!(event.target instanceof HTMLElement&&event.target.matches("a[data-dashboard-favorite]")))return;
    const entry=selected[Number(event.key)-1];
    if(!entry)return;
    event.preventDefault();
    window.location.hash="#/"+entry.page;
  };
  return <section className={surface+" p-gutter-md flex flex-col gap-gutter-sm"} aria-label={t.shortcutsLabel} lang={safeDisplayLocale(locale)}>
    <h2 className="font-title">{t.favoritesTitle}</h2>
    <p id="dashboard-keyboard-help" className={muted+" text-body-sm"}>{t.keyboardHint}</p>
    <nav aria-label={t.favoritesTitle} aria-describedby="dashboard-keyboard-help" tabIndex={0} onKeyDown={onKeyDown}
      className="flex flex-wrap gap-gutter-sm items-center rounded focus-visible:ring-2 focus-visible:ring-accent">
      {selected.map((entry,i)=><a key={entry.page} href={"#/"+entry.page} data-dashboard-favorite={entry.page} aria-keyshortcuts={String(i+1)} className={link}>
        <kbd aria-hidden="true" className="font-mono text-accent">{i+1}</kbd>{dashboardFavoriteLabel(locale,entry.page,entry.label)}<ArrowRight className="w-4 h-4 text-accent" aria-hidden="true"/>
      </a>)}
      {!selected.length&&<p className={muted}>{t.emptyFavorites}</p>}
    </nav>
  </section>;
}
