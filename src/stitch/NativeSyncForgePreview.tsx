import {useEffect,useRef,useState} from "react";
import {FolderSync,Loader2} from "lucide-react";
import {bytes,errorText} from "./nativeApi";
import {checkedLocalSyncPreview,type DifferenceKind,type LocalSyncPreview,type LocalSyncPreviewApi} from "./localSyncPreviewApi";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
const labels:Record<DifferenceKind,string>={source_only:"Source seulement",destination_only:"Destination seulement",content_different:"Contenu différent",type_conflict:"Conflit de type",case_conflict:"Conflit de casse"};

export function NativeSyncForgePreview({api,disabled,onBusyChange}:{api:LocalSyncPreviewApi|null;disabled:boolean;onBusyChange:(value:boolean)=>void}){
  const [busy,setBusy]=useState(false),[cancelling,setCancelling]=useState(false);
  const [report,setReport]=useState<LocalSyncPreview|null>(null),[error,setError]=useState(""),[message,setMessage]=useState("");
  const alive=useRef(false),lock=useRef(false),cancelRequested=useRef(false),currentApi=useRef(api);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(lock.current)void currentApi.current?.cancelLocalSyncPreview().catch(()=>{});};},[]);
  const start=async()=>{
    if(!api||disabled||lock.current)return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;
    setBusy(true);onBusyChange(true);setError("");setMessage("");setReport(null);setCancelling(false);
    try{
      const answer=checkedLocalSyncPreview(await api.chooseLocalSyncPreview());
      if(!alive.current)return;
      if(cancelRequested.current)setMessage("Annulation demandée ; aucun aperçu confirmé.");
      else if(answer)setReport(answer);
      else setMessage("Sélection ou confirmation annulée.");
    }catch(e){if(alive.current)setError(cancelRequested.current?"Annulation demandée ; aucun aperçu confirmé.":errorText(e));}
    finally{lock.current=false;if(alive.current){setBusy(false);setCancelling(false);onBusyChange(false);}}
  };
  const cancel=async()=>{
    if(!api||!lock.current||cancelling)return;
    cancelRequested.current=true;setCancelling(true);
    try{await api.cancelLocalSyncPreview();}
    catch(e){if(alive.current){setError(errorText(e));setCancelling(false);}}
  };
  return <article aria-label="Aperçu local SyncForge" className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <header className="flex items-start gap-gutter-md"><FolderSync className="w-8 h-8 text-accent shrink-0"/><div>
      <h2 className="font-headline text-headline-md">SyncForge — aperçu local de sauvegarde</h2>
      <p className={muted+" text-body-md"}>Sélectionnez deux dossiers locaux distincts (par exemple C: et D:), puis confirmez la lecture native. Les noms, types, dossiers vides, tailles et SHA-256 du flux principal sont observés. Aucun chemin n’est conservé après cette session.</p>
      <p className={muted+" text-body-sm"}>Intégration partielle, Windows NTFS local. Aucune copie, suppression, écrasement, planification, restauration ou connexion réseau : l’aperçu ne déclenche jamais une sauvegarde. Fermez les applications utilisant les deux dossiers. 256 Gio / 10 min par dossier au maximum hors appel système bloqué.</p>
    </div></header>
    <div className="flex gap-gutter-sm flex-wrap"><button type="button" className={button} disabled={!api||disabled||busy} onClick={()=>void start()}>Prévisualiser deux dossiers</button>
      {busy&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>Annuler l’aperçu</button>}
    </div>
    {!api&&<p className={muted}>Fonction disponible seulement dans l'application native compatible.</p>}
    {busy&&<p role="status" className="flex gap-gutter-xs"><Loader2 className="w-4 h-4 animate-spin"/>{cancelling?"Annulation demandée, attente de la fin de lecture…":"Sélection et confirmation natives, puis calcul des manifestes…"}</p>}
    {message&&<p role="status">{message}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error">Aperçu non confirmé : {error}</p>}
    {report&&<section aria-label="Différences observées" className="flex flex-col gap-gutter-md">
      <p role="status">Source : {report.source_entries} entrées, {bytes(report.source_bytes)} • Destination : {report.destination_entries} entrées, {bytes(report.destination_bytes)}</p>
      <dl className="grid grid-cols-2 lg:grid-cols-5 gap-gutter-sm">
        {[[report.equal,"Identiques observées"],[report.source_only,"Source seulement"],[report.destination_only,"Destination seulement"],[report.different,"Contenu différent"],[report.conflicts,"Conflits"]].map(([value,label])=><div key={label} className={surface+" p-gutter-sm"}><dt className={muted+" text-label-sm"}>{label}</dt><dd className="font-headline text-headline-md">{value}</dd></div>)}
      </dl>
      {report.preview.length===0?<p>Aucune différence observée dans le contenu principal. Cette observation n’est pas un snapshot ni une preuve de restauration.</p>:<div className="overflow-auto"><table className="w-full text-body-sm"><thead><tr className="text-left"><th scope="col">État observé</th><th scope="col">Source relative</th><th scope="col">Destination relative</th></tr></thead><tbody>
        {report.preview.map(row=><tr key={row.source??row.destination} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="py-gutter-xs">{labels[row.kind]}</td><td className="font-mono break-all">{row.source??"—"}</td><td className="font-mono break-all">{row.destination??"—"}</td></tr>)}
      </tbody></table></div>}
      {report.preview_truncated&&<p className={muted}>100 premières différences affichées ; les compteurs couvrent l’ensemble des observations.</p>}
      <p className={muted+" text-body-sm"}>Observations relatives seulement. Ni les ACL, ni les flux secondaires, ni les versions ne sont validés ; aucune action autorisée sur une entrée à partir de ce rapport.</p>
      <button type="button" className={secondary+" self-start"} onClick={()=>setReport(null)}>Effacer l’aperçu</button>
    </section>}
  </article>;
}
