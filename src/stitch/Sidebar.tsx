import type {ReactNode} from "react";
import {storageModuleRoute} from "./StorageModuleScreen";
import {storageNavigation} from "./storageNavigation";
import {AppearanceControls,type AppearanceSettings} from "./AppearanceControls";
import { Archive, Cloud, LockKeyhole, RotateCcw, FolderSync, ShieldAlert, ArrowLeftRight, Copy, FileWarning, FolderTree, FileSpreadsheet, Gamepad2, HardDrive, History, LayoutDashboard, LayoutGrid, PanelLeftClose } from "lucide-react";
import type { Page } from "./viewState";
import { navigationSections, NAVIGATION_LAYOUT, type NavigationGroup, type NavigationLayout } from "./moduleRegistry";
import {DEFAULT_LOCALE,shellMessage,type DisplayLocale,type ShellMessageKey} from "./locale";
const previewIcons={synchronisation:FolderSync,conflits:ShieldAlert,sauvegardes:Archive,homecloud:Cloud,"partages-cloud":LockKeyhole,"restauration-cloud":RotateCcw};
// Display mappings only. Registry, hrefs, section keys, tones and capability checks never change with locale.
const pageLabels={dashboard:"navigation.dashboard",disques:"navigation.disks",treemap:"navigation.treemap",explorateur:"navigation.explorer","fichiers-volumineux":"navigation.largeFiles",doublons:"navigation.duplicates",transfert:"navigation.transfer",historique:"navigation.history",jeux:"navigation.games",rapports:"navigation.reports"} satisfies Record<Page,ShellMessageKey>;
const previewLabels={synchronisation:"navigation.syncPreview",conflits:"navigation.conflicts",sauvegardes:"navigation.backups",homecloud:"navigation.cloudExplorer","partages-cloud":"navigation.cloudPermissions","restauration-cloud":"navigation.cloudRestore"} satisfies Record<keyof typeof previewIcons,ShellMessageKey>;
const groupLabels={"Aperçu":"navigation.overview","Analyse":"navigation.analysis","Fichiers":"navigation.files","Opérations":"navigation.operations","Synchronisation":"navigation.sync","Intégrations":"navigation.integrations","Préférences":"navigation.preferences"} satisfies Record<NavigationGroup|"Aperçu",ShellMessageKey>;
function displayGroup(group:string,locale:DisplayLocale){
  return Object.prototype.hasOwnProperty.call(groupLabels,group)?shellMessage(locale,groupLabels[group as keyof typeof groupLabels]):group;
}
function suffix(label:string){return " — "+label.charAt(0).toLowerCase()+label.slice(1);}
/* Colors supplement explicit section labels rather than encoding availability. */
const moduleTones:Record<string,string>={
  "Aperçu":"text-light-module-overview dark:text-dark-module-overview",
  "DiskForge":"text-light-module-disk dark:text-dark-module-disk",
  "FileForge":"text-light-module-file dark:text-dark-module-file",
  "SyncForge":"text-light-module-sync dark:text-dark-module-sync",
};
function moduleTone(group:string|null){return group?moduleTones[group]??"":"";}
const icons = { dashboard:LayoutDashboard, disques:HardDrive, treemap:LayoutGrid, explorateur:FolderTree, "fichiers-volumineux":FileWarning, doublons:Copy, transfert:ArrowLeftRight, historique:History, jeux:Gamepad2, rapports:FileSpreadsheet } satisfies Record<Page,typeof LayoutDashboard>;
export function Sidebar({page,expanded,toggleSidebar,native=false,layout=NAVIGATION_LAYOUT,appearance,futureRoute,syncPreviewAvailable=false,operationNotifications,locale=DEFAULT_LOCALE}: {locale?:DisplayLocale;operationNotifications?:ReactNode;syncPreviewAvailable?:boolean;futureRoute?:string|null;page: Page | null;expanded:boolean;toggleSidebar:()=>void;native?:boolean;layout?:NavigationLayout;appearance?:AppearanceSettings}) {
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
<span className="font-title text-title-md tracking-tight text-light-on-surface dark:text-dark-on-surface" data-sidebar-label="" hidden={!expanded}>DiskForge <span className="font-normal text-light-on-surface-variant dark:text-dark-on-surface-variant">Ultimate</span></span>
</a>
<button className="p-gutter-xs rounded text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high hover:text-light-on-surface dark:hover:text-dark-on-surface focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent transition-colors duration-state-change" id="sidebar-toggle" type="button" aria-controls="app-navigation" aria-expanded={expanded} aria-label={shellMessage(locale,expanded?"shell.sidebarCollapse":"shell.sidebarExpand")} onClick={toggleSidebar}>
<PanelLeftClose className="w-4 h-4" aria-hidden="true" />
</button>
</div>
<nav id="app-navigation" className="p-gutter-sm flex flex-col gap-gutter-sm" aria-label={shellMessage(locale,"shell.navigation")}>
{(layout==="grouped"?storageNavigation():navigationSections(layout).map(section=>({...section,availability:undefined,previews:[]}))).map(section=><div key={section.group??"legacy"} data-navigation-section={section.group??"legacy"} className="flex flex-col gap-0.5">
{section.group&&<span className="px-gutter-md pt-gutter-xs text-label-sm font-semibold text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{displayGroup(section.group,locale)}</span>}
{section.availability&&<span className="px-gutter-md py-gutter-xs text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{section.group==="SyncForge"?shellMessage(locale,syncPreviewAvailable?"shell.localPreview":"availability.inProgress"):section.group==="HomeCloud"?shellMessage(locale,"availability.unavailable"):section.availability}</span>}
{section.entries.map(entry=>{
const Icon=icons[entry.page];
const active=page===entry.page;
const label=shellMessage(locale,pageLabels[entry.page]);
return <a data-live-route="" key={entry.page} href={"#/"+entry.page} aria-label={label} title={label} aria-current={active?"page":undefined} className={"flex min-h-9 items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded-md transition-colors duration-state-change" + (active ? " bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface dark:text-dark-on-surface font-semibold" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<Icon className={"w-4 h-4 shrink-0 "+moduleTone(section.group)} data-module-icon={moduleTone(section.group)?true:undefined} aria-hidden="true"/><span className="min-w-0 break-words text-label-lg" data-sidebar-label="" hidden={!expanded}>{label}</span>
</a>;
})}
{section.previews.map(entry=>{
  const Icon=previewIcons[entry.route as keyof typeof previewIcons];
  const key=previewLabels[entry.route as keyof typeof previewLabels];
  const label=key?shellMessage(locale,key):entry.label;
  const active=futureRoute!=null&&storageModuleRoute(futureRoute)===entry.route;
  const localPreview=syncPreviewAvailable&&(entry.route==="synchronisation"||entry.route==="conflits");
  return <a key={entry.route} href={"#/"+entry.route} data-future-route={entry.route} aria-label={label+suffix(shellMessage(locale,localPreview?"shell.previewLocalName":"shell.previewUnavailableName"))} title={label+suffix(shellMessage(locale,localPreview?"shell.previewLocalTitle":"shell.previewUnavailableTitle"))} aria-current={active?"page":undefined} className={"flex min-h-9 items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded-md transition-colors duration-state-change "+(active?"bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface dark:text-dark-on-surface":"text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
    <Icon className={"w-4 h-4 shrink-0 "+moduleTone(section.group)} data-module-icon={moduleTone(section.group)?true:undefined} aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="min-w-0 break-words text-label-lg">{label}</span>
  </a>;
})}
</div>)}
</nav>
</div>
<div className="p-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-xs">
{operationNotifications}
{appearance&&<AppearanceControls settings={appearance} expanded={expanded} locale={locale}/>}
<div className="flex items-center gap-gutter-sm"><span className={"w-2 h-2 rounded-full shrink-0 "+(native?"bg-light-success dark:bg-dark-success":"bg-light-outline dark:bg-dark-outline")} aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{shellMessage(locale,native?"shell.nativeMode":"shell.demoMode")}</span></div>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{native?"Storage Suite • Tauri":shellMessage(locale,"shell.demoFooter")}</span>
</div>
</aside>
);
}
