import { AlertOctagon, AlertTriangle, ArrowRight, CheckCircle2, FlaskConical, FolderSync, Loader2, ShieldCheck, Sun } from "lucide-react";
import { useView } from "./viewState";

import { DEFAULT_LOCALE, type DisplayLocale } from "./locale";
import { demoWorkflowMessage } from "./demoWorkflowLocale";

export function Transfert({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(key:Parameters<typeof demoWorkflowMessage>[1])=>demoWorkflowMessage(locale,key);
  const { state, setState, theme, toggleTheme, notify } = useView();
  return (
<div className="flex-1 flex flex-col min-w-0">
<header className="h-14 px-gutter-xl bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-lg">
<div className="flex items-center gap-gutter-md">
<h1 className="font-headline text-headline-md">{t("Assistant de transfert sécurisé")}</h1>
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
<main className="flex-1 p-gutter-xl flex flex-col gap-gutter-xl">
<section className="flex flex-col gap-gutter-lg" data-state-panel="loading" aria-busy="true" hidden={state !== "loading"}>
<div className="flex items-center gap-gutter-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
<Loader2 className="w-4 h-4 animate-spin text-accent" aria-hidden="true" />
<span className="font-mono text-mono-md">{t("tauri::invoke(\"preview_move_batch\") — Vérification des permissions et de l'espace libre…")}</span>
</div>
<div className="h-72 rounded-md bg-light-surface-container-high dark:bg-dark-surface-container-high animate-pulse">
</div>
</section>
<section className="rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-xl flex items-start justify-between gap-gutter-lg" data-state-panel="error" hidden={state !== "error"}>
<div className="flex items-start gap-gutter-md">
<AlertOctagon className="w-6 h-6 text-light-on-error-container dark:text-dark-on-error-container shrink-0" aria-hidden="true" />
<div>
<h2 className="font-title text-title-md text-light-on-error-container dark:text-dark-on-error-container">{t("Conflit de transfert détecté (`ERR_DEST_FULL`)")}</h2>
<p className="text-body-md text-light-on-error-container dark:text-dark-on-error-container">{t("Le volume cible ne dispose pas de suffisamment d'espace contigu pour le fichier de 118,5 Go.")}</p>
</div>
</div>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-error dark:bg-dark-error text-light-on-error dark:text-dark-on-error font-label text-label-lg" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Changer la destination")}</button>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-gutter-xl flex flex-col items-center justify-center text-center gap-gutter-md min-h-64" data-state-panel="unavailable" hidden={state !== "unavailable"}>
<FolderSync className="w-10 h-10 text-light-warning dark:text-dark-warning" aria-hidden="true" />
<h2 className="font-headline text-headline-md">{t("Aucun lot de transfert en attente")}</h2>
<p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Sélectionnez un dossier depuis l'Explorateur ou la Treemap pour préparer un déplacement.")}</p>
<button className="px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg font-label" type="button" data-retry-btn="" onClick={() => setState("normal")}>{t("Charger l'exemple")}</button>
</section>
<div className="flex flex-col gap-gutter-xl" data-state-panel="normal" hidden={state !== "normal"}>
<section className="grid grid-cols-1 lg:grid-cols-11 gap-gutter-lg items-center">
<article className="lg:col-span-5 bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col gap-gutter-sm">
<span className="text-label-sm uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">{"Source (Volume C:)"}</span>
<p className="font-mono text-mono-md font-medium">{"C:\\Users\\dev\\VirtualBox VMs"}</p>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("128 fichiers • 142,4 Go sélectionnés")}</span>
</article>
<div className="lg:col-span-1 flex items-center justify-center">
<span className="w-10 h-10 rounded-full bg-light-primary-container dark:bg-dark-primary-container text-accent flex items-center justify-center">
<ArrowRight className="w-5 h-5" aria-hidden="true" />
</span>
</div>
<article className="lg:col-span-5 bg-light-surface-container dark:bg-dark-surface-container border border-accent rounded-md p-gutter-lg flex flex-col gap-gutter-sm">
<span className="text-label-sm uppercase text-accent">{"Destination (Volume E:)"}</span>
<p className="font-mono text-mono-md font-medium">{"E:\\VM_Archive\\VirtualBox VMs"}</p>
<span className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("1,22 To libres disponibles sur Archive HDD")}</span>
</article>
</section>
<section className="bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col gap-gutter-lg">
<header className="flex flex-wrap items-center justify-between gap-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-md">
<div>
<h2 className="font-title text-title-md">{t("Aperçu avant déplacement (Simulation à blanc)")}</h2>
<p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">{t("Aucune écriture n'est effectuée tant que vous n'avez pas confirmé.")}</p>
</div>
<span className="font-mono text-mono-sm px-gutter-sm py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high">{t("Durée estimée : ~11 min 20 s (210 Mo/s)")}</span>
</header>
<div className="grid grid-cols-1 md:grid-cols-2 gap-gutter-lg">
<div className="p-gutter-md rounded bg-light-surface-container-low dark:bg-dark-surface-container-low flex flex-col gap-gutter-xs">
<div className="flex justify-between text-body-sm">
<span>{t("Occupation C:\\ après transfert")}</span>
<span className="font-mono tabular-nums text-light-success dark:text-dark-success">{t("82,8 % → 75,1 %")}</span>
</div>
<div className="w-full h-2 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden">
<div className="h-full bg-light-success dark:bg-dark-success" style={{"width": "75.1%"}}>
</div>
</div>
</div>
<div className="p-gutter-md rounded bg-light-surface-container-low dark:bg-dark-surface-container-low flex flex-col gap-gutter-xs">
<div className="flex justify-between text-body-sm">
<span>{t("Occupation E:\\ après transfert")}</span>
<span className="font-mono tabular-nums text-accent">{t("66,5 % → 70,4 %")}</span>
</div>
<div className="w-full h-2 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden">
<div className="h-full bg-accent" style={{"width": "70.4%"}}>
</div>
</div>
</div>
</div>
<div className="flex flex-wrap items-center justify-between gap-gutter-lg pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant">
<label className="flex items-center gap-gutter-sm text-body-sm cursor-pointer">
<input className="rounded-sm border-light-outline dark:border-dark-outline bg-transparent text-accent focus:ring-accent" id="verify-checksum" type="checkbox" defaultChecked={true} disabled={true} />
<span>{t("Vérifier l'empreinte SHA-256 avant suppression de la source")}</span>
</label>
<div className="flex items-center gap-gutter-sm">
<button className="inline-flex items-center gap-gutter-sm px-gutter-lg py-gutter-sm rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-accent-hover dark:hover:bg-accent" id="open-confirm-btn" type="button" onClick={() => notify(t("Aperçu uniquement : aucune action sur vos fichiers."))} title={t("Aucune action système disponible en mode démonstration")}>
<ShieldCheck className="w-4 h-4" aria-hidden="true" />
<span className="text-label-lg">{t("Confirmer le déplacement")}</span>
</button>
</div>
</div>
</section>
<section className="rounded-md bg-light-primary-container dark:bg-dark-primary-container border border-accent p-gutter-lg flex flex-wrap items-center justify-between gap-gutter-lg" id="confirm-panel" hidden={true}>
<div className="flex items-start gap-gutter-md">
<AlertTriangle className="w-5 h-5 text-accent shrink-0" aria-hidden="true" />
<div>
<h3 className="font-title text-title-md text-light-on-primary-container dark:text-dark-on-primary-container">{t("Confirmation finale requise")}</h3>
<p className="text-body-sm text-light-on-primary-container dark:text-dark-on-primary-container">{t("Exécuter `tauri::invoke(\"execute_move_batch\")` pour déplacer 142,4 Go (128 fichiers) vers `E:\\VM_Archive` ?")}</p>
</div>
</div>
<div className="flex items-center gap-gutter-sm">
<button className="px-gutter-md py-gutter-xs rounded bg-light-surface-container dark:bg-dark-surface-container text-label-lg font-label" id="cancel-confirm-btn" type="button" onClick={() => notify(t("Interaction de démonstration, non reliée au système."))}>{t("Annuler")}</button>
<button className="px-gutter-lg py-gutter-xs rounded bg-accent text-dark-on-primary text-label-lg font-label" id="execute-move-btn" type="button" onClick={() => notify(t("Aperçu uniquement : aucune action sur vos fichiers."))} title={t("Aucune action système disponible en mode démonstration")}>{t("Exécuter maintenant")}</button>
</div>
</section>
<section className="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-success dark:border-dark-success p-gutter-lg flex items-center justify-between gap-gutter-md" id="move-success-banner" hidden={true}>
<div className="flex items-center gap-gutter-md">
<CheckCircle2 className="w-5 h-5 text-light-success dark:text-dark-success" aria-hidden="true" />
<span className="text-body-md">{t("Transfert simulé planifié dans la file Rust/Tauri (`job_id: #DF-2094`).")}</span>
</div>
<a className="text-label-lg text-accent hover:underline" href="#/historique">{t("Voir dans l'historique")}</a>
</section>
</div>
</main>
</div>
  );
}
