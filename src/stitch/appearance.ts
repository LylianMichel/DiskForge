import type { Theme } from "./viewState";

// Aesthetic settings only. Neither these values nor localStorage can alter
// a routing gate, grant an IPC permission, or choose any filesystem path.
export const ACCENTS = Object.freeze({
  forge: {label:"Cuivre Forge",light:"#A3370C",lightHover:"#872D0C",lightContainer:"#F4DDCC",lightOnContainer:"#6C270E",dark:"#F97316",darkHover:"#FB923C",darkContainer:"#341100",darkOnContainer:"#FFB690"},
  blue: {label:"Saphir",light:"#2055A0",lightHover:"#174484",lightContainer:"#DCE8F7",lightOnContainer:"#193B6D",dark:"#8EAFFF",darkHover:"#A7BFFF",darkContainer:"#172746",darkOnContainer:"#C5D6FF"},
  teal: {label:"Jade",light:"#086553",lightHover:"#075044",lightContainer:"#D6EAE2",lightOnContainer:"#074A3D",dark:"#65DFC2",darkHover:"#89E8D0",darkContainer:"#10352E",darkOnContainer:"#A0F0DA"},
  violet: {label:"Améthyste",light:"#6840AD",lightHover:"#53318C",lightContainer:"#E9E0F5",lightOnContainer:"#492977",dark:"#BD9CFF",darkHover:"#D1BAFF",darkContainer:"#30204D",darkOnContainer:"#DCCAFF"},
  rose: {label:"Grenat",light:"#9F2C58",lightHover:"#812245",lightContainer:"#F1DDE5",lightOnContainer:"#712040",dark:"#FFA0B8",darkHover:"#FFB9CB",darkContainer:"#452132",darkOnContainer:"#FFD0DD"},
});
export type Accent = keyof typeof ACCENTS;
export const DEFAULT_ACCENT:Accent="forge";
export const LIGHT_SURFACES=Object.freeze({
  background:"#F2EEE7",lowest:"#FCF9F3",sidebar:"#EDE8DF",card:"#F8F5EF",
  elevated:"#E9E3D8",highest:"#DED7CC",text:"#24211F",muted:"#514C45",
});
export const DARK_SURFACES=Object.freeze({
  background:"#0C0E12",lowest:"#090B0E",sidebar:"#101318",card:"#15191F",
  elevated:"#1C2129",highest:"#292F38",text:"#F1F5F9",muted:"#A0AAB8",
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
    "light-on-primary":"#FCF9F3",
    "light-primary-container":p.lightContainer,
    "light-on-primary-container":p.lightOnContainer,
    "dark-primary":p.dark,
    "dark-on-primary":"#0C0E12",
    "dark-primary-container":p.darkContainer,
    "dark-on-primary-container":p.darkOnContainer,
  };
  Object.entries(values).forEach(([name,hex])=>root.style.setProperty("--forge-"+name,rgb(hex)));
}
export function saveAppearance(theme:Theme,accent:Accent){
  try{localStorage.setItem("diskforge-theme",theme);localStorage.setItem("diskforge-accent",safeAccent(accent));}catch{/* Preferences are optional. */}
}
