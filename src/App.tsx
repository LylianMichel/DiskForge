import { useEffect, useRef, useState } from "react";
import { detectNative, nativeApi, type NativeApi } from "./stitch/nativeApi";
import { useNative } from "./stitch/useNative";
import { NativeScreen } from "./stitch/NativeScreens";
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
import { defaultSelection, ViewContext, type Page, type Theme, type ViewStatus } from "./stitch/viewState";

const pages = { dashboard: Dashboard, disques: Disques, treemap: Treemap, explorateur: Explorateur,
  "fichiers-volumineux": Fichiers, doublons: Doublons, transfert: Transfert, historique: Historique, jeux: GamesDemo, rapports: ReportsDemo };
function currentPage():Page {
  const id = location.hash.slice(2);
  return Object.prototype.hasOwnProperty.call(pages,id) ? id as Page : "dashboard";
}
function getTheme():Theme {
  try { return localStorage.getItem("diskforge-theme") === "light" ? "light" : "dark"; } catch { return "dark"; }
}

function View({page,theme,toggleTheme}:{page:Page;theme:Theme;toggleTheme:()=>void}) {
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
  const Screen=pages[page];
  return <ViewContext.Provider value={{state,setState:next=>{window.clearTimeout(timer.current);setState(next);},theme,toggleTheme,notify,simulateRefresh,filter,setFilter,query,setQuery,selection,setSelection}}>
    <Screen />
    {message && <div role="status" className="fixed bottom-5 right-5 z-20 max-w-sm rounded-md p-gutter-lg shadow-xl border border-accent bg-light-surface-container dark:bg-dark-surface-container text-body-md"><button className="float-right ml-3" type="button" aria-label="Fermer la notification" onClick={()=>notify("")}>×</button>{message}</div>}
  </ViewContext.Provider>;
}
export default function App({adapter}: {adapter?: NativeApi | null} = {}) {
  const [api] = useState(() => adapter === undefined ? (detectNative() ? nativeApi : null) : adapter);
  const nativeState = useNative(api);
  const [page,setPage] = useState(currentPage);
  const [theme,setTheme] = useState(getTheme);
  const [expanded,setExpanded] = useState(true);
  useEffect(()=>{const update=()=>setPage(currentPage());window.addEventListener("hashchange",update);return ()=>window.removeEventListener("hashchange",update);},[]);
  useEffect(()=>{document.documentElement.classList.toggle("dark",theme==="dark");try{localStorage.setItem("diskforge-theme",theme);}catch{/* storage indisponible */}},[theme]);
  return <div className="min-h-screen flex w-full">
    <Sidebar native={api!==null} page={page} expanded={expanded} toggleSidebar={()=>setExpanded(v=>!v)}/>
    {api===null ? <View key={page} page={page} theme={theme} toggleTheme={()=>setTheme(v=>v==="dark"?"light":"dark")}/> : <NativeScreen key={page} page={page} theme={theme} toggleTheme={()=>setTheme(v=>v==="dark"?"light":"dark")} state={nativeState}/>}
  </div>;
}
