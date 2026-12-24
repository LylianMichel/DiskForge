import type {ReactNode} from "react";
import {storageModuleRoute} from "./StorageModuleScreen";
import {storageNavigation} from "./storageNavigation";
import {AppearanceControls,type AppearanceSettings} from "./AppearanceControls";
import { Archive, Cloud, LockKeyhole, RotateCcw, FolderSync, ShieldAlert, ArrowLeftRight, Copy, FileWarning, FolderTree, FileSpreadsheet, Gamepad2, HardDrive, History, LayoutDashboard, LayoutGrid, PanelLeftClose } from "lucide-react";
import type { Page } from "./viewState";
import { navigationSections, NAVIGATION_LAYOUT, type NavigationLayout } from "./moduleRegistry";
const previewIcons={synchronisation:FolderSync,conflits:ShieldAlert,sauvegardes:Archive,homecloud:Cloud,"partages-cloud":LockKeyhole,"restauration-cloud":RotateCcw};
const icons = { dashboard:LayoutDashboard, disques:HardDrive, treemap:LayoutGrid, explorateur:FolderTree, "fichiers-volumineux":FileWarning, doublons:Copy, transfert:ArrowLeftRight, historique:History, jeux:Gamepad2, rapports:FileSpreadsheet } satisfies Record<Page,typeof LayoutDashboard>;
export function Sidebar({page,expanded,toggleSidebar,native=false,layout=NAVIGATION_LAYOUT,appearance,futureRoute,syncPreviewAvailable=false,operationNotifications}: {operationNotifications?:ReactNode;syncPreviewAvailable?:boolean;futureRoute?:string|null;page: Page | null;expanded:boolean;toggleSidebar:()=>void;native?:boolean;layout?:NavigationLayout;appearance?:AppearanceSettings}) {
return (
<aside id="app-sidebar" className={"min-h-screen  shrink-0 bg-light-surface-container-low dark:bg-dark-surface-container-low border-r border-light-outline-variant dark:border-dark-outline-variant flex flex-col justify-between transition-colors duration-panel-slide ease-panel-slide" + (expanded ? " w-[232px]" : " w-16")}>
<div className="flex flex-col">
<div className="h-14 px-gutter-lg flex items-center justify-between border-b border-light-outline-variant dark:border-dark-outline-variant">
<a className="flex items-center gap-gutter-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent rounded" href="#/dashboard" aria-label="DiskForge Ultimate">
<span className="w-7 h-7 rounded bg-accent flex items-center justify-center text-light-on-primary dark:text-dark-on-primary shrink-0">
<svg className="w-4 h-4 fill-none stroke-current" viewBox="0 0 24 24" strokeWidth="2.2" aria-hidden="true">
<rect x="3" y="4" width="18" height="16" rx="2">
</rect>
<path d="M7 15h4M16 15h1M3 10h18">
</path>
</svg>
</span>
<span className="font-title text-title-md tracking-tight text-light-on-surface dark:text-dark-on-surface" data-sidebar-label="" hidden={!expanded}>DiskForge <span className="text-accent">Ultimate</span></span>
</a>
<button className="p-gutter-xs rounded text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high hover:text-light-on-surface dark:hover:text-dark-on-surface focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent transition-colors duration-state-change" id="sidebar-toggle" type="button" aria-expanded={expanded} aria-label={expanded ? "Réduire la barre latérale" : "Développer la barre latérale"} onClick={toggleSidebar}>
<PanelLeftClose className="w-4 h-4" aria-hidden="true" />
</button>
</div>
<nav className="p-gutter-sm flex flex-col gap-gutter-xs" aria-label="Navigation principale">
{(layout==="grouped"?storageNavigation():navigationSections(layout).map(section=>({...section,availability:undefined,previews:[]}))).map(section=><div key={section.group??"legacy"} className="flex flex-col gap-gutter-xs">
{section.group&&<span className="px-gutter-md pt-gutter-xs text-label-sm uppercase tracking-wide text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{section.group}</span>}
{section.availability&&<span className="px-gutter-md py-gutter-xs text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{section.group==="SyncForge"&&syncPreviewAvailable?"Outils locaux · actions explicites":section.availability}</span>}
{section.entries.map(entry=>{
const Icon=icons[entry.page];
const active=page===entry.page;
return <a data-live-route="" key={entry.page} href={"#/"+entry.page} aria-label={entry.label} title={entry.label} aria-current={active?"page":undefined} className={"flex items-center gap-gutter-md px-gutter-md py-[6px] rounded transition-colors duration-state-change" + (active ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<Icon className="w-4 h-4 shrink-0" aria-hidden="true"/><span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{entry.label}</span>
</a>;
})}
{section.previews.map(entry=>{
  const Icon=previewIcons[entry.route as keyof typeof previewIcons];
  const active=futureRoute!=null&&storageModuleRoute(futureRoute)===entry.route;
  const localPreview=syncPreviewAvailable&&(entry.route==="synchronisation"||entry.route==="conflits");
  return <a key={entry.route} href={"#/"+entry.route} data-future-route={entry.route} aria-label={entry.label+(localPreview?" — outils locaux à confirmer":" — aperçu de disponibilité")} title={entry.label+(localPreview?" — outils locaux, sans synchronisation automatique":" — aperçu, opérations indisponibles")} aria-current={active?"page":undefined} className={"flex items-center gap-gutter-sm px-gutter-md py-[6px] rounded transition-colors duration-state-change "+(active?"bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container":"text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
    <Icon className="w-4 h-4 shrink-0" aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="text-label-lg">{entry.label}</span>
  </a>;
})}
</div>)}
</nav>
</div>
<div className="p-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-xs">
{operationNotifications}
{appearance&&<AppearanceControls settings={appearance} expanded={expanded}/>}
<div className="flex items-center gap-gutter-sm"><span className="w-2 h-2 rounded-full bg-light-success dark:bg-dark-success shrink-0" aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{native?"Mode natif • choix explicites":"Mode démonstration • local"}</span></div>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{native?"Storage Suite • Tauri":"DiskForge • aperçu Stitch"}</span>
</div>
</aside>
);
}
