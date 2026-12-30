import { FlaskConical, Folder, FolderOpen, FolderOutput, FolderX, Loader2, ShieldAlert, Sun } from "lucide-react";
import { useView } from "./viewState";
import { FileForgePaginationDemo } from "./FileForgePagination";
import { FEATURE_FLAGS, MODULES } from "./moduleRegistry";

import { DEFAULT_LOCALE, type DisplayLocale } from "./locale";
import { demoWorkflowMessage } from "./demoWorkflowLocale";

export function Explorateur({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:Parameters<typeof demoWorkflowMessage>[1])=>demoWorkflowMessage(locale,key);
  const { state, setState, theme, toggleTheme, notify, query, setQuery } = useView();
  return (
<div className="flex-1 flex flex-col min-w-0">
<header className="h-14 px-gutter-xl bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-md">
<h1 className="font-headline text-headline-md">{t("Explorateur de fichiers")}</h1>
<span className="inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant">
<FlaskConical className="w-3.5 h-3.5 text-accent" aria-hidden="true" />
<span className="text-label-sm">{t("Données fictives • Aperçu")}</span>
</span>
</div>
<div className="flex items-center gap-gutter-md">
<div className="inline-flex items-center rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xs gap-gutter-xs" role="group" aria-label={t("Simuler l'état du backend Tauri")}>
<button type="button" data-state-btn="normal" aria-pressed={state === "normal"} onClick={() => setState("normal")} className={state === "normal" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{"Normal"}</button>
<button type="button" data-state-btn="loading" aria-pressed={state === "loading"} onClick={() => setState("loading")} className={state === "loading" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Chargement")}</button>
<button type="button" data-state-btn="error" aria-pressed={state === "error"} onClick={() => setState("error")} className={state === "error" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Erreur IPC")}</button>
<button type="button" data-state-btn="unavailable" aria-pressed={state === "unavailable"} onClick={() => setState("unavailable")} className={state === "unavailable" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Indisponible")}</button>
</div>
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? "Mode clair" : "Mode sombre"}</span>
</button>
<a className="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-accent-hover dark:hover:bg-accent" href="#/transfert">
<FolderOutput className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Déplacer")}</span>
</a>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-lg">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{"tauri::invoke(\"list_directory_entries\", { path: \"C:\\\\Users\\\\dev\" })…"}</span>
</div>
<div className="h-80 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<ShieldAlert className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Accès refusé par Windows ACL (`C:\\System Volume Information`)")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Ce répertoire système protégé nécessite une élévation SYSTEM pour être listé.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir au dossier parent")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<FolderX className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Chemin introuvable ou volume démonté")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Le chemin demandé n'existe plus sur le système de fichiers local.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir à C:\\")}</button>
</section>
<div className="flex flex-col gap-gutter-lg" data-state-panel="normal" hidden={state !== "normal"}>
<div className="flex flex-wrap items-center justify-between gap-gutter-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md px-gutter-lg py-gutter-sm">
<div className="flex items-center gap-gutter-sm font-mono text-mono-md">
<FolderOpen className="w-4 h-4 text-accent" aria-hidden="true" />
<span>{"C:\\Users\\dev"}</span>
</div>
<div className="flex items-center gap-gutter-sm">
<input className="rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant text-body-sm px-gutter-md py-gutter-xs focus:ring-accent focus:border-accent" id="explorer-search" type="search" placeholder={t("Filtrer par nom…")} aria-label={t("Filtrer les fichiers")} value={query} onChange={e => setQuery(e.currentTarget.value)} />
</div>
</div>
<div className="grid grid-cols-1 lg:grid-cols-12 gap-gutter-lg items-start">
<aside className="lg:col-span-4 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-md flex flex-col gap-gutter-xs">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant px-gutter-sm pb-gutter-xs">{t("Arborescence C:\\")}</span>
<button className="flex items-center justify-between px-gutter-sm py-gutter-xs rounded bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container text-body-sm font-medium" type="button" onClick={() => notify(t("Interaction de démonstration, non reliée au système."))}>
<span className="flex items-center gap-gutter-sm">
<Folder className="w-4 h-4 text-accent" aria-hidden="true" />{"Users\\dev"}</span>
<span className="font-mono text-mono-sm tabular-nums">{t("683,3 Go")}</span>
</button>
<button className="flex items-center justify-between px-gutter-sm py-gutter-xs rounded hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high text-body-sm" type="button" onClick={() => notify(t("Interaction de démonstration, non reliée au système."))}>
<span className="flex items-center gap-gutter-sm pl-gutter-md">
<Folder className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-hidden="true" />{"VirtualBox VMs"}</span>
<span className="font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("384,2 Go")}</span>
</button>
<button className="flex items-center justify-between px-gutter-sm py-gutter-xs rounded hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high text-body-sm" type="button" onClick={() => notify(t("Interaction de démonstration, non reliée au système."))}>
<span className="flex items-center gap-gutter-sm pl-gutter-md">
<Folder className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-hidden="true" />{"AppData\\Local"}</span>
<span className="font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("214,5 Go")}</span>
</button>
<button className="flex items-center justify-between px-gutter-sm py-gutter-xs rounded hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high text-body-sm" type="button" onClick={() => notify(t("Interaction de démonstration, non reliée au système."))}>
<span className="flex items-center gap-gutter-sm pl-gutter-md">
<Folder className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-hidden="true" />{".cargo"}</span>
<span className="font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("84,6 Go")}</span>
</button>
</aside>
<div className="lg:col-span-8 rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container overflow-hidden">
<table className="w-full text-left border-collapse">
<thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant">
<tr>
<th className="px-gutter-lg py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Nom")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-accent" scope="col">
<span className="text-label-sm uppercase">{t("Taille")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Part")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Modifié")}</span>
</th>
</tr>
</thead>
<tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant" id="explorer-tbody">
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-name="virtualbox vms" hidden={!"virtualbox vms".includes(query.toLocaleLowerCase("fr"))}>
<td className="px-gutter-lg py-gutter-md flex items-center gap-gutter-sm">
<Folder className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-body-md font-medium">{"VirtualBox VMs"}</span>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("384,2 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("56,2 %")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"22/12/2026"}</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-name="appdata" hidden={!"appdata".includes(query.toLocaleLowerCase("fr"))}>
<td className="px-gutter-lg py-gutter-md flex items-center gap-gutter-sm">
<Folder className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-body-md font-medium">{"AppData"}</span>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("214,5 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("31,4 %")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"23/12/2026"}</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-name=".cargo" hidden={!".cargo".includes(query.toLocaleLowerCase("fr"))}>
<td className="px-gutter-lg py-gutter-md flex items-center gap-gutter-sm">
<Folder className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-hidden="true" />
<span className="text-body-md font-medium">{".cargo"}</span>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("84,6 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("12,4 %")}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"21/12/2026"}</td>
</tr>
</tbody>
</table>
</div>
</div>
</div>
{FEATURE_FLAGS.fileforge && MODULES.fileforge.available && state === "normal" && <FileForgePaginationDemo locale={locale}/>}
</main>
</div>
  );
}
