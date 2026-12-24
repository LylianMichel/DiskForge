import { createContext, useContext } from "react";

export type Page = "dashboard" | "disques" | "treemap" | "explorateur" | "fichiers-volumineux" | "doublons" | "transfert" | "historique" | "jeux" | "rapports";
export type ViewStatus = "normal" | "loading" | "error" | "unavailable";
export type Theme = "dark" | "light";
export type Selection = { name:string; path:string; size:string; pct:string; files:string };
export const defaultSelection: Selection = {
  name: "VirtualBox VMs", path: "C:\\Users\\dev\\VirtualBox VMs", size: "384,2 Go", pct: "24,9 %", files: "128 fichiers",
};
export interface ViewState {
  state: ViewStatus;
  setState: (state:ViewStatus)=>void;
  theme: Theme;
  toggleTheme: ()=>void;
  notify: (message:string)=>void;
  simulateRefresh: ()=>void;
  filter: string;
  setFilter: (filter:string)=>void;
  query:string;
  setQuery: (query:string)=>void;
  selection: Selection;
  setSelection: (selection:Selection)=>void;
}
export const ViewContext = createContext<ViewState|null>(null);
export function useView() {
  const view = useContext(ViewContext);
  if (!view) throw new Error("Contexte de vue manquant");
  return view;
}
