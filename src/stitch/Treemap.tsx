import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {demoCopy,demoFixtureLabel,type DemoCopyKey} from "./demoLocale";
import { AlertOctagon, ArrowLeftRight, Crosshair, FlaskConical, Grid2X2X, Loader2, Sun } from "lucide-react";
import { useView, defaultSelection } from "./viewState";

export function Treemap({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const { state, setState, theme, toggleTheme, selection, setSelection } = useView();
  return (
<div lang={safeDisplayLocale(locale)} className="flex-1 flex flex-col min-w-0">
<header className="min-h-14 py-gutter-xs px-gutter-xl bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-lg">
<div className="flex flex-wrap items-center gap-gutter-md min-w-0 max-w-full">
<h1 className="font-headline text-headline-md">{t("Cartographie Treemap")}</h1>
<span className="inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant">
<FlaskConical className="w-3.5 h-3.5 text-accent" aria-hidden="true" />
<span className="text-label-sm">{t("Données fictives • Aperçu")}</span>
</span>
</div>
<div className="flex flex-wrap items-center gap-gutter-md min-w-0 max-w-full">
<div className="inline-flex flex-wrap items-center rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xs gap-gutter-xs" role="group" aria-label={t("Simuler l'état du backend Tauri")}>
<button type="button" data-state-btn="normal" aria-pressed={state === "normal"} onClick={() => setState("normal")} className={state === "normal" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Normal")}</button>
<button type="button" data-state-btn="loading" aria-pressed={state === "loading"} onClick={() => setState("loading")} className={state === "loading" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Chargement")}</button>
<button type="button" data-state-btn="error" aria-pressed={state === "error"} onClick={() => setState("error")} className={state === "error" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Erreur IPC")}</button>
<button type="button" data-state-btn="unavailable" aria-pressed={state === "unavailable"} onClick={() => setState("unavailable")} className={state === "unavailable" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label"}>{t("Indisponible")}</button>
</div>
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? t("Mode clair") : t("Mode sombre")}</span>
</button>
<a className="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-accent-hover dark:hover:bg-accent" href="#/transfert">
<ArrowLeftRight className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Transférer la sélection")}</span>
</a>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-lg">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"compute_squarified_treemap\") — Pavage spatial des répertoires…")}</span>
</div>
<div className="h-96 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Impossible de calculer la carte spatiale")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("L'arbre des répertoires contient une boucle de lien symbolique NTFS sur `C:\\ProgramData\\Application Data`.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Ignorer les jonctions")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<Grid2X2X className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Carte Treemap indisponible")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Sélectionnez un volume monté pour afficher la cartographie proportionnelle.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir aux données")}</button>
</section>
<div className="flex flex-col gap-gutter-lg" data-state-panel="normal" hidden={state !== "normal"}>
<div className="flex flex-wrap items-center justify-between gap-gutter-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md px-gutter-lg py-gutter-sm">
<nav className="flex items-center gap-gutter-sm font-mono text-mono-md" aria-label={t("Fil d'Ariane Treemap")}>
<button className="text-accent hover:underline" type="button" id="treemap-root-btn" onClick={() => setSelection(defaultSelection)}>{t("C:\\ (1,54 To)")}</button>
<span className="text-light-on-surface-variant dark:text-dark-on-surface-variant">{"/"}</span>
<span className="text-light-on-surface dark:text-dark-on-surface" id="treemap-current-node">{selection.name}</span>
</nav>
<div className="flex items-center gap-gutter-md">
<label className="flex items-center gap-gutter-sm text-body-sm">
<span className="text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Seuil min :")}</span>
<select className="rounded bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-body-sm px-gutter-sm py-gutter-xs" id="treemap-threshold">
<option value="1">{t("> 1 Go")}</option>
<option value="10">{t("> 10 Go")}</option>
<option value="50">{t("> 50 Go")}</option>
</select>
</label>
</div>
</div>
<div className="grid grid-cols-1 lg:grid-cols-12 gap-gutter-lg items-stretch">
<div className="lg:col-span-8 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-md flex flex-col gap-gutter-sm min-h-96">
<div className="grid grid-cols-12 grid-rows-6 gap-gutter-xs flex-1 min-h-80">
<button className="col-span-6 row-span-4 rounded-sm bg-light-primary-container dark:bg-dark-primary-container border border-accent p-gutter-md text-left flex flex-col justify-between hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent transition-opacity duration-state-change" type="button" data-treemap-block="VirtualBox VMs" data-path="C:\\Users\\dev\\VirtualBox VMs" data-size="384,2 Go" data-files="128 fichiers" data-pct="24,9 %" onClick={() => setSelection({"path": "C:\\Users\\dev\\VirtualBox VMs", "size": "384,2 Go", "pct": "24,9 %", "files": "128 fichiers", "name": "VirtualBox VMs"})} aria-pressed={selection.name === "VirtualBox VMs"}>
<span className="font-title text-title-md text-light-on-primary-container dark:text-dark-on-primary-container">{"VirtualBox VMs"}</span>
<span className="font-mono text-mono-md tabular-nums text-accent">{t("384,2 Go (24,9 %)")}</span>
</button>
<button className="col-span-6 row-span-3 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline dark:border-dark-outline p-gutter-md text-left flex flex-col justify-between hover:border-accent transition-colors duration-state-change" type="button" data-treemap-block="UnrealEngine" data-path="C:\\Builds\\UnrealEngine" data-size="296,0 Go" data-files="41 820 fichiers" data-pct="19,2 %" onClick={() => setSelection({"path": "C:\\Builds\\UnrealEngine", "size": "296,0 Go", "pct": "19,2 %", "files": "41 820 fichiers", "name": "UnrealEngine"})} aria-pressed={selection.name === "UnrealEngine"}>
<span className="font-title text-title-md">{"Builds\\UnrealEngine"}</span>
<span className="font-mono text-mono-md tabular-nums text-light-info dark:text-dark-info">{t("296,0 Go (19,2 %)")}</span>
</button>
<button className="col-span-3 row-span-3 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline dark:border-dark-outline p-gutter-sm text-left flex flex-col justify-between hover:border-accent transition-colors duration-state-change" type="button" data-treemap-block="Docker WSL2" data-path="C:\\Users\\dev\\AppData\\Local\\Docker\\wsl" data-size="214,5 Go" data-files="14 fichiers" data-pct="13,9 %" onClick={() => setSelection({"path": "C:\\Users\\dev\\AppData\\Local\\Docker\\wsl", "size": "214,5 Go", "pct": "13,9 %", "files": "14 fichiers", "name": "Docker WSL2"})} aria-pressed={selection.name === "Docker WSL2"}>
<span className="text-label-lg font-medium">{"Docker WSL2"}</span>
<span className="font-mono text-mono-sm tabular-nums text-light-warning dark:text-dark-warning">{t("214,5 Go")}</span>
</button>
<button className="col-span-3 row-span-3 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline dark:border-dark-outline p-gutter-sm text-left flex flex-col justify-between hover:border-accent transition-colors duration-state-change" type="button" data-treemap-block="Windows" data-path="C:\\Windows" data-size="168,4 Go" data-files="142 910 fichiers" data-pct="10,9 %" onClick={() => setSelection({"path": "C:\\Windows", "size": "168,4 Go", "pct": "10,9 %", "files": "142 910 fichiers", "name": "Windows"})} aria-pressed={selection.name === "Windows"}>
<span className="text-label-lg font-medium">{"C:\\Windows"}</span>
<span className="font-mono text-mono-sm tabular-nums text-light-success dark:text-dark-success">{t("168,4 Go")}</span>
</button>
<button className="col-span-4 row-span-2 rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant p-gutter-sm text-left flex flex-col justify-between hover:border-accent transition-colors duration-state-change" type="button" data-treemap-block="Program Files" data-path="C:\\Program Files" data-size="148,0 Go" data-files="68 412 fichiers" data-pct="9,6 %" onClick={() => setSelection({"path": "C:\\Program Files", "size": "148,0 Go", "pct": "9,6 %", "files": "68 412 fichiers", "name": "Program Files"})} aria-pressed={selection.name === "Program Files"}>
<span className="text-label-lg font-medium">{"Program Files"}</span>
<span className="font-mono text-mono-sm tabular-nums">{t("148,0 Go")}</span>
</button>
<button className="col-span-2 row-span-2 rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant p-gutter-sm text-left flex flex-col justify-between hover:border-accent transition-colors duration-state-change" type="button" data-treemap-block="Rust & Cargo" data-path="C:\\Users\\dev\\.cargo" data-size="84,6 Go" data-files="91 200 fichiers" data-pct="5,5 %" onClick={() => setSelection({"path": "C:\\Users\\dev\\.cargo", "size": "84,6 Go", "pct": "5,5 %", "files": "91 200 fichiers", "name": "Rust & Cargo"})} aria-pressed={selection.name === "Rust & Cargo"}>
<span className="text-label-sm">{".cargo"}</span>
<span className="font-mono text-mono-sm tabular-nums">{t("84,6 Go")}</span>
</button>
</div>
</div>
<aside className="lg:col-span-4 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-lg">
<div className="flex flex-col gap-gutter-md">
<header className="flex items-center justify-between border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-md">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Inspecteur de bloc")}</span>
<Crosshair className="w-4 h-4 text-accent" aria-hidden="true" />
</header>
<div className="flex flex-col gap-gutter-xs">
<h2 className="font-headline text-headline-md" id="insp-title">{selection.name}</h2>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant break-all" id="insp-path">{selection.path}</p>
</div>
<dl className="grid grid-cols-2 gap-gutter-md pt-gutter-sm">
<div className="p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<dt className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Taille")}</dt>
<dd className="font-mono text-mono-md font-semibold tabular-nums text-accent" id="insp-size">{demoFixtureLabel(locale,selection.size)}</dd>
</div>
<div className="p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<dt className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Part du volume")}</dt>
<dd className="font-mono text-mono-md font-semibold tabular-nums" id="insp-pct">{demoFixtureLabel(locale,selection.pct)}</dd>
</div>
<div className="col-span-2 p-gutter-sm rounded bg-light-surface-container-low dark:bg-dark-surface-container-low">
<dt className="text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Éléments indexés")}</dt>
<dd className="font-mono text-mono-md tabular-nums" id="insp-files">{demoFixtureLabel(locale,selection.files)}</dd>
</div>
</dl>
</div>
<div className="flex flex-col gap-gutter-sm pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant">
<a className="w-full text-center px-gutter-md py-gutter-sm rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg font-label hover:bg-light-surface-container-highest dark:hover:bg-dark-surface-container-highest" href="#/explorateur">{t("Ouvrir dans l'explorateur")}</a>
<a className="w-full text-center px-gutter-md py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" href="#/transfert">{t("Prévisualiser le déplacement")}</a>
</div>
</aside>
</div>
</div>
</main>
</div>
  );
}
