import {NativeSyncDiffTable,NativeSyncDecisionPreview} from "./NativeSyncDiffTable";
import {NativeSyncResolution,useConflictResolution,choiceLabels} from "./NativeSyncResolution";
import type {ConflictKind,ConflictReport} from "./localSyncConflictApi";
const labels:Record<ConflictKind,string>={source_changed:"Édition source",destination_changed:"Édition destination",concurrent_change:"Éditions concurrentes possibles",source_absent:"Source absente",destination_absent:"Destination absente",structural_conflict:"Conflit de type ou casse",indeterminate:"Base commune indéterminée"};
export function NativeSyncConflictReport({report,onClear,blocked=false}:{report:ConflictReport;onClear:()=>void;blocked?:boolean}){
  const resolution=useConflictResolution(report);
  const {selected,decisions,working}=resolution;
  return <section aria-label="Analyse des conflits SyncForge" className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
    <h3 className="font-headline text-title-md">Éditions et conflits observés</h3>
    <p>{report.history_revision===null?"Aucun historique confirmé pour cette paire. Les écarts sans base restent indéterminés.":`Historique local consulté jusqu’à la révision ${report.history_revision} (lecture seule).`}</p>
    <p>{report.equal} entrées identiques observées</p>
    <dl className="grid grid-cols-2 lg:grid-cols-4 gap-gutter-sm">{(Object.keys(labels) as ConflictKind[]).map(k=><div key={k}><dt className="text-label-sm">{labels[k]}</dt><dd className="font-headline text-headline-md">{report[k]}</dd></div>)}</dl>
    {report.preview.length>0&&<NativeSyncDiffTable rows={report.preview} selected={selected} renderDecision={index=><button type="button" className="px-gutter-sm py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-40" aria-pressed={selected===index} aria-controls={selected===index?"sync-conflict-resolution":undefined} aria-label={"Examiner l’écart "+(index+1)} disabled={working||blocked} onClick={()=>resolution.select(index)}>{choiceLabels[decisions[index]?.choice??"undecided"]}</button>}/>}
    {selected!==null&&report.preview[selected]&&<NativeSyncDecisionPreview row={report.preview[selected]}/>}
    {report.preview.length===0?<p role="status">Aucun écart observé : aucune décision nécessaire.</p>:<NativeSyncResolution report={report} state={resolution} blocked={blocked}/>}
    {report.preview_truncated&&<p>100 premiers écarts affichés ; les compteurs couvrent l’ensemble de la capture.</p>}
    <p>Cette analyse seule est une observation, pas une causalité ni un plan d’application. Elle ne modifie aucun fichier ni l’index. Une copie distincte est une opération native volontaire, séparée.</p>
    <p>Pour conserver les deux versions, utilisez l’assistant de copies distinctes dans Transferts : choisissez à nouveau le premier fichier puis le dossier cible, confirmez son nouveau nom, et recommencez avec le second fichier. Aucun chemin ou droit d’accès n’est transmis depuis ce rapport.</p>
    <a href={working||blocked?undefined:"#/transfert"} aria-disabled={working||blocked} className="self-start px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high">Ouvrir l’assistant de copies distinctes</a>
    <button type="button" className="self-start px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high" disabled={working||blocked} onClick={onClear}>Effacer l’analyse</button>
  </section>;
}
