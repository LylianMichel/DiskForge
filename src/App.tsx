import {OnboardingHelp} from "./stitch/OnboardingHelp";
import {TransferResolutionContext} from "./stitch/transferResolutionContext";
import {NativeSyncForgePreview} from "./stitch/NativeSyncForgePreview";
import {localSyncPreviewApiFor} from "./stitch/localSyncPreviewApi";
import {StorageModuleScreen,storageModuleRoute} from "./stitch/StorageModuleScreen";
import {applyAppearance,readAppearance,saveAppearance,type Accent} from "./stitch/appearance";
import { useEffect, useRef, useState, type ComponentType } from "react";
import {DEFAULT_LOCALE,shellMessage,type DisplayLocale} from "./stitch/locale";
import { detectNative, nativeApi, type NativeApi } from "./stitch/nativeApi";
import { useNative } from "./stitch/useNative";
import { NativeScreen } from "./stitch/NativeScreens";
import {OperationNotifications,projectOperations} from "./stitch/OperationNotifications";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./App.css";
import { Dashboard } from "./stitch/Dashboard";
import { Disques } from "./stitch/Disques";
import { Treemap } from "./stitch/Treemap";
import { Explorateur } from "./stitch/Explorateur";
import { Fichiers } from "./stitch/Fichiers";
import { Doublons } from "./stitch/Doublons";
import { Transfert } from "./stitch/Transfert";
import { Historique } from "./stitch/Historique";
import { ReportsDemo } from "./stitch/NativeReports";
import { GamesDemo } from "./stitch/NativeGames";
import { Sidebar } from "./stitch/Sidebar";
import { resolveShellRoute, type ShellRoute } from "./stitch/moduleRegistry";
import { defaultSelection, ViewContext, type Page, type Theme, type ViewStatus } from "./stitch/viewState";

const pages = { dashboard: Dashboard, disques: Disques, treemap: Treemap, explorateur: Explorateur,
  "fichiers-volumineux": Fichiers, doublons: Doublons, transfert: Transfert, historique: Historique, jeux: GamesDemo, rapports: ReportsDemo };
function currentRoute():ShellRoute { return resolveShellRoute(location.hash); }


// Explicit locale for the demo context only. App keeps its existing French default.
export function View({page,theme,toggleTheme,locale=DEFAULT_LOCALE}:{page:Page;theme:Theme;toggleTheme:()=>void;locale?:DisplayLocale}) {
  const [state,setState] = useState<ViewStatus>("normal");
  const [filter,setFilter] = useState("all");
  const [query,setQuery] = useState("");
  const [selection,setSelection] = useState(defaultSelection);
  const [message,notify] = useState("");
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const simulateRefresh = () => {
    window.clearTimeout(timer.current);
    setState("loading");
    timer.current=window.setTimeout(() => {setState("normal"); notify("Données de démonstration actualisées.");}, 550);
  };
  const Screen:ComponentType<{locale?:DisplayLocale}>=pages[page];
  const visibleMessage=message === shellMessage(DEFAULT_LOCALE,"shell.refreshDemo") ? shellMessage(locale,"shell.refreshDemo") : message;
  return <ViewContext.Provider value={{state,setState:next=>{window.clearTimeout(timer.current);setState(next);},theme,toggleTheme,notify,simulateRefresh,filter,setFilter,query,setQuery,selection,setSelection}}>
    <Screen locale={locale} />
    {message && <div role="status" className="fixed bottom-5 right-5 z-20 max-w-sm rounded-md p-gutter-lg shadow-xl border border-accent bg-light-surface-container dark:bg-dark-surface-container text-body-md"><button className="float-right ml-3" type="button" aria-label={shellMessage(locale,"shell.dismissNotice")} onClick={()=>notify("")}>×</button>{visibleMessage}</div>}
  </ViewContext.Provider>;
}
export default function App({adapter}: {adapter?: NativeApi | null} = {}) {
  const [api] = useState(() => adapter === undefined ? (detectNative() ? nativeApi : null) : adapter);
  const [route,setRoute] = useState(currentRoute);
  // Do not fetch anything on a cold deep-link to an unavailable module. Once
  // the existing shell is visited, keep its state/polling alive across navigation.
  const [nativeStarted,setNativeStarted] = useState(()=>route.kind==="legacy");
  const nativeState = useNative(nativeStarted ? api : null,api);
  const [theme,setTheme] = useState(()=>readAppearance().theme);
  const [accent,setAccent]=useState<Accent>(()=>readAppearance().accent);
  const [expanded,setExpanded] = useState(true);
  const workspaceRef=useRef<HTMLDivElement>(null);
  useEffect(()=>{const update=()=>{const next=currentRoute();if(next.kind==="legacy")setNativeStarted(true);setRoute(next);};window.addEventListener("hashchange",update);return ()=>window.removeEventListener("hashchange",update);},[]);
  useEffect(()=>{applyAppearance(theme,accent);saveAppearance(theme,accent);},[theme,accent]);
  const toggleTheme=()=>setTheme(v=>v==="dark"?"light":"dark");
  const page=route.kind==="legacy"?route.page:null;
  // Only an exact informational SyncForge route may offer the existing
  // explicit two-picker preview. Cold deep links still do not start native
  // volume inventory; the adapter has no effect until the user calls it.
  const syncPreviewApi=localSyncPreviewApiFor(api);
  const isSyncPreviewRoute=route.kind==="unavailable"&&["syncforge","synchronisation","conflits"].includes(route.entry.route)&&route.exact;
  const transfer=nativeState.transfer;
  const syncPreview=isSyncPreviewRoute&&syncPreviewApi?<NativeSyncForgePreview api={syncPreviewApi} disabled={transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy} onBusyChange={transfer.previewBusy}/>:null;
  return <TransferResolutionContext.Provider value={nativeState.transfer}><div className="min-h-screen flex w-full">
    <button type="button" className="app-skip-control" onClick={()=>workspaceRef.current?.focus()}>Aller au contenu principal</button>
    <Sidebar operationNotifications={<OperationNotifications native={api!==null} expanded={expanded} onExpand={()=>setExpanded(true)} observation={projectOperations(nativeState)}/>} native={api!==null} page={page} expanded={expanded} toggleSidebar={()=>setExpanded(v=>!v)} appearance={{theme,accent,setTheme,setAccent}} layout="grouped" syncPreviewAvailable={syncPreviewApi!==null} futureRoute={route.kind==="unavailable"?route.entry.route:null}/>
    <div ref={workspaceRef} tabIndex={-1} role="region" aria-label="Contenu principal" className="app-workspace flex-1 min-w-0 flex flex-col">
    <OnboardingHelp route={route} cap={{native:api!==null,fileForge:(typeof api?.fileForgeApi?.choose==="function"&&typeof api.fileForgeApi.list==="function")||(typeof api?.volumeBrowseApi?.options==="function"&&typeof api.volumeBrowseApi.select==="function"),syncPreview:syncPreviewApi!==null}}/>
    {route.kind==="unavailable" ? storageModuleRoute(route.entry.route)?<StorageModuleScreen route={route.entry.route} preview={syncPreview}/>:<main className="flex-1 min-w-0 p-gutter-xl">
      <section className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low p-gutter-lg">
        <h1 className="font-headline text-headline-md">{route.entry.label}</h1>
        <p role="status" className="my-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant">Indisponible. {route.entry.reason} Aucune opération de ce module n’a été lancée.</p>
        <a href="#/dashboard" className="text-accent underline">Retour au tableau de bord</a>
      </section>
    </main> : api===null ? <View key={route.page} page={route.page} theme={theme} toggleTheme={toggleTheme}/> : <NativeScreen key={route.page} page={route.page} theme={theme} toggleTheme={toggleTheme} state={nativeState}/>}
    </div>
  </div></TransferResolutionContext.Provider>;
}
