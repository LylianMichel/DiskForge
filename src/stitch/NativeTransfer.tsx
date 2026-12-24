import {NativeSyncForgePreview} from "./NativeSyncForgePreview";
import {localSyncPreviewApiFor} from "./localSyncPreviewApi";
import {useEffect,useRef,useState} from "react";
import {ArrowRight,ShieldCheck,FolderSync,Loader2,RefreshCw} from "lucide-react";
import {bytes,errorText,type NativeApi,type TransferRecord} from "./nativeApi";
import {NativeDirectoryComparison} from "./NativeDirectoryComparison";
import {directoryComparisonApiFor} from "./directoryComparisonApi";
const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
const statusLabel:Record<TransferRecord["status"],string>={planned:"Plan enregistré, résultat non confirmé",copying:"Copie en cours / non confirmée",verified:"Contenu vérifié, publication non confirmée",published:"Copie vérifiée et publiée",interrupted:"Interrompu",failed:"Échec ou résultat incertain",verified_unpublished:"Copie vérifiée, publication refusée"};
// Historical journal rows may predate native path display validation.
function showLiteral(value:string):string {
  return value.replace(/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/g, c => "\\u{"+c.codePointAt(0)!.toString(16)+"}");
}
function TransferDetails({job}:{job:TransferRecord}) {
  const percent=job.total_bytes>0?Math.min(100,Math.max(0,Math.floor(job.copied_bytes/job.total_bytes*100))):job.status==="published"?100:0;
  return <article className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <div className="grid grid-cols-1 lg:grid-cols-11 gap-gutter-md items-center"><div className="lg:col-span-5"><p className={muted+" uppercase text-label-sm"}>Source (conservée)</p><p className="font-mono break-all">{showLiteral(job.source)}</p></div><ArrowRight className="lg:col-span-1 text-accent w-6 h-6"/><div className="lg:col-span-5"><p className="text-accent uppercase text-label-sm">Destination choisie</p><p className="font-mono break-all">{showLiteral(job.destination)}</p></div></div>
    <div><p className="font-title text-title-md" role="status">#{job.id} • {statusLabel[job.status]}</p><p className={muted+" text-body-sm"}>{bytes(job.copied_bytes)} / {bytes(job.total_bytes)} copiés</p><progress className="w-full h-2 accent-accent" value={percent} max={100} aria-label="Octets copiés"/></div>
    {job.partial_name&&<p className={muted+" text-body-sm break-all"}>Partiel : {showLiteral(job.partial_name)}. Ne pas le réutiliser ni le supprimer automatiquement.</p>}
    {job.sha256&&<p className="font-mono text-mono-sm break-all">SHA-256 : {job.sha256}</p>}
    {job.error&&<p role="alert" className="text-light-error dark:text-dark-error break-all">{showLiteral(job.error)}</p>}
    {job.status==="published"&&<p className="text-light-success dark:text-dark-success">La copie est vérifiée. Le fichier source n’a pas été supprimé : aucun espace n’est libéré automatiquement.</p>}
  </article>;
}
export function NativeTransfer({api}:{api:NativeApi|null}) {
  const [job,setJob]=useState<TransferRecord|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(""),[retry,setRetry]=useState(0),[directoryBusy,setDirectoryBusy]=useState(false),[syncBusy,setSyncBusy]=useState(false);
  const alive=useRef(false), lock=useRef(false); const active=job?.status==="copying";
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  useEffect(()=>{if(!api?.transferStatus)return;let stopped=false;let timer:number|undefined;
    const poll=async()=>{try{const current=await api.transferStatus();if(stopped)return;setJob(current);if(current?.status==="copying")timer=window.setTimeout(poll,400);}catch(e){if(!stopped)setError(errorText(e));}};
    void poll();return()=>{stopped=true;window.clearTimeout(timer);};},[api,retry]);
  const choose=async()=>{if(!api?.chooseTransfer||lock.current||active||directoryBusy||syncBusy)return;lock.current=true;setBusy(true);setError("");
    try{const current=await api.chooseTransfer();if(alive.current&&current){setJob(current);setRetry(v=>v+1);}}
    catch(e){if(alive.current)setError(errorText(e));}finally{lock.current=false;if(alive.current)setBusy(false);}};
  const cancel=async()=>{if(!api?.cancelTransfer||!job||!active)return;try{await api.cancelTransfer(job.id);setRetry(v=>v+1);}catch(e){setError(errorText(e));}};
  return <section aria-label="Transfert natif" className="flex flex-col gap-gutter-lg">
    <article className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}><div className="flex items-start gap-gutter-md"><ShieldCheck className="w-8 h-8 text-accent shrink-0"/><div><h2 className="font-headline text-headline-md">Copie sécurisée V0.4</h2><p className={muted+" text-body-md"}>Un fichier ordinaire à la fois, entre dossiers NTFS locaux sur Windows. Sélection puis confirmation dans les fenêtres natives. L’original est toujours conservé ; aucune substitution d’un fichier existant. Les ACL, flux secondaires et métadonnées étendues ne sont pas copiés.</p></div></div>
    <div className="flex flex-wrap gap-gutter-sm"><button type="button" className={button} disabled={!api?.chooseTransfer||busy||active||directoryBusy||syncBusy} onClick={()=>void choose()}><FolderSync className="w-4 h-4"/>Choisir un fichier et sa destination</button>{active&&<button type="button" className={secondary} onClick={()=>void cancel()}>Annuler la copie</button>}<button type="button" className={secondary} onClick={()=>{setError("");setRetry(v=>v+1);}}>Actualiser le transfert</button><a href="#/historique" className={secondary}>Journal des transferts</a></div>
    {busy&&<p role="status" className="flex gap-gutter-sm"><Loader2 className="w-4 h-4 animate-spin"/>Sélection ou confirmation native…</p>}
    {active&&<p role="status" className={muted}>Lecture, écriture et vérification. La progression à 100 % ne signifie pas encore que la publication est terminée.</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error">{error}</p>}</article>
    {job&&<TransferDetails job={job}/>}
    <NativeDirectoryComparison api={directoryComparisonApiFor(api)} disabled={busy||active||syncBusy} onBusyChange={setDirectoryBusy}/>
    <NativeSyncForgePreview api={localSyncPreviewApiFor(api)} disabled={busy||active||directoryBusy} onBusyChange={setSyncBusy}/>
  </section>;
}
export function NativeTransferHistory({api}:{api:NativeApi|null}) {
  const [rows,setRows]=useState<TransferRecord[]|null>(null),[error,setError]=useState(""),[retry,setRetry]=useState(0);
  useEffect(()=>{if(!api?.transferHistory)return;let stopped=false;setError("");api.transferHistory().then(value=>{if(!stopped)setRows(value);}).catch(e=>{if(!stopped)setError(errorText(e));});return()=>{stopped=true;};},[api,retry]);
  return <section aria-label="Journal natif des transferts" className="flex flex-col gap-gutter-lg"><article className={surface+" p-gutter-lg flex justify-between items-center gap-gutter-md"}><div><h2 className="font-headline text-headline-md">Journal local</h2><p className={muted+" text-body-sm"}>100 opérations récentes. Un état non terminal après une interruption doit être contrôlé manuellement ; aucune reprise automatique.</p></div><button type="button" className={button} onClick={()=>setRetry(v=>v+1)}><RefreshCw className="w-4 h-4"/>Actualiser</button></article>{error&&<p role="alert">{error}</p>}{rows?.length===0&&<p className={muted}>Aucun transfert enregistré.</p>}{rows?.map(job=><TransferDetails key={job.id} job={job}/>)}</section>;
}
