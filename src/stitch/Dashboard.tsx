import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {demoCopy,type DemoCopyKey} from "./demoLocale";
import { Activity, AlertOctagon, Copy, Database, FlaskConical, FolderArchive, Gauge, Loader2, ScanLine, Sparkles, Sun, Unplug } from "lucide-react";
import { useView } from "./viewState";

export function Dashboard({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const { state, setState, theme, toggleTheme, simulateRefresh } = useView();
  return (
<div lang={safeDisplayLocale(locale)} className="flex-1 flex flex-col min-w-0">
<header className="min-h-14 py-gutter-xs px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-md">
<div className="flex flex-wrap items-center gap-gutter-md min-w-0 max-w-full">
<h1 className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface shrink-0">{t("Tableau de bord")}</h1>
<span className="inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant shrink-0">
<FlaskConical className="w-3.5 h-3.5 text-accent" aria-hidden="true" />
<span className="text-label-sm">{t("Données fictives")}</span>
</span>
</div>
<div className="flex flex-wrap items-center gap-gutter-sm min-w-0 max-w-full">
<div className="inline-flex flex-wrap items-center rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xs gap-gutter-xs" role="group" aria-label={t("Simuler l'état du backend Tauri")}>
<button type="button" data-state-btn="normal" aria-pressed={state === "normal"} onClick={() => setState("normal")} className={state === "normal" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Normal")}</button>
<button type="button" data-state-btn="loading" aria-pressed={state === "loading"} onClick={() => setState("loading")} className={state === "loading" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Chargement")}</button>
<button type="button" data-state-btn="error" aria-pressed={state === "error"} onClick={() => setState("error")} className={state === "error" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Erreur IPC")}</button>
<button type="button" data-state-btn="unavailable" aria-pressed={state === "unavailable"} onClick={() => setState("unavailable")} className={state === "unavailable" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Indisponible")}</button>
</div>
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface dark:text-dark-on-surface hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high transition-colors duration-state-change shrink-0" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? t("Mode clair") : t("Mode sombre")}</span>
</button>
<button className="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-accent-hover dark:hover:bg-accent transition-colors duration-state-change shrink-0" type="button" onClick={() => simulateRefresh()} title={t("Simulation uniquement — aucune sonde réelle")}>
<ScanLine className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Analyser tout")}</span>
</button>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-xl">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"scan_all_volumes\") — Lecture des tables MFT NTFS en cours…")}</span>
</div>
<div className="grid grid-cols-1 md:grid-cols-4 gap-gutter-lg">
<div className="h-28 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
<div className="h-28 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
<div className="h-28 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
<div className="h-28 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</div>
<div className="h-64 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div className="flex flex-col gap-gutter-xs">
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Échec de la sonde Rust/Tauri (`ERR_NTFS_LOCK`)")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Le service d'indexation bas niveau n'a pas pu obtenir un accès exclusif en lecture sur le volume C:\\. Vérifiez les privilèges administrateur Windows.")}</p>
<span className="font-mono text-mono-sm text-light-on-error-container dark:text-dark-on-error-container">{t("Code IPC : 0x80070005 • tauri::command::scan_volume")}</span>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg shrink-0" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Réessayer la sonde")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<Unplug className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Télémétrie de stockage indisponible")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant max-w-prose">{t("Aucun rapport d'analyse en cache n'est disponible pour la session courante. Connectez un volume ou lancez un premier balayage.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir aux données")}</button>
</section>
<div className="flex flex-col gap-gutter-xl" data-state-panel="normal" hidden={state !== "normal"}>
<section className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-gutter-lg items-stretch">
<article className="h-full bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md">
<header className="flex items-center justify-between">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Capacité totale")}</span>
<Database className="w-4 h-4 text-accent" aria-hidden="true" />
</header>
<div className="flex flex-col gap-gutter-xs">
<p className="font-display text-display-lg tabular-nums">{t("7,36 To")}</p>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("5,14 To utilisés • 3 disques actifs")}</p>
</div>
</article>
<article className="h-full bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md">
<header className="flex items-center justify-between">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Espace récupérable")}</span>
<Sparkles className="w-4 h-4 text-accent" aria-hidden="true" />
</header>
<div className="flex flex-col gap-gutter-xs">
<p className="font-display text-display-lg tabular-nums text-accent">{t("342,8 Go")}</p>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Doublons (118 Go) + Caches (224 Go)")}</p>
</div>
</article>
<article className="h-full bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md">
<header className="flex items-center justify-between">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Santé SMART globale")}</span>
<Activity className="w-4 h-4 text-light-success dark:text-dark-success" aria-hidden="true" />
</header>
<div className="flex flex-col gap-gutter-xs">
<p className="font-display text-display-lg tabular-nums">{"96 %"}</p>
<p className="font-mono text-mono-sm text-light-warning dark:text-dark-warning">{t("1 alerte mineure sur Archive (E:)")}</p>
</div>
</article>
<article className="h-full bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md">
<header className="flex items-center justify-between">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Débit indexation")}</span>
<Gauge className="w-4 h-4 text-accent" aria-hidden="true" />
</header>
<div className="flex flex-col gap-gutter-xs">
<p className="font-display text-display-lg tabular-nums">{t("4,2 Go/s")}</p>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("1 842 910 entrées MFT lues en 3,4 s")}</p>
</div>
</article>
</section>
<section className="grid grid-cols-1 lg:grid-cols-12 gap-gutter-lg items-stretch">
<article className="lg:col-span-7 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col gap-gutter-lg">
<header className="flex items-center justify-between gap-gutter-md">
<div>
<h2 className="font-title text-title-md">{t("Répartition par typologie de fichiers")}</h2>
<p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Agrégation des volumes montés (C:, D:, E:)")}</p>
</div>
<select className="rounded bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-body-sm px-gutter-md py-gutter-xs focus:ring-accent focus:border-accent" id="dash-volume-filter" aria-label={t("Filtrer par volume")}>
<option value="all">{t("Tous les volumes (5,14 To)")}</option>
<option value="c">{t("C:\\ Système NVMe0 (1,54 To)")}</option>
<option value="d">{t("D:\\ Projets & Jeux (1,18 To)")}</option>
<option value="e">{t("E:\\ Archive HDD (2,42 To)")}</option>
</select>
</header>
<div className="w-full h-5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden flex gap-0.5">
<div className="bg-accent" style={{"width": "34%"}} title={t("Machines virtuelles & ISO (34 %)")}>
</div>
<div className="bg-light-info dark:bg-dark-info" style={{"width": "24%"}} title={t("Médias & Vidéos 4K (24 %)")}>
</div>
<div className="bg-light-warning dark:bg-dark-warning" style={{"width": "19%"}} title={t("Builds & Dépôts Code (19 %)")}>
</div>
<div className="bg-light-success dark:bg-dark-success" style={{"width": "14%"}} title={t("Système Windows & Apps (14 %)")}>
</div>
<div className="bg-light-secondary dark:bg-dark-secondary" style={{"width": "9%"}} title={t("Caches & Temporaires (9 %)")}>
</div>
</div>
<div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-md">
<div className="flex flex-wrap items-center justify-between gap-x-gutter-sm gap-y-gutter-xs p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<span className="flex min-w-[6.5rem] flex-1 items-center gap-gutter-sm">
<span className="w-2.5 h-2.5 shrink-0 rounded-sm bg-accent">
</span>
<span className="text-body-sm">{t("VM, VHDX & Images ISO")}</span>
</span>
<span className="shrink-0 whitespace-nowrap text-right font-mono text-mono-sm tabular-nums">{t("1,75 To (34 %)")}</span>
</div>
<div className="flex flex-wrap items-center justify-between gap-x-gutter-sm gap-y-gutter-xs p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<span className="flex min-w-[6.5rem] flex-1 items-center gap-gutter-sm">
<span className="w-2.5 h-2.5 shrink-0 rounded-sm bg-light-info dark:bg-dark-info">
</span>
<span className="text-body-sm">{t("Vidéos RAW & Projets")}</span>
</span>
<span className="shrink-0 whitespace-nowrap text-right font-mono text-mono-sm tabular-nums">{t("1,23 To (24 %)")}</span>
</div>
<div className="flex flex-wrap items-center justify-between gap-x-gutter-sm gap-y-gutter-xs p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<span className="flex min-w-[6.5rem] flex-1 items-center gap-gutter-sm">
<span className="w-2.5 h-2.5 shrink-0 rounded-sm bg-light-warning dark:bg-dark-warning">
</span>
<span className="text-body-sm">{t("Artefacts Rust / C++ / Node")}</span>
</span>
<span className="shrink-0 whitespace-nowrap text-right font-mono text-mono-sm tabular-nums">{t("976 Go (19 %)")}</span>
</div>
<div className="flex flex-wrap items-center justify-between gap-x-gutter-sm gap-y-gutter-xs p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<span className="flex min-w-[6.5rem] flex-1 items-center gap-gutter-sm">
<span className="w-2.5 h-2.5 shrink-0 rounded-sm bg-light-success dark:bg-dark-success">
</span>
<span className="text-body-sm">{t("Windows & Applications")}</span>
</span>
<span className="shrink-0 whitespace-nowrap text-right font-mono text-mono-sm tabular-nums">{t("719 Go (14 %)")}</span>
</div>
</div>
</article>
<article className="lg:col-span-5 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md">
<header className="flex items-center justify-between">
<div>
<h2 className="font-title text-title-md">{t("Évolution sur 7 jours (C:\\)")}</h2>
<p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Variation nette : +46,2 Go")}</p>
</div>
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container text-label-sm">{t("82,8 % plein")}</span>
</header>
<div className="w-full h-36 flex items-end justify-between gap-gutter-sm pt-gutter-md">
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "68%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("J-6")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "71%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("J-5")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "74%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("J-4")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "73%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("J-3")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "79%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("J-2")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-light-surface-container-highest dark:bg-dark-surface-container-highest" style={{"height": "81%"}}>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Hier")}</span>
</div>
<div className="flex-1 flex flex-col items-center gap-gutter-xs h-full justify-end">
<div className="w-full rounded-t-sm bg-accent" style={{"height": "85%"}}>
</div>
<span className="font-mono text-mono-sm text-accent">{t("Auj.")}</span>
</div>
</div>
</article>
</section>
<section className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md overflow-hidden">
<header className="px-gutter-lg py-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
<h2 className="font-title text-title-md">{t("Pistes d'optimisation immédiates")}</h2>
<a className="text-label-lg text-accent hover:underline" href="#/transfert">{t("Ouvrir l'assistant de transfert")}</a>
</header>
<div className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
<div className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-md">
<FolderArchive className="w-5 h-5 text-accent shrink-0" aria-hidden="true" />
<div>
<p className="text-body-md font-medium">{t("Déplacer `C:\\Users\\dev\\VirtualBox VMs` vers `E:\\VM_Archive`")}</p>
<p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Libère 142,4 Go sur le SSD système C:\\")}</p>
</div>
</div>
<a className="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high hover:bg-accent hover:text-light-on-primary dark:hover:text-dark-on-primary text-label-lg font-label transition-colors duration-state-change" href="#/transfert">{t("Prévisualiser")}</a>
</div>
<div className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-md">
<Copy className="w-5 h-5 text-light-warning dark:text-dark-warning shrink-0" aria-hidden="true" />
<div>
<p className="text-body-md font-medium">{t("14 groupes de doublons exacts (SHA-256 vérifié)")}</p>
<p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("118,2 Go récupérables sans perte de données")}</p>
</div>
</div>
<a className="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high hover:bg-accent hover:text-light-on-primary dark:hover:text-dark-on-primary text-label-lg font-label transition-colors duration-state-change" href="#/doublons">{t("Inspecter")}</a>
</div>
</div>
</section>
</div>
</main>
</div>
  );
}
