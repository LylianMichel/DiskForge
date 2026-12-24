import {useEffect,useRef,useState} from "react";
import {NativeSyncSchedule} from "./NativeSyncSchedule";
import {NativeSyncJournal} from "./NativeSyncJournal";
import {FolderSync,Loader2} from "lucide-react";
import {NativeSyncConflictReport} from "./NativeSyncConflictReport";
import {checkedConflictReport,type ConflictReport} from "./localSyncConflictApi";
import {bytes,errorText} from "./nativeApi";
import {checkedLocalSyncPreview,checkedWatchReport,type WatchReport,type DifferenceKind,type LocalSyncPreview,type LocalSyncPreviewApi} from "./localSyncPreviewApi";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
const labels:Record<DifferenceKind,string>={source_only:"Source seulement",destination_only:"Destination seulement",content_different:"Contenu différent",type_conflict:"Conflit de type",case_conflict:"Conflit de casse"};

export function NativeSyncForgePreview({api,disabled,onBusyChange}:{api:LocalSyncPreviewApi|null;disabled:boolean;onBusyChange:(value:boolean)=>void}){
  const [busy,setBusy]=useState(false),[cancelling,setCancelling]=useState(false),[purging,setPurging]=useState(false);
  const [conflicts,setConflicts]=useState<ConflictReport|null>(null),[checkingConflicts,setCheckingConflicts]=useState(false);
  const [watchReport,setWatchReport]=useState<WatchReport|null>(null),[watching,setWatching]=useState(false);
  const [report,setReport]=useState<LocalSyncPreview|null>(null),[error,setError]=useState(""),[message,setMessage]=useState("");
  const alive=useRef(false),lock=useRef(false),cancelRequested=useRef(false),currentApi=useRef(api);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(lock.current)void currentApi.current?.cancelLocalSyncPreview().catch(()=>{});};},[]);
  const start=async(persist=false)=>{
    if(!api||disabled||lock.current||(persist&&!api.chooseAndRecordLocalSync))return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;
    setBusy(true);onBusyChange(true);setError("");setMessage("");setReport(null);setWatchReport(null);setConflicts(null);setCancelling(false);
    try{
      const answer=checkedLocalSyncPreview(await (persist?api.chooseAndRecordLocalSync!():api.chooseLocalSyncPreview()));
      if(!alive.current)return;
      if(persist&&answer&&!answer.history)throw Error("Historique local non confirmé.");
      if(answer?.history){setReport(answer);if(cancelRequested.current)setMessage("L’observation était déjà enregistrée lors de la demande d’annulation.");}
      else if(cancelRequested.current)setMessage("Annulation demandée ; aucun aperçu confirmé.");
      else if(answer)setReport(answer);
      else setMessage("Sélection ou confirmation annulée.");
    }catch(e){if(alive.current)setError(cancelRequested.current?"Annulation demandée ; aucun aperçu confirmé.":errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setCancelling(false);}}
  };
  const watch=async()=>{
    if(!api?.chooseAndWatchLocalSync||disabled||lock.current)return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;
    setBusy(true);setWatching(true);onBusyChange(true);setReport(null);setWatchReport(null);setConflicts(null);setError("");setMessage("");setCancelling(false);
    try{
      const answer=checkedWatchReport(await api.chooseAndWatchLocalSync());
      if(!alive.current)return;
      if(answer)setWatchReport(answer);else setMessage("Surveillance non démarrée : sélection ou confirmation annulée.");
    }catch(e){if(alive.current)setError(errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setWatching(false);setCancelling(false);}}
  };
  const inspectConflicts=async()=>{
    if(!api?.chooseAndInspectSyncConflicts||disabled||lock.current)return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;
    setBusy(true);setCheckingConflicts(true);onBusyChange(true);setReport(null);setWatchReport(null);setConflicts(null);setError("");setMessage("");setCancelling(false);
    try{
      const answer=checkedConflictReport(await api.chooseAndInspectSyncConflicts());
      if(!alive.current)return;
      if(cancelRequested.current)setMessage("Analyse des conflits annulée ; aucun résultat confirmé.");
      else if(answer)setConflicts(answer);else setMessage("Analyse non démarrée : sélection ou confirmation annulée.");
    }catch(e){if(alive.current)setError(errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setCheckingConflicts(false);setCancelling(false);}}
  };
  const purge=async()=>{
    if(!api?.clearLocalSyncHistory||disabled||lock.current)return;
    lock.current=true;setBusy(true);setPurging(true);onBusyChange(true);setError("");setMessage("");
    try{const ok=await api.clearLocalSyncHistory();if(alive.current&&ok===true){setReport(null);setWatchReport(null);setConflicts(null);setMessage("Historique local effacé.");}}
    catch(e){if(alive.current)setError(errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setPurging(false);}}
  };
  const cancel=async()=>{
    if(!api||!lock.current||cancelling)return;
    cancelRequested.current=true;setCancelling(true);
    try{await api.cancelLocalSyncPreview();}
    catch(e){if(alive.current){setError(errorText(e));setCancelling(false);}}
  };
  return <article aria-label="Aperçu local SyncForge" className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <header className="flex items-start gap-gutter-md"><FolderSync className="w-8 h-8 text-accent shrink-0"/><div>
      <h2 className="font-headline text-headline-md">SyncForge — outils locaux de sauvegarde</h2>
      <p className={muted+" text-body-md"}>Sélectionnez deux dossiers locaux distincts (par exemple C: et D:), puis confirmez la lecture native. Les noms, types, dossiers vides, tailles et SHA-256 du flux principal sont observés. En aperçu simple, aucun chemin n’est conservé après cette session. L’indexation optionnelle conserve seulement des empreintes, types, tailles et révisions.</p>
      <p className={muted+" text-body-sm"}>Intégration locale partielle, Windows NTFS. L’aperçu compare sans copier. Selon l’installation, l’observation planifiée et les copies mono-fichier vérifiées (sauvegarde ou récupération) requièrent une sélection et une confirmation natives. Aucun écrasement, aucune synchronisation automatique ni connexion réseau. Pour la comparaison, fermez les applications utilisant les deux dossiers : 256 Gio / 10 min par dossier au maximum hors appel système bloqué.</p>
    </div></header>
    <div className="flex gap-gutter-sm flex-wrap"><button type="button" className={button} disabled={!api||disabled||busy} onClick={()=>void start()}>Prévisualiser deux dossiers</button>
      {api?.chooseAndRecordLocalSync&&<button type="button" className={secondary} disabled={disabled||busy} onClick={()=>void start(true)}>Observer et enregistrer les versions</button>}
      {api?.chooseAndWatchLocalSync&&<button type="button" className={secondary} disabled={disabled||busy} onClick={()=>void watch()}>Surveiller deux dossiers (3 min)</button>}
      {api?.chooseAndInspectSyncConflicts&&<button type="button" className={secondary} disabled={disabled||busy} onClick={()=>void inspectConflicts()}>Analyser les conflits</button>}
      {api?.clearLocalSyncHistory&&<button type="button" className={secondary} disabled={disabled||busy} onClick={()=>void purge()}>Effacer l’historique local</button>}
      {busy&&!purging&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>{watching?"Arrêter la surveillance":checkingConflicts?"Annuler l’analyse":"Annuler l’aperçu"}</button>}
    </div>
    {!api&&<p className={muted}>Fonction disponible seulement dans l'application native compatible.</p>}
    {busy&&<p role="status" className="flex gap-gutter-xs"><Loader2 className="w-4 h-4 animate-spin"/>{purging?"Confirmation de l’effacement local…":cancelling?"Annulation demandée, attente de la fin de lecture…":watching?"Surveillance temporaire et réconciliation, aucune copie…":checkingConflicts?"Comparaison et lecture de l’historique, aucune écriture…":"Sélection et confirmation natives, puis calcul des manifestes…"}</p>}
    {message&&<p role="status">{message}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error">Aperçu non confirmé : {error}</p>}
    {api?.chooseAndScheduleLocalSync&&api.setSyncSchedulePaused&&<NativeSyncSchedule api={api} disabled={disabled||busy} onBusyChange={onBusyChange}/>}
    {api?.listSyncJournal&&api.exportSyncJournal&&<NativeSyncJournal api={api} disabled={disabled||busy} onBusyChange={onBusyChange}/>}
    {conflicts&&<NativeSyncConflictReport report={conflicts} blocked={disabled||busy} onClear={()=>setConflicts(null)}/>}
    {watchReport&&<section aria-label="Bilan de surveillance locale" role="status" className={surface+" p-gutter-md"}>
      <h3 className="font-title">Surveillance terminée</h3>
      <p>{{duration_limit:"Fenêtre de surveillance terminée.",observation_limit:"Limite d’observations atteinte.",cancelled:"Arrêt demandé.",unavailable:"Réconciliation indisponible : historique précédent conservé."}[watchReport.status]}</p>
      <p>{watchReport.observations} observations confirmées • {watchReport.notifications} signaux de changement (pas un nombre de fichiers modifiés).</p>
      {watchReport.last_version&&<p>Dernière révision enregistrée : {watchReport.last_version.revision} • {watchReport.last_version.history_count} versions conservées.</p>}
      <p className={muted}>Aucun transfert ni suppression. Pour reprendre, sélectionnez et confirmez à nouveau deux dossiers.</p>
    </section>}
    {report&&<section aria-label="Différences observées" className="flex flex-col gap-gutter-md">
      <p role="status">Source : {report.source_entries} entrées, {bytes(report.source_bytes)} • Destination : {report.destination_entries} entrées, {bytes(report.destination_bytes)}</p>
      <dl className="grid grid-cols-2 lg:grid-cols-5 gap-gutter-sm">
        {[[report.equal,"Identiques observées"],[report.source_only,"Source seulement"],[report.destination_only,"Destination seulement"],[report.different,"Contenu différent"],[report.conflicts,"Conflits"]].map(([value,label])=><div key={label} className={surface+" p-gutter-sm"}><dt className={muted+" text-label-sm"}>{label}</dt><dd className="font-headline text-headline-md">{value}</dd></div>)}
      </dl>
      {report.preview.length===0?<p>Aucune différence observée dans le contenu principal. Cette observation n’est pas un snapshot ni une preuve de restauration.</p>:<div className="overflow-auto"><table className="w-full text-body-sm"><thead><tr className="text-left"><th scope="col">État observé</th><th scope="col">Source relative</th><th scope="col">Destination relative</th></tr></thead><tbody>
        {report.preview.map(row=><tr key={row.source??row.destination} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="py-gutter-xs">{labels[row.kind]}</td><td className="font-mono break-all">{row.source??"—"}</td><td className="font-mono break-all">{row.destination??"—"}</td></tr>)}
      </tbody></table></div>}
      {report.preview_truncated&&<p className={muted}>100 premières différences affichées ; les compteurs couvrent l’ensemble des observations.</p>}
      {report.history&&<section aria-label="Historique local des versions"><h3 className="font-title">Observation enregistrée — révision {report.history.revision}</h3><p>{report.history.new_versions} nouvelles versions, {report.history.unchanged} inchangées, {report.history.absent} absences observées, {report.history.history_count} versions conservées.</p><p className={muted}>Métadonnées locales uniquement. Une absence n’est pas une suppression ni une instruction de synchronisation.</p></section>}
      <p className={muted+" text-body-sm"}>Observations relatives seulement. Ni les ACL ni les flux secondaires ne sont validés ; aucune action autorisée sur une entrée à partir de ce rapport.</p>
      <button type="button" className={secondary+" self-start"} onClick={()=>setReport(null)}>Effacer l’aperçu</button>{report.history&&<p className={muted}>Effacer l’aperçu ne supprime pas l’historique local.</p>}
    </section>}
  </article>;
}
