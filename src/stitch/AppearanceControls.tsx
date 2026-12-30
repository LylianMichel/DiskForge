import {Moon, Palette, Sun, Check} from "lucide-react";
import {ACCENTS,DEFAULT_ACCENT,type Accent} from "./appearance";
import type {Theme} from "./viewState";
import {DEFAULT_LOCALE,shellMessage,type DisplayLocale,type ShellMessageKey} from "./locale";
const accentLabels={forge:"appearance.forge",blue:"appearance.blue",teal:"appearance.teal",violet:"appearance.violet",rose:"appearance.rose"} satisfies Record<Accent,ShellMessageKey>;
export interface AppearanceSettings {theme:Theme;accent:Accent;setTheme:(theme:Theme)=>void;setAccent:(accent:Accent)=>void}
const secondary="rounded border border-light-outline-variant dark:border-dark-outline-variant px-gutter-sm py-gutter-xs text-label-lg flex items-center gap-gutter-xs";
export function AppearanceControls({settings,expanded,locale=DEFAULT_LOCALE}:{settings:AppearanceSettings;expanded:boolean;locale?:DisplayLocale}){
  if(!expanded)return <button type="button" className={secondary+" justify-center w-full"} aria-label={shellMessage(locale,"appearance.toggleTheme")} onClick={()=>settings.setTheme(settings.theme==="dark"?"light":"dark")} title={shellMessage(locale,"appearance.toggleThemeTip")}>{settings.theme==="dark"?<Sun className="w-4 h-4" aria-hidden="true"/>:<Moon className="w-4 h-4" aria-hidden="true"/>}</button>;
  return <details className="appearance-panel rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container">
    <summary className="flex items-center gap-gutter-sm px-gutter-sm py-gutter-sm cursor-pointer font-title text-title-md focus-visible:ring-2 focus-visible:ring-accent rounded"><Palette className="w-4 h-4 text-accent" aria-hidden="true"/>{shellMessage(locale,"appearance.title")}</summary>
    <div className="p-gutter-sm flex flex-col gap-gutter-md">
      <fieldset className="flex flex-col gap-gutter-xs"><legend className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-gutter-xs">{shellMessage(locale,"appearance.theme")}</legend>
        <div className="grid grid-cols-2 gap-gutter-xs">
          <button type="button" aria-pressed={settings.theme==="dark"} className={secondary+(settings.theme==="dark"?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setTheme("dark")}><Moon className="w-4 h-4" aria-hidden="true"/>{shellMessage(locale,"appearance.dark")}</button>
          <button type="button" aria-pressed={settings.theme==="light"} className={secondary+(settings.theme==="light"?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setTheme("light")}><Sun className="w-4 h-4" aria-hidden="true"/>{shellMessage(locale,"appearance.light")}</button>
        </div>
      </fieldset>
      <fieldset className="flex flex-col gap-gutter-xs"><legend className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-gutter-xs">{shellMessage(locale,"appearance.accent")}</legend>
        {(Object.keys(ACCENTS) as Accent[]).map(key=><button type="button" key={key} aria-pressed={settings.accent===key} className={secondary+" justify-between w-full"+(settings.accent===key?" bg-light-primary-container dark:bg-dark-primary-container":"")} onClick={()=>settings.setAccent(key)}>
          <span className="flex items-center gap-gutter-sm"><span aria-hidden="true" className="w-4 h-4 rounded-sm border border-light-outline dark:border-dark-outline" style={{backgroundColor:settings.theme==="dark"?ACCENTS[key].dark:ACCENTS[key].light}}/>{shellMessage(locale,accentLabels[key])}</span>{settings.accent===key&&<Check className="w-4 h-4 text-accent" aria-hidden="true"/>}
        </button>)}
      </fieldset>
      <button type="button" className={secondary+" justify-center"} onClick={()=>{settings.setTheme("dark");settings.setAccent(DEFAULT_ACCENT);}}>{shellMessage(locale,"appearance.reset")}</button>
      <p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{shellMessage(locale,"appearance.localOnly")}</p>
    </div>
  </details>;
}
