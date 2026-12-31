import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {demoCopy,type DemoCopyKey} from "./demoLocale";
import { AlertOctagon, ArrowLeftRight, FileX2, FlaskConical, Loader2, Sun } from "lucide-react";
import { useView } from "./viewState";

export function Fichiers({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const { state, setState, theme, toggleTheme, filter, setFilter } = useView();
  return (
<div lang={safeDisplayLocale(locale)} className="flex-1 flex flex-col min-w-0">
<header className="min-h-14 px-gutter-xl py-gutter-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm">
<div className="flex min-w-0 flex-wrap items-center gap-gutter-sm">
<h1 className="font-headline text-headline-md">{t("Fichiers volumineux (> 1 Go)")}</h1>
<span className="inline-flex shrink-0 items-center gap-gutter-xs whitespace-nowrap px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant">
<FlaskConical className="w-3.5 h-3.5 text-accent" aria-hidden="true" />
<span className="text-label-sm">{t("Données fictives • Aperçu")}</span>
</span>
</div>
<div className="flex min-w-0 flex-wrap items-center gap-gutter-sm">
<div className="inline-flex flex-wrap items-center rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xs gap-gutter-xs" role="group" aria-label={t("Simuler l'état du backend Tauri")}>
<button type="button" data-state-btn="normal" aria-pressed={state === "normal"} onClick={() => setState("normal")} className={state === "normal" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label whitespace-nowrap" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label whitespace-nowrap"}>{t("Normal")}</button>
<button type="button" data-state-btn="loading" aria-pressed={state === "loading"} onClick={() => setState("loading")} className={state === "loading" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label whitespace-nowrap" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label whitespace-nowrap"}>{t("Chargement")}</button>
<button type="button" data-state-btn="error" aria-pressed={state === "error"} onClick={() => setState("error")} className={state === "error" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label whitespace-nowrap" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label whitespace-nowrap"}>{t("Erreur IPC")}</button>
<button type="button" data-state-btn="unavailable" aria-pressed={state === "unavailable"} onClick={() => setState("unavailable")} className={state === "unavailable" ? "px-gutter-sm py-gutter-xs rounded-sm bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-sm font-label whitespace-nowrap" : "px-gutter-sm py-gutter-xs rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-sm font-label whitespace-nowrap"}>{t("Indisponible")}</button>
</div>
<button className="inline-flex shrink-0 items-center gap-gutter-xs whitespace-nowrap px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? t("Mode clair") : t("Mode sombre")}</span>
</button>
<a className="inline-flex shrink-0 items-center gap-gutter-sm whitespace-nowrap px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary" href="#/transfert">
<ArrowLeftRight className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Transférer")}</span>
</a>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-lg">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{"tauri::invoke(\"top_large_files\", { min_bytes: 1073741824 })…"}</span>
</div>
<div className="h-80 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Délai dépassé sur l'indexation des fichiers lourds")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Le volume E:\\ (HDD SATA) répond avec une latence supérieure à 5 000 ms.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Relancer le tri")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<FileX2 className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Aucun fichier supérieur au seuil")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Aucun fichier correspondant aux filtres actifs n'a été indexé.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Réinitialiser")}</button>
</section>
<div className="flex flex-col gap-gutter-lg" data-state-panel="normal" hidden={state !== "normal"}>
<div className="flex flex-wrap items-center justify-between gap-gutter-md">
<div className="flex flex-wrap items-center gap-gutter-sm" role="group" aria-label={t("Filtrer par extension")}>
<button type="button" data-ext-filter="all" aria-pressed={filter === "all"} onClick={() => setFilter("all")} className={filter === "all" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Toutes (5)")}</button>
<button type="button" data-ext-filter="vm" aria-pressed={filter === "vm"} onClick={() => setFilter("vm")} className={filter === "vm" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{"VHDX / VDI / ISO"}</button>
<button type="button" data-ext-filter="video" aria-pressed={filter === "video"} onClick={() => setFilter("video")} className={filter === "video" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Vidéos RAW / MKV")}</button>
<button type="button" data-ext-filter="archive" aria-pressed={filter === "archive"} onClick={() => setFilter("archive")} className={filter === "archive" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{"Archives"}</button>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Total filtré : 458,6 Go")}</span>
</div>
<div className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container overflow-hidden">
<table className="w-full text-left border-collapse">
<thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant">
<tr>
<th className="w-10 px-gutter-lg py-gutter-md" scope="col">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" aria-label={t("Tout sélectionner")} />
</th>
<th className="px-gutter-lg py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Fichier & Chemin")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{"Volume"}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-accent" scope="col">
<span className="text-label-sm uppercase">{t("Taille")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{"Action"}</span>
</th>
</tr>
</thead>
<tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-ext="vm" hidden={filter !== "all" && filter !== "vm"}>
<td className="px-gutter-lg py-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" defaultChecked={true} aria-label={t("Sélectionner ext4.vhdx")} />
</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{"ext4.vhdx (Docker WSL2)"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{"C:\\Users\\dev\\AppData\\Local\\Docker\\wsl\\data\\ext4.vhdx"}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm">{"C:"}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums text-accent">{t("164,2 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<a className="px-gutter-sm py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm font-label hover:bg-accent hover:text-dark-on-primary" href="#/transfert">{t("Déplacer")}</a>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-ext="vm" hidden={filter !== "all" && filter !== "vm"}>
<td className="px-gutter-lg py-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" aria-label={t("Sélectionner win11-dev-vm.vdi")} />
</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{"win11-dev-vm.vdi"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{"C:\\Users\\dev\\VirtualBox VMs\\Win11\\win11-dev-vm.vdi"}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm">{"C:"}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("118,5 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<a className="px-gutter-sm py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm font-label hover:bg-accent hover:text-dark-on-primary" href="#/transfert">{t("Déplacer")}</a>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-ext="video" hidden={filter !== "all" && filter !== "video"}>
<td className="px-gutter-lg py-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" aria-label={t("Sélectionner rush-studio-4k.braw")} />
</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{"rush-studio-4k-camA.braw"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{"D:\\Media\\Tournage_2026\\rush-studio-4k-camA.braw"}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm">{"D:"}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("92,4 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<a className="px-gutter-sm py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm font-label hover:bg-accent hover:text-dark-on-primary" href="#/transfert">{t("Déplacer")}</a>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-ext="archive" hidden={filter !== "all" && filter !== "archive"}>
<td className="px-gutter-lg py-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" aria-label={t("Sélectionner backup-monorepo.tar.zst")} />
</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{"backup-monorepo-2026-12.tar.zst"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{"E:\\Backups\\Git\\backup-monorepo-2026-12.tar.zst"}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm">{"E:"}</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("83,5 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<a className="px-gutter-sm py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm font-label hover:bg-accent hover:text-dark-on-primary" href="#/transfert">{t("Déplacer")}</a>
</td>
</tr>
</tbody>
</table>
</div>
</div>
</main>
</div>
  );
}
