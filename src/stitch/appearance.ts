import type { Theme } from "./viewState";

// Aesthetic settings only. Neither these values nor localStorage can alter
// a routing gate, grant an IPC permission, or choose any filesystem path.
export const ACCENTS = Object.freeze({
  forge: {label:"Iris Forge",light:"#65468D",lightHover:"#563A7D",lightContainer:"#E7DDF4",lightOnContainer:"#4D356E",dark:"#CBB4F5",darkHover:"#DCCFFB",darkContainer:"#3D3154",darkOnContainer:"#EEE3FF"},
  blue: {label:"Saphir",light:"#2055A0",lightHover:"#174484",lightContainer:"#DCE8F7",lightOnContainer:"#193B6D",dark:"#8EAFFF",darkHover:"#A7BFFF",darkContainer:"#172746",darkOnContainer:"#C5D6FF"},
  teal: {label:"Jade",light:"#086553",lightHover:"#075044",lightContainer:"#D6EAE2",lightOnContainer:"#074A3D",dark:"#65DFC2",darkHover:"#89E8D0",darkContainer:"#10352E",darkOnContainer:"#A0F0DA"},
  violet: {label:"Améthyste",light:"#6840AD",lightHover:"#53318C",lightContainer:"#E9E0F5",lightOnContainer:"#492977",dark:"#BD9CFF",darkHover:"#D1BAFF",darkContainer:"#30204D",darkOnContainer:"#DCCAFF"},
  rose: {label:"Grenat",light:"#9F2C58",lightHover:"#812245",lightContainer:"#F1DDE5",lightOnContainer:"#712040",dark:"#FFA0B8",darkHover:"#FFB9CB",darkContainer:"#452132",darkOnContainer:"#FFD0DD"},
});
export type Accent = keyof typeof ACCENTS;
export const DEFAULT_ACCENT:Accent="forge";
export const LIGHT_SURFACES=Object.freeze({
  background:"#EAE6EE",lowest:"#F3F0F5",sidebar:"#E4DFEA",card:"#EEEBF1",elevated:"#DED8E7",highest:"#D8D1E2",text:"#282538",muted:"#514A63",
});
export const DARK_SURFACES=Object.freeze({
  background:"#1A1927",lowest:"#151420",sidebar:"#1E1C2C",card:"#252335",elevated:"#2C2A3D",highest:"#353249",text:"#F3F0F7",muted:"#BFB6CD",
});
export function safeAccent(value:unknown):Accent {
  return typeof value==="string"&&Object.prototype.hasOwnProperty.call(ACCENTS,value)?value as Accent:DEFAULT_ACCENT;
}
export function readAppearance():{theme:Theme;accent:Accent} {
  try {
    return {theme:localStorage.getItem("diskforge-theme")==="light"?"light":"dark",accent:safeAccent(localStorage.getItem("diskforge-accent"))};
  } catch { return {theme:"dark",accent:DEFAULT_ACCENT}; }
}
function rgb(hex:string){return [1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)).join(" ");}
export function applyAppearance(theme:Theme,accent:Accent, root=document.documentElement){
  const selected=safeAccent(accent);
  root.classList.toggle("dark",theme==="dark");
  root.dataset.accent=selected;
  root.style.colorScheme=theme;
  const p=ACCENTS[selected];
  const values={
    "accent":theme==="dark"?p.dark:p.light,
    "accent-hover":theme==="dark"?p.darkHover:p.lightHover,
    "light-primary":p.light,
    "light-on-primary":"#F9F6FB",
    "light-primary-container":p.lightContainer,
    "light-on-primary-container":p.lightOnContainer,
    "dark-primary":p.dark,
    "dark-on-primary":"#1A1927",
    "dark-primary-container":p.darkContainer,
    "dark-on-primary-container":p.darkOnContainer,
  };
  Object.entries(values).forEach(([name,hex])=>root.style.setProperty("--forge-"+name,rgb(hex)));
}
export function saveAppearance(theme:Theme,accent:Accent){
  try{localStorage.setItem("diskforge-theme",theme);localStorage.setItem("diskforge-accent",safeAccent(accent));}catch{/* Preferences are optional. */}
}
