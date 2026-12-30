import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {demoCopy,demoFixtureLabel,type DemoCopyKey} from "./demoLocale";
import { AlertOctagon, AlertTriangle, FlaskConical, HardDriveDownload, Loader2, RefreshCw, ShieldCheck, Sun, Unplug } from "lucide-react";
import { useView } from "./viewState";
import { volumes, type Volume, formatSize, usedPercent } from "./volumes";
import {formatDisplayNumber} from "./displayFormatting";

const bars={orange:"bg-accent",blue:"bg-light-info dark:bg-dark-info",yellow:"bg-light-warning dark:bg-dark-warning"};
function VolumeCard({volume,simulateRefresh,locale=DEFAULT_LOCALE}:{volume:Volume;simulateRefresh:()=>void;locale?:DisplayLocale}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const size=(gb:number)=>safeDisplayLocale(locale)==="fr"?formatSize(gb):gb>=1000?formatDisplayNumber(gb/1000,locale,{minimumFractionDigits:2,maximumFractionDigits:2})+" TB":formatDisplayNumber(gb,locale)+" GB";
  if (!volume.available) return (<article className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-dashed border-light-outline dark:border-dark-outline rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-lg" data-disk-type={volume.kind}>
<header className="flex items-start justify-between gap-gutter-md">
<div className="flex items-center gap-gutter-md">
<span className="w-10 h-10 rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface-variant dark:text-dark-on-surface-variant flex items-center justify-center font-mono font-bold">{volume.id}</span>
<div>
<h2 className="font-title text-title-md">{volume.name}</h2>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{demoFixtureLabel(locale,volume.description)}</p>
</div>
</div>
<span className="shrink-0 px-gutter-sm py-gutter-xs rounded-sm bg-light-error-container dark:bg-dark-error-container text-light-on-error-container dark:text-dark-on-error-container text-label-sm font-label">{t("Hors ligne")}</span>
</header>
<div className="flex items-center gap-gutter-md py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Unplug className="w-5 h-5 shrink-0" aria-hidden="true" />
<p className="text-body-sm">{t("Données indisponibles : volume démonté (simulation). Dernier cliché : ")+volume.snapshotDate+"."}</p>
</div>
<footer className="flex items-center justify-between pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant">
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Dernière taille : ")+size(volume.lastSnapshotGB)}</span>
<button className="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg font-label" type="button" onClick={() => simulateRefresh()} title={t("Simulation uniquement — aucune sonde réelle")}>{t("Actualiser le port")}</button>
</footer>
</article>);
  const percent=usedPercent(volume);
  return (<article className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-lg" data-disk-type={volume.kind}>
<header className="flex items-start justify-between gap-gutter-md">
<div className="flex items-center gap-gutter-md">
<span className={"w-10 h-10 rounded flex items-center justify-center font-mono font-bold "+(volume.id==="C:"?"bg-light-primary-container dark:bg-dark-primary-container text-accent":"bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface dark:text-dark-on-surface")}>{volume.id}</span>
<div>
<h2 className="font-title text-title-md">{volume.name}</h2>
<p className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{demoFixtureLabel(locale,volume.description)}</p>
</div>
</div>
<span className={"px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm font-label "+(volume.smart==="warning"||percent>80?"text-light-warning dark:text-dark-warning":"text-light-success dark:text-dark-success")}>{volume.smart==="warning"?t("Prudence SMART"):formatDisplayNumber(percent,locale,{maximumFractionDigits:1})+" %"+(percent>80?t(" plein"):"")}</span>
</header>
<div className="flex flex-col gap-gutter-sm">
<div className="flex justify-between text-mono-sm font-mono tabular-nums">
<span>{size(volume.capacityGB-volume.freeGB)+t(" utilisés")}</span>
<span>{size(volume.freeGB)+t(" libres / ")+size(volume.capacityGB)}</span>
</div>
<div className="w-full h-2.5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden">
<div className={"h-full "+bars[volume.bar]} style={{width:percent+"%"}}>
</div>
</div>
<div className="grid grid-cols-3 gap-gutter-sm pt-gutter-xs text-mono-sm font-mono text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
{volume.telemetry.map(item=><span key={item}>{demoFixtureLabel(locale,item)}</span>)}
</div>
</div>
<footer className="flex items-center justify-between pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant">
<span className={"text-label-sm flex items-center gap-gutter-xs "+(volume.smart==="healthy"?"text-light-success dark:text-dark-success":"text-light-warning dark:text-dark-warning")}>{volume.smart==="healthy"?<><ShieldCheck className="w-4 h-4" aria-hidden="true"/>{t("SMART Sain")}</>:<><AlertTriangle className="w-4 h-4" aria-hidden="true"/>{t("4 secteurs réalloués")}</>}</span>
<div className="flex items-center gap-gutter-sm">
<a className="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg font-label hover:bg-accent hover:text-light-on-primary dark:hover:text-dark-on-primary transition-colors duration-state-change" href="#/treemap" title={t("Ouvrir la maquette Treemap (pas de scan du volume)")}>{"Treemap"}</a>
<a className="px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" href="#/explorateur" title={t("Ouvrir la maquette Explorateur (pas de scan du volume)")}>{t("Explorer")}</a>
</div>
</footer>
</article>);
}

export function Disques({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const { state, setState, theme, toggleTheme, simulateRefresh, filter, setFilter } = useView();
  return (
<div lang={safeDisplayLocale(locale)} className="flex-1 flex flex-col min-w-0">
<header className="min-h-14 py-gutter-xs px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-md">
<div className="flex flex-wrap items-center gap-gutter-md min-w-0 max-w-full">
<h1 className="font-headline text-headline-md shrink-0">{t("Disques & Volumes SMART")}</h1>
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
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high shrink-0" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? t("Mode clair") : t("Mode sombre")}</span>
</button>
<button className="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-accent-hover dark:hover:bg-accent transition-colors duration-state-change shrink-0" type="button" onClick={() => simulateRefresh()} title={t("Simulation uniquement — aucune sonde réelle")}>
<RefreshCw className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Sonder SMART")}</span>
</button>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-xl">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"get_smart_telemetry\") — Interrogation NVMe / SATA…")}</span>
</div>
<div className="grid grid-cols-1 md:grid-cols-2 gap-gutter-lg">
<div className="h-44 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
<div className="h-44 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Échec lecture contrôleur SMART (`IOCTL_STORAGE_QUERY_PROPERTY`)")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Le pilote USB-SATA du lecteur F:\\ refuse les commandes SMART passthrough.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg shrink-0" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Réessayer")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<HardDriveDownload className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Aucun volume détecté")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("La sonde WMI/Tauri n'a remonté aucun périphérique bloc actif.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir aux données")}</button>
</section>
<div className="flex flex-col gap-gutter-xl" data-state-panel="normal" hidden={state !== "normal"}>
<div className="flex flex-wrap items-center justify-between gap-gutter-md">
<div className="flex items-center gap-gutter-sm" role="group" aria-label={t("Filtrer les disques par type")}>
<button type="button" data-disk-filter="all" aria-pressed={filter === "all"} onClick={() => setFilter("all")} className={filter === "all" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Tous (")+volumes.length+")"}</button>
<button type="button" data-disk-filter="nvme" aria-pressed={filter === "nvme"} onClick={() => setFilter("nvme")} className={filter === "nvme" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{"NVMe ("+volumes.filter(v=>v.kind==="nvme").length+")"}</button>
<button type="button" data-disk-filter="hdd" aria-pressed={filter === "hdd"} onClick={() => setFilter("hdd")} className={filter === "hdd" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("HDD / Externe (")+volumes.filter(v=>v.kind==="hdd").length+")"}</button>
</div>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Dernière sonde simulée : il y a 18 s")}</span>
</div>
<section className="grid grid-cols-1 lg:grid-cols-2 gap-gutter-lg items-stretch">
{volumes.filter(volume=>filter==="all"||volume.kind===filter).map(volume=><VolumeCard key={volume.id} volume={volume} simulateRefresh={simulateRefresh} locale={locale}/>)}
</section>
</div>
</main>
</div>
  );
}
