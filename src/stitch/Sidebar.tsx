import { ArrowLeftRight, Copy, FileWarning, FolderTree, FileSpreadsheet, Gamepad2, HardDrive, History, LayoutDashboard, LayoutGrid, PanelLeftClose } from "lucide-react";
import type { Page } from "./viewState";
export function Sidebar({page,expanded,toggleSidebar,native=false}: {page: Page;expanded:boolean;toggleSidebar:()=>void;native?:boolean}) {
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
<a href="#/dashboard" aria-label="Tableau de bord" title="Tableau de bord" aria-current={page === "dashboard" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "dashboard" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<LayoutDashboard className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Tableau de bord"}</span>
</a>
<a href="#/disques" aria-label="Disques" title="Disques" aria-current={page === "disques" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "disques" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<HardDrive className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Disques"}</span>
</a>
<a href="#/treemap" aria-label="Cartographie Treemap" title="Cartographie Treemap" aria-current={page === "treemap" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "treemap" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<LayoutGrid className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Cartographie Treemap"}</span>
</a>
<a href="#/explorateur" aria-label="Explorateur" title="Explorateur" aria-current={page === "explorateur" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "explorateur" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<FolderTree className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Explorateur"}</span>
</a>
<a href="#/fichiers-volumineux" aria-label="Fichiers volumineux" title="Fichiers volumineux" aria-current={page === "fichiers-volumineux" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "fichiers-volumineux" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<FileWarning className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Fichiers volumineux"}</span>
</a>
<a href="#/doublons" aria-label="Doublons" title="Doublons" aria-current={page === "doublons" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "doublons" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<span className="flex items-center gap-gutter-md">
<Copy className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Doublons"}</span>
</span>
<span className="px-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface-variant dark:text-dark-on-surface-variant font-mono text-mono-sm tabular-nums" data-sidebar-label="" hidden={!expanded}>{native?"": "14"}</span>
</a>
<a href="#/transfert" aria-label="Assistant de transfert" title="Assistant de transfert" aria-current={page === "transfert" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "transfert" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<ArrowLeftRight className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Assistant de transfert"}</span>
</a>
<a href="#/historique" aria-label="Historique" title="Historique" aria-current={page === "historique" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "historique" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<History className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>{"Historique"}</span>
</a>
<a href="#/jeux" aria-label="Bibliothèques de jeux" title="Bibliothèques de jeux" aria-current={page === "jeux" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "jeux" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<Gamepad2 className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>Bibliothèques de jeux</span>
</a>
<a href="#/rapports" aria-label="Rapports et restauration" title="Rapports et restauration" aria-current={page === "rapports" ? "page" : undefined} className={"flex items-center gap-gutter-md px-gutter-md py-gutter-sm rounded transition-colors duration-state-change" + (page === "rapports" ? " bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container font-medium" : " text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high")}>
<FileSpreadsheet className="w-4 h-4 shrink-0" aria-hidden="true" />
<span className="text-label-lg" data-sidebar-label="" hidden={!expanded}>Rapports et restauration</span>
</a>
</nav>
</div>
<div className="p-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-xs">
<div className="flex items-center gap-gutter-sm"><span className="w-2 h-2 rounded-full bg-light-success dark:bg-dark-success shrink-0" aria-hidden="true"/><span data-sidebar-label="" hidden={!expanded} className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{native?"Mode natif • actions confirmées":"Mode démonstration • local"}</span></div>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" data-sidebar-label="" hidden={!expanded}>{native?"DiskForge • Tauri":"DiskForge • aperçu Stitch"}</span>
</div>
</aside>
);
}
