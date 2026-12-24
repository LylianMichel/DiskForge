import { ArrowLeftRight, Copy, FileWarning, FolderTree, FileSpreadsheet, Gamepad2, HardDrive, History, LayoutDashboard, LayoutGrid, PanelLeftClose } from "lucide-react";
import type { Page } from "./viewState";
import { navigationSections, NAVIGATION_LAYOUT, type NavigationLayout } from "./moduleRegistry";
const icons = { dashboard:LayoutDashboard, disques:HardDrive, treemap:LayoutGrid, explorateur:FolderTree, "fichiers-volumineux":FileWarning, doublons:Copy, transfert:ArrowLeftRight, historique:History, jeux:Gamepad2, rapports:FileSpreadsheet } satisfies Record<Page,typeof LayoutDashboard>;
export function Sidebar({page,expanded,toggleSidebar,native=false,layout=NAVIGATION_LAYOUT}: {page: Page | null;expanded:boolean;toggleSidebar:()=>void;native?:boolean;layout?:NavigationLayout}) {
return (
<aside id="app-sidebar" className={"min-h-screen  shrink-0 bg-light-surface-container-low dark:bg-dark-surface-container-low border-r border-light-outline-variant dark:border-dark-outline-variant flex flex-col justify-between transition-colors duration-panel-slide ease-panel-slide" + (expanded ? " w-60" : " w-16")}>
<div className="flex flex-col">
<div className="h-14 px-gutter-lg flex items-center justify-between border-b border-light-outline-variant dark:border-dark-outline-variant">
<a className="flex items-center gap-gutter-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent rounded" href="#/dashboard" aria-label="DiskForge">
<span className="w-7 h-7 rounded bg-accent flex items-center justify-center text-dark-on-primary shrink-0">
<svg className="w-4 h-4 fill-none stroke-current" viewBox="0 0 24 24" strokeWidth="2.2" aria-hidden="true">
<rect x="3" y="4" width="18" height="16" rx="2">
</rect>
<path d="M7 15h4M16 15h1M3 10h18">
</path>
</svg>
</span>
<span className="font-title text-title-md tracking-tight text-light-on-surface dark:text-dark-on-surface" data-sidebar-label="" hidden={!expanded}>{"DiskForge"}</span>
</a>
<button className="p-gutter-xs rounded text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high hover:text-light-on-surface dark:hover:text-dark-on-surface focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent transition-colors duration-state-change" id="sidebar-toggle" type="button" aria-expanded={expanded} aria-label={expanded ? "Réduire la barre latérale" : "Développer la barre latérale"} onClick={toggleSidebar}>
<PanelLeftClose className="w-4 h-4" aria-hidden="true" />
</button>
</div>
<nav className="p-gutter-sm flex flex-col gap-gutter-xs" aria-label="Navigation principale">
{navigationSections(layout).map(section=><div key={section.group??"legacy"} className="flex flex-col gap-gutter-xs">
{section.group&&<span className="px-gutter-md pt-gutter-xs text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{section.group}</span>}
{section.entries.map(entry=>{
const Icon=icons[entry.page];
const active=page===entry.page;
return <a key={entry.page} href={"#/"+entry.page} aria-label={entry.label} title={entry.label} aria-current={active?"page":undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (active ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
{entry.page==="doublons"?<><span className="flex items-center gap-gutter-md"><Icon className="w-4 h-4 shrink-0" aria-hidden="true"/><span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{entry.label}</span></span><span className="px-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface-variant dark:text-dark-on-surface-variant font-mono text-mono-sm tabular-nums" data-sidebar-label="" hidden={!expanded}>{native?"":"14"}</span></>:<><Icon className="w-4 h-4 shrink-0" aria-hidden="true"/><span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{entry.label}</span></>}
</a>;
})}
</div>)}
</nav>
</div>
<div className="p-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-xs">
<div className="flex items-center gap-gutter-sm"><span className="w-2 h-2 rounded-full bg-light-success dark:bg-dark-success shrink-0" aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{native?"Mode natif • actions confirmées":"Mode démonstration • local"}</span></div>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{native?"DiskForge • Tauri":"DiskForge • aperçu Stitch"}</span>
</div>
</aside>
);
}
