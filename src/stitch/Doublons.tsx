import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {demoCopy,type DemoCopyKey} from "./demoLocale";
import { AlertOctagon, CheckCircle2, FlaskConical, Loader2, Sun, Trash2 } from "lucide-react";
import { useView } from "./viewState";

export function Doublons({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:DemoCopyKey)=>demoCopy(locale,key);
  const { state, setState, theme, toggleTheme, notify } = useView();
  return (
<div lang={safeDisplayLocale(locale)} className="flex-1 flex flex-col min-w-0">
<header className="min-h-14 py-gutter-xs px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-md">
<div className="flex flex-wrap items-center gap-gutter-md min-w-0 max-w-full">
<h1 className="font-headline text-headline-md shrink-0">{t("Doublons (SHA-256)")}</h1>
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
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant shrink-0" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? t("Mode clair") : t("Mode sombre")}</span>
</button>
<button className="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error shrink-0" type="button" onClick={() => notify(t("Aperçu uniquement : aucune action sur vos fichiers."))} title={t("Aucune action système disponible en mode démonstration")}>
<Trash2 className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Purger (118,2 Go)")}</span>
</button>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-lg">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"hash_duplicate_candidates\") — Calcul BLAKE3 / SHA-256 parallèle…")}</span>
</div>
<div className="h-72 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Erreur de vérification d'empreinte")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Un fichier candidat est verrouillé en écriture par un autre processus Windows.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Ignorer et poursuivre")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<CheckCircle2 className="w-10 h-10 text-light-success dark:text-dark-success" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Aucun doublon détecté")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Tous les volumes indexés sont exempts de fichiers redondants.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir aux données")}</button>
</section>
<div className="flex flex-col gap-gutter-lg" data-state-panel="normal" hidden={state !== "normal"}>
<div className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-wrap items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-lg">
<div>
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Groupes détectés")}</span>
<p className="font-headline text-headline-lg tabular-nums">{t("14 groupes")}</p>
</div>
<div className="h-8 w-px bg-light-outline-variant dark:bg-dark-outline-variant">
</div>
<div>
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Gain potentiel")}</span>
<p className="font-headline text-headline-lg tabular-nums text-accent">{t("118,2 Go")}</p>
</div>
</div>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("L'original le plus ancien est conservé automatiquement par défaut.")}</span>
</div>
<article className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md overflow-hidden">
<header className="px-gutter-lg py-gutter-md bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md">
<div className="flex items-center gap-gutter-md">
<span className="font-title text-title-md">{"ubuntu-24.04.1-desktop-amd64.iso"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("SHA-256: 9f8a…41c2 • 2 copies")}</span>
</div>
<span className="font-mono text-mono-md tabular-nums text-accent">{t("5,8 Go récupérables")}</span>
</header>
<div className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
<label className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-md cursor-pointer">
<span className="flex items-center gap-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent opacity-40" type="checkbox" disabled={true} />
<span className="font-mono text-mono-sm">{"E:\\ISOs\\Linux\\ubuntu-24.04.1-desktop-amd64.iso"}</span>
</span>
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-success dark:text-dark-success text-label-sm font-label">{t("Original conservé")}</span>
</label>
<label className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-md cursor-pointer bg-light-primary-container dark:bg-dark-primary-container">
<span className="flex items-center gap-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" defaultChecked={true} />
<span className="font-mono text-mono-sm">{"C:\\Users\\dev\\Downloads\\ubuntu-24.04.1-desktop-amd64.iso"}</span>
</span>
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-accent text-light-on-primary dark:text-dark-on-primary text-label-sm font-label">{t("Copie à purger")}</span>
</label>
</div>
</article>
<article className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md overflow-hidden">
<header className="px-gutter-lg py-gutter-md bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md">
<div className="flex items-center gap-gutter-md">
<span className="font-title text-title-md">{"dataset-lidar-paris-v3.parquet"}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("SHA-256: 3b1d…88e0 • 3 copies")}</span>
</div>
<span className="font-mono text-mono-md tabular-nums text-accent">{t("64,4 Go récupérables")}</span>
</header>
<div className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
<label className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-md cursor-pointer">
<span className="flex items-center gap-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent opacity-40" type="checkbox" disabled={true} />
<span className="font-mono text-mono-sm">{"D:\\Datasets\\Lidar\\dataset-lidar-paris-v3.parquet"}</span>
</span>
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-success dark:text-dark-success text-label-sm font-label">{t("Original conservé")}</span>
</label>
<label className="px-gutter-lg py-gutter-md flex items-center justify-between gap-gutter-md cursor-pointer bg-light-primary-container dark:bg-dark-primary-container">
<span className="flex items-center gap-gutter-md">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" type="checkbox" defaultChecked={true} />
<span className="font-mono text-mono-sm">{"C:\\Users\\dev\\Desktop\\tmp\\dataset-lidar-paris-v3.parquet"}</span>
</span>
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-accent text-light-on-primary dark:text-dark-on-primary text-label-sm font-label">{t("Copie à purger")}</span>
</label>
</div>
</article>
</div>
</main>
</div>
  );
}
