import { useEffect, useRef, useState } from "react";
import { FileJson, FileSpreadsheet, FlaskConical, RefreshCw, RotateCcw, Sun } from "lucide-react";
import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {formatDisplayBytes,formatDisplayDateTime} from "./displayFormatting";
import {fileForgeReadOnlyText,type FileForgeReadOnlyMessage} from "./fileForgeReadOnlyLocale";
import type { ReportRow, ReportStatus, ReportsApi } from "./reportsApi";
import { useView } from "./viewState";

const surface = "rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted = "text-light-on-surface-variant dark:text-dark-on-surface-variant";
const secondary = "inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-label-lg disabled:opacity-40";
const primary = "inline-flex items-center justify-center gap-gutter-xs px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";

const labels: Record<ReportStatus, string> = {
  planned: "Planifié, non confirmé",
  copying: "Copie non confirmée",
  verified: "Contenu vérifié, publication non confirmée",
  published: "Copie publiée",
  interrupted: "Interrompu",
  failed: "Échec ou incertain",
  verified_unpublished: "Publication refusée",
};
function statusColor(status: ReportStatus): string {
  return status === "published" ? "text-light-success dark:text-dark-success" :
    status === "failed" || status === "interrupted" || status === "verified_unpublished" ?
      "text-light-error dark:text-dark-error" : "text-light-warning dark:text-dark-warning";
}
function reportId(id: number): string { return "RPT-" + id.toString().padStart(4, "0"); }
function date(timestamp: number,locale:DisplayLocale): string {
  const d = new Date(timestamp * 1000);
  return Number.isFinite(d.getTime()) ? formatDisplayDateTime(d,locale)! : fileForgeReadOnlyText(locale,"Date indisponible");
}

const fixtures: ReportRow[] = [
  { id: 8, total_bytes: 4096, copied_bytes: 4096, status: "published", restore_candidate: true, updated_at: 1700000000 },
  { id: 7, total_bytes: 8192, copied_bytes: 2048, status: "interrupted", restore_candidate: false, updated_at: 1699999000 },
  { id: 6, total_bytes: 512, copied_bytes: 512, status: "verified_unpublished", restore_candidate: false, updated_at: 1699998000 },
];

type Filter = "all" | "published" | "other";
export function NativeReports({ api, demo = false,locale=DEFAULT_LOCALE }: { api: ReportsApi | null; demo?: boolean;locale?:DisplayLocale }) {
  const t=(message:FileForgeReadOnlyMessage)=>fileForgeReadOnlyText(locale,message);
  const [rows, setRows] = useState<ReportRow[] | null>(demo ? fixtures : null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [filter, setFilter] = useState<Filter>("all"), [query, setQuery] = useState("");
  const [permission, setPermission] = useState(false), [busy, setBusy] = useState(false);
  const [error, setError] = useState(""), [listError, setListError] = useState(""), [result, setResult] = useState(""), [retry, setRetry] = useState(0);
  const alive = useRef(false), lock = useRef(false);
  const selected = rows?.find(row => row.id === selectedId);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (demo || !api) return;
    let cancelled = false;
    setRows(null); setSelectedId(null); setPermission(false); setListError("");
    api.listReports().then(value => { if (!cancelled) setRows(value); })
      .catch(() => { if (!cancelled) setListError("Lecture du journal des rapports indisponible. Réessayez avec Actualiser."); });
    return () => { cancelled = true; };
  }, [api, demo, retry]);
  const filtered = (rows ?? []).filter(row =>
    (filter === "all" || (filter === "published" && row.status === "published") || (filter === "other" && row.status !== "published")) &&
    (reportId(row.id).toLowerCase().includes(query.trim().toLowerCase()) ||
      labels[row.status].toLowerCase().includes(query.trim().toLowerCase())));
  const disabled = demo || !api || !selected || busy || !filtered.some(row => row.id === selected.id);
  const select = (id: number) => { setSelectedId(id); setPermission(false); setResult(""); setError(""); };

  async function execute(kind: "json" | "csv" | "restore") {
    if (!api || !selected || disabled || lock.current || (kind === "restore" && (!selected.restore_candidate || !permission))) return;
    lock.current = true; setBusy(true); setError(""); setResult("");
    try {
      if (kind === "restore") {
        setPermission(false);
        const restored = await api.restoreReport(selected.id);
        if (!alive.current) return;
        if (!restored) setResult("Restauration annulée avant confirmation.");
        else if (restored.status === "published") {
          setResult("Nouvelle copie de restauration vérifiée et publiée. La sauvegarde reste intacte.");
          setRetry(v => v + 1);
        } else {
          setError("Restauration non confirmée : " + labels[restored.status] + ". Vérifiez le journal ; aucun nouvel essai automatique.");
          setRetry(v => v + 1);
        }
      } else {
        const filename = await api.exportReport(selected.id, kind);
        if (!alive.current) return;
        const expectedFilename = "diskforge-rapport-" + selected.id + "." + kind;
        if (filename === null) setResult("Export annulé avant confirmation.");
        else if (filename === expectedFilename) setResult("Rapport sans chemins ni empreinte exporté : " + expectedFilename);
        else throw new Error("Nom de rapport inattendu.");
      }
    } catch {
      if (alive.current) {
        setError(kind === "restore"
          ? "Restauration non confirmée. Vérifiez le journal avant un nouvel essai."
          : "Export du rapport non confirmé. Vérifiez l’accès au dossier et la présence d’un fichier cible.");
      }
    } finally {
      lock.current = false;
      if (alive.current) setBusy(false);
    }
  }

  return <section aria-label={t("Rapports et restauration")} className="flex flex-col gap-gutter-lg">
    <article className={surface + " p-gutter-md flex flex-wrap items-center justify-between gap-gutter-sm"}>
      <div role="group" aria-label={t("Filtrer les rapports")} className="flex flex-wrap gap-gutter-xs">
        {([["all", t("Tous (") + (rows?.length ?? "—") + ")"], ["published", t("Publiés")], ["other", t("Non confirmés")]] as const).map(([key, label]) =>
          <button key={key} type="button" aria-pressed={filter === key} className={filter === key ? primary : secondary} disabled={busy}
            onClick={() => { setFilter(key); setSelectedId(null); setPermission(false); }}>{label}</button>)}
      </div>
      <div className="flex flex-wrap gap-gutter-sm">
        <label className="sr-only" htmlFor="report-search">{t("ID ou statut du rapport")}</label>
        <input id="report-search" type="search" value={query} disabled={busy} placeholder={t("ID ou statut…")} className={surface + " px-gutter-sm py-gutter-xs text-body-sm placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant"}
          onChange={event => { setQuery(event.target.value); setSelectedId(null); setPermission(false); }}/>
        <button type="button" className={secondary} disabled={disabled} onClick={() => void execute("json")}><FileJson className="w-4 h-4 text-accent"/>Exporter JSON</button>
        <button type="button" className={secondary} disabled={disabled} onClick={() => void execute("csv")}><FileSpreadsheet className="w-4 h-4 text-accent"/>Exporter CSV</button>
        <button type="button" className={secondary} disabled={demo || !api || busy} onClick={() => { setResult(""); setError(""); setRetry(v => v + 1); }}><RefreshCw className="w-4 h-4 text-accent"/>{t("Actualiser")}</button>
      </div>
    </article>
    <p className={muted + " text-body-sm"}>{t(demo ? "Aperçu fictif : aucune opération réelle et aucun export." :
      "100 copies récentes maximum. Les rapports n’incluent ni chemin, nom de fichier, empreinte SHA-256, ni erreur brute. Sélectionnez une ligne pour exporter.")}</p>
    {!api && !demo && <p role="status">{t("Rapports natifs indisponibles.")}</p>}
    {api && !demo && rows === null && !listError && <p role="status">{t("Lecture du journal…")}</p>}
    {listError && <p role="alert" className="text-light-error dark:text-dark-error break-all">{listError}</p>}
    {error && <p role="alert" className="text-light-error dark:text-dark-error break-all">{error}</p>}
    {result && <p role="status" className={muted}>{result}</p>}
    <div className="grid grid-cols-1 xl:grid-cols-5 gap-gutter-lg items-start">
      <article className={surface + " min-w-0 xl:col-span-3 overflow-x-auto"}>
        <table className="w-full min-w-[33rem] text-left border-collapse">
          <thead className={"bg-light-surface-container-low dark:bg-dark-surface-container-low text-label-sm uppercase " + muted}>
            <tr>{(["Rapport & date", "Opération", "Volume", "État"] as const).map(title => <th key={title} scope="col" className="px-gutter-md py-gutter-sm">{t(title)}</th>)}</tr>
          </thead>
          <tbody>{filtered.map(row => <tr key={row.id} className={"border-t border-light-outline-variant dark:border-dark-outline-variant " +
            (row.id === selectedId ? "bg-light-surface-container-high dark:bg-dark-surface-container-high" : "")} data-report-row={row.id}>
            <td className="px-gutter-md py-gutter-sm"><button type="button" className="font-mono text-accent text-body-md hover:underline" disabled={busy}
              aria-pressed={row.id === selectedId} onClick={() => select(row.id)}>{reportId(row.id)}</button>
              <p className={muted + " text-body-sm"}>{date(row.updated_at,locale)}</p></td>
            <td className="px-gutter-md py-gutter-sm"><p className="font-title text-title-md">{t("Copie locale")}</p><p className={muted + " text-body-sm"}>{t("Chemins masqués")}</p></td>
            <td className="px-gutter-md py-gutter-sm font-mono text-mono-sm tabular-nums whitespace-nowrap">{formatDisplayBytes(row.copied_bytes,locale)} / {formatDisplayBytes(row.total_bytes,locale)}</td>
            <td className="px-gutter-md py-gutter-sm"><span className={"inline-flex whitespace-nowrap text-label-sm rounded-sm px-gutter-xs py-gutter-xs bg-light-surface-container-high dark:bg-dark-surface-container-high " + statusColor(row.status)}>{labels[row.status]}</span></td>
          </tr>)}</tbody>
        </table>
        {rows !== null && filtered.length === 0 && <p className={muted + " p-gutter-lg"}>{t("Aucun rapport correspondant.")}</p>}
      </article>
      <aside className={surface + " xl:col-span-2 p-gutter-md flex flex-col gap-gutter-md"}>
        <div className="flex justify-between gap-gutter-sm items-center border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-sm">
          <h2 className="font-title text-title-md flex items-center gap-gutter-sm"><RotateCcw className="w-4 h-4 text-accent"/>{t("Aperçu & restauration")}</h2>
          {selected && <span className="text-accent font-mono text-mono-sm">{reportId(selected.id)}</span>}
        </div>
        {!selected ? <p className={muted}>{t("Sélectionnez un rapport dans le tableau.")}</p> : <>
          <div className="bg-light-surface-container-low dark:bg-dark-surface-container-low rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
            <h3 className="font-title text-title-md">{t("Copie de fichier local")}</h3>
            <dl className="grid grid-cols-2 gap-gutter-xs text-body-sm">
              <dt className={muted}>{t("Volume traité")}</dt><dd className="font-mono text-right">{formatDisplayBytes(selected.copied_bytes,locale)}</dd>
              <dt className={muted}>{t("État enregistré")}</dt><dd className={statusColor(selected.status) + " text-right"}>{labels[selected.status]}</dd>
              <dt className={muted}>Restauration assistée</dt><dd className="text-right">{selected.restore_candidate ? "À vérifier" : "Refusée"}</dd>
            </dl>
            <div className="border-t border-light-outline-variant dark:border-dark-outline-variant pt-gutter-sm">
              <p className={muted + " uppercase text-label-sm"}>Plan de restauration assistée</p>
              <p className="text-body-sm">Sélection native de la sauvegarde, vérification de sa taille et de son SHA-256, puis copie dans un dossier vide. Aucun retour automatique au chemin d’origine.</p>
              <p className={muted + " text-body-sm mt-gutter-xs"}>Fichiers ordinaires NTFS, jusqu’à 1 Gio. Aucun écrasement ni suppression ; les métadonnées étendues ne sont pas restaurées. Après confirmation, pas d’annulation ni délai maximal garanti. Ne modifiez pas le dossier cible pendant l’opération.</p>
            </div>
          </div>
          <label className="flex items-start gap-gutter-sm text-body-sm">
            <input type="checkbox" className="accent-accent mt-1" checked={permission}
              disabled={disabled || !selected.restore_candidate} onChange={event => setPermission(event.target.checked)}/>
            <span>Je confirme que seule une nouvelle copie de sauvegarde vérifiée est autorisée. La sauvegarde reste intacte.</span>
          </label>
          <button type="button" className={primary + " self-end"} disabled={disabled || !selected.restore_candidate || !permission}
            onClick={() => void execute("restore")}>Vérifier et restaurer</button>
        </>}
        {busy && <p role="status" className={muted}>Sélection native ou opération en cours…</p>}
      </aside>
    </div>
  </section>;
}

/** Web preview: no native action, explicit fictional fixtures. */
export function ReportsDemo({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}) {
  const t=(message:FileForgeReadOnlyMessage)=>fileForgeReadOnlyText(locale,message);
  const { theme, toggleTheme } = useView();
  return <div className="flex-1 flex flex-col min-w-0">
    <header className="h-14 px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md">
      <div className="flex items-center gap-gutter-md"><h1 className="font-headline text-headline-md">{t("Rapports et restauration")}</h1>
        <span className={secondary + " text-label-sm"}><FlaskConical className="w-4 h-4 text-accent"/>{t("Données fictives")}</span></div>
      <button id="theme-toggle" type="button" className={secondary} onClick={toggleTheme}><Sun className="w-4 h-4 text-accent"/>{t(theme === "dark" ? "Mode clair" : "Mode sombre")}</button>
    </header>
    <main className="p-gutter-xl"><NativeReports api={null} demo locale={locale}/></main>
  </div>;
}
