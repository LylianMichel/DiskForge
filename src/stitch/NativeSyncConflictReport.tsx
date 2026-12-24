import type {ConflictKind,ConflictReport} from "./localSyncConflictApi";
const labels:Record<ConflictKind,string>={source_changed:"Édition source",destination_changed:"Édition destination",concurrent_change:"Éditions concurrentes possibles",source_absent:"Source absente",destination_absent:"Destination absente",structural_conflict:"Conflit de type ou casse",indeterminate:"Base commune indéterminée"};
export function NativeSyncConflictReport({report,onClear}:{report:ConflictReport;onClear:()=>void}){
  return <section aria-label="Analyse des conflits SyncForge" className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
    <h3 className="font-headline text-title-md">Éditions et conflits observés</h3>
    <p>{report.history_revision===null?"Aucun historique confirmé pour cette paire. Les écarts sans base restent indéterminés.":`Historique local consulté jusqu’à la révision ${report.history_revision} (lecture seule).`}</p>
    <p>{report.equal} entrées identiques observées</p>
    <dl className="grid grid-cols-2 lg:grid-cols-4 gap-gutter-sm">{(Object.keys(labels) as ConflictKind[]).map(k=><div key={k}><dt className="text-label-sm">{labels[k]}</dt><dd className="font-headline text-headline-md">{report[k]}</dd></div>)}</dl>
    {report.preview.length>0&&<div className="overflow-auto"><table className="text-body-sm w-full"><thead><tr className="text-left"><th scope="col">État observé</th><th scope="col">Source relative</th><th scope="col">Destination relative</th><th scope="col">Révision commune</th></tr></thead><tbody>{report.preview.map(row=><tr key={row.source??row.destination} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td>{labels[row.kind]}</td><td className="font-mono break-all">{row.source??"—"}</td><td className="font-mono break-all">{row.destination??"—"}</td><td>{row.base_revision??"Non prouvée"}</td></tr>)}</tbody></table></div>}
    {report.preview_truncated&&<p>100 premiers écarts affichés ; les compteurs couvrent l’ensemble de la capture.</p>}
    <p>Les états sont des preuves observées, pas une causalité ni un plan d’application. Aucun écrasement, transfert, suppression ou changement de l’index n’a été effectué.</p>
    <p>Pour conserver les deux versions, utilisez l’assistant de copies distinctes dans Transferts : choisissez à nouveau le premier fichier puis le dossier cible, confirmez son nouveau nom, et recommencez avec le second fichier. Aucun chemin ou droit d’accès n’est transmis depuis ce rapport.</p>
    <a href="#/transfert" className="self-start px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high">Ouvrir l’assistant de copies distinctes</a>
    <button type="button" className="self-start px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high" onClick={onClear}>Effacer l’analyse</button>
  </section>;
}
