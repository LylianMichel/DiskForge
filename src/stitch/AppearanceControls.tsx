import {Moon, Palette, Sun, Check} from "lucide-react";
import {ACCENTS,DEFAULT_ACCENT,type Accent} from "./appearance";
import type {Theme} from "./viewState";
export interface AppearanceSettings {theme:Theme;accent:Accent;setTheme:(theme:Theme)=>void;setAccent:(accent:Accent)=>void}
const secondary="rounded border border-light-outline-variant dark:border-dark-outline-variant px-gutter-sm py-gutter-xs text-label-lg flex items-center gap-gutter-xs";
export function AppearanceControls({settings,expanded}:{settings:AppearanceSettings;expanded:boolean}){
  if(!expanded)return <button type="button" className={secondary+" justify-center w-full"} aria-label="Basculer le thème d’apparence" onClick={()=>settings.setTheme(settings.theme==="dark"?"light":"dark")} title="Changer de thème ; déployez la barre pour choisir l’accent">{settings.theme==="dark"?<Sun className="w-4 h-4" aria-hidden="true"/>:<Moon className="w-4 h-4" aria-hidden="true"/>}</button>;
  return <details className="appearance-panel rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container">
    <summary className="flex items-center gap-gutter-sm px-gutter-sm py-gutter-sm cursor-pointer font-title text-title-md focus-visible:ring-2 focus-visible:ring-accent rounded"><Palette className="w-4 h-4 text-accent" aria-hidden="true"/>Apparence</summary>
    <div className="p-gutter-sm flex flex-col gap-gutter-md">
      <fieldset className="flex flex-col gap-gutter-xs"><legend className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-gutter-xs">Thème</legend>
        <div className="grid grid-cols-2 gap-gutter-xs">
          <button type="button" aria-pressed={settings.theme==="dark"} className={secondary+(settings.theme==="dark"?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setTheme("dark")}><Moon className="w-4 h-4" aria-hidden="true"/>Sombre</button>
          <button type="button" aria-pressed={settings.theme==="light"} className={secondary+(settings.theme==="light"?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setTheme("light")}><Sun className="w-4 h-4" aria-hidden="true"/>Clair doux</button>
        </div>
      </fieldset>
      <fieldset className="flex flex-col gap-gutter-xs"><legend className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-gutter-xs">Couleur d’accent</legend>
        {(Object.keys(ACCENTS) as Accent[]).map(key=><button type="button" key={key} aria-pressed={settings.accent===key} className={secondary+" justify-between w-full"+(settings.accent===key?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setAccent(key)}>
          <span className="flex items-center gap-gutter-sm"><span aria-hidden="true" className="w-4 h-4 rounded-sm border border-light-outline dark:border-dark-outline" style={{backgroundColor:settings.theme==="dark"?ACCENTS[key].dark:ACCENTS[key].light}}/>{ACCENTS[key].label}</span>{settings.accent===key&&<Check className="w-4 h-4 text-accent" aria-hidden="true"/>}
        </button>)}
      </fieldset>
      <button type="button" className={secondary+" justify-center"} onClick={()=>{settings.setTheme("dark");settings.setAccent(DEFAULT_ACCENT);}}>Rétablir Forge</button>
      <p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">Préférences visuelles locales, sans accès supplémentaire aux fichiers.</p>
    </div>
  </details>;
}
