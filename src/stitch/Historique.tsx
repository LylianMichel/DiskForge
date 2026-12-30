import { AlertOctagon, FlaskConical, Loader2, ScrollText, Sun } from "lucide-react";
import { useView } from "./viewState";

import { DEFAULT_LOCALE, type DisplayLocale } from "./locale";
import { demoWorkflowMessage } from "./demoWorkflowLocale";

export function Historique({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:Parameters<typeof demoWorkflowMessage>[1])=>demoWorkflowMessage(locale,key);
  const { state, setState, theme, toggleTheme, filter, setFilter } = useView();
  return (
<div className="flex-1 flex flex-col min-w-0">
<header className="h-14 px-gutter-xl bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-md">
<h1 className="font-headline text-headline-md">{t("Historique des opérations")}</h1>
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
<button className="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant" id="theme-toggle" type="button" aria-label={t("Basculer le thème clair ou sombre")} onClick={toggleTheme}>
<Sun className="w-4 h-4 text-accent" aria-hidden="true" />
<span className="text-label-sm" id="theme-label">{theme === "dark" ? "Mode clair" : "Mode sombre"}</span>
</button>
</div>
</header>
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-lg">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"read_audit_journal\") — Chargement du journal SQLite local…")}</span>
</div>
<div className="h-72 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Journal d'audit verrouillé")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Le fichier `%APPDATA%\\DiskForge\\journal.db` est en cours de compaction.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Réessayer")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<ScrollText className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Aucune opération enregistrée")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Les transferts, purges et analyses apparaîtront ici dès votre première action.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Revenir aux données")}</button>
</section>
<div className="flex flex-col gap-gutter-lg" data-state-panel="normal" hidden={state !== "normal"}>
<div className="flex items-center gap-gutter-sm" role="group" aria-label={t("Filtrer par statut")}>
<button type="button" data-hist-filter="all" aria-pressed={filter === "all"} onClick={() => setFilter("all")} className={filter === "all" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Toutes (4)")}</button>
<button type="button" data-hist-filter="success" aria-pressed={filter === "success"} onClick={() => setFilter("success")} className={filter === "success" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Succès")}</button>
<button type="button" data-hist-filter="error" aria-pressed={filter === "error"} onClick={() => setFilter("error")} className={filter === "error" ? "px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" : "px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-label-lg font-label"}>{t("Erreurs")}</button>
</div>
<div className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container overflow-hidden">
<table className="w-full text-left border-collapse">
<thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant">
<tr>
<th className="px-gutter-lg py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Horodatage")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Opération & Commande Tauri")}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{"Volume"}</span>
</th>
<th className="px-gutter-lg py-gutter-md text-right text-light-on-surface-variant dark:text-dark-on-surface-variant" scope="col">
<span className="text-label-sm uppercase">{t("Statut")}</span>
</th>
</tr>
</thead>
<tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-status="success" hidden={filter !== "all" && filter !== "success"}>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"23/12 14:12"}</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{t("Transfert D:\\Renders → E:\\Media_Archive")}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("execute_move_batch • SHA-256 vérifié")}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("68,4 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-success dark:text-dark-success text-label-sm font-label">{t("Terminé")}</span>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-status="success" hidden={filter !== "all" && filter !== "success"}>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"23/12 11:40"}</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{t("Purge de 6 doublons sur C:\\Users\\dev\\Downloads")}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("purge_duplicates • Corbeille Windows")}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("24,1 Go")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-success dark:text-dark-success text-label-sm font-label">{t("Terminé")}</span>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-status="error" hidden={filter !== "all" && filter !== "error"}>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"22/12 19:05"}</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{t("Sonde SMART USB F:\\Sauvegarde")}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("get_smart_telemetry • Périphérique débranché")}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{"—"}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-error-container dark:bg-dark-error-container text-light-on-error-container dark:text-dark-on-error-container text-label-sm font-label">{t("Erreur IPC")}</span>
</td>
</tr>
<tr className="hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high" data-status="success" hidden={filter !== "all" && filter !== "success"}>
<td className="px-gutter-lg py-gutter-md font-mono text-mono-sm tabular-nums text-light-on-surface-variant dark:text-dark-on-surface-variant">{"22/12 09:15"}</td>
<td className="px-gutter-lg py-gutter-md">
<div className="flex flex-col">
<span className="text-body-md font-medium">{t("Indexation MFT complète C:\\, D:\\, E:\\")}</span>
<span className="font-mono text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("scan_all_volumes • 1 842 910 entrées")}</span>
</div>
</td>
<td className="px-gutter-lg py-gutter-md text-right font-mono text-mono-md tabular-nums">{t("5,14 To")}</td>
<td className="px-gutter-lg py-gutter-md text-right">
<span className="px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-success dark:text-dark-success text-label-sm font-label">{t("Terminé")}</span>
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
