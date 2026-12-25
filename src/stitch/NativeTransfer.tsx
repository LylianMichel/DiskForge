import {NativeCopyQueue} from "./NativeCopyQueue";
import {NativeTransferPauseControls} from "./NativeTransferPauseControls";
import {NativeSyncForgePreview} from "./NativeSyncForgePreview";
import {localSyncPreviewApiFor} from "./localSyncPreviewApi";
import {useEffect,useState} from "react";
import type {NativeTransferState} from "./useTransfer";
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
/** One copy panel, same NativeTransferState instance on both routes. */
export function NativeTransferCopyPanel({transfer,origin,blocked=false}:{transfer:NativeTransferState;origin:"fileforge"|"transfer";blocked?:boolean}) {
  const {job,busy,active,cancelling,directoryBusy,syncBusy,error,notice,unconfirmedAttempt,available,distinctAvailable,canCancel,observe,choose,cancel,refresh}=transfer;
  useEffect(()=>{observe();},[observe]);
  const fileforge=origin==="fileforge";
  return <section id={fileforge?"fileforge-native-copy":undefined} tabIndex={fileforge?-1:undefined} aria-label={fileforge?"Copie vérifiée depuis FileForge":"Copie vérifiée depuis Transferts"} className="flex flex-col gap-gutter-lg">
    <article className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}><div className="flex items-start gap-gutter-md"><ShieldCheck className="w-8 h-8 text-accent shrink-0"/><div><h2 className="font-headline text-headline-md">{fileforge?"FileForge — copie vérifiée":"Copie sécurisée V0.4"}</h2><p className={muted+" text-body-md"}>Un fichier ordinaire à la fois, entre dossiers NTFS locaux sur Windows. Sélection puis confirmation dans les fenêtres natives. L’original est toujours conservé ; aucune substitution d’un fichier existant. Les ACL, flux secondaires et métadonnées étendues ne sont pas copiés.</p>{fileforge&&<p className={muted+" text-body-sm"}>Choisissez à nouveau le fichier source puis le dossier cible dans les dialogues natifs. La racine, la ligne affichée et les résultats de recherche ne donnent aucun droit de copie. Même tâche, progression et journal que dans Transferts ; aucun déplacement, renommage ou suppression.</p>}</div></div>
    <div className="flex flex-wrap gap-gutter-sm"><button type="button" className={button} disabled={!available||busy||active||cancelling||directoryBusy||syncBusy||blocked||transfer.queue.busy||transfer.queue.active} onClick={()=>void choose()}><FolderSync className="w-4 h-4"/>{fileforge?"Copier un fichier (sélection native)":"Choisir un fichier et sa destination"}</button>{!fileforge&&distinctAvailable&&<button type="button" className={secondary} disabled={busy||active||cancelling||directoryBusy||syncBusy||blocked||transfer.queue.busy||transfer.queue.active} onClick={()=>void choose(true)}>Conserver une copie distincte</button>}{active&&<button type="button" className={secondary} disabled={cancelling||!canCancel||job?.phase==="publishing"} onClick={()=>void cancel()}>{cancelling?"Annulation…":"Annuler la copie"}</button>}<button type="button" className={secondary} disabled={busy||cancelling} onClick={refresh}>Actualiser le transfert</button>{fileforge&&<a href="#/transfert" className={secondary}>Suivre dans Transferts</a>}<a href="#/historique" className={secondary}>Journal des transferts</a></div>
    <NativeTransferPauseControls transfer={transfer}/>
    {busy&&<p role="status" className="flex gap-gutter-sm"><Loader2 className="w-4 h-4 animate-spin"/>Sélection ou confirmation native…</p>}
    {active&&job?.phase!=="paused"&&<p role="status" className={muted}>Lecture, écriture et vérification. La progression à 100 % ne signifie pas encore que la publication est terminée.</p>}
    {notice&&<p role="status" className={muted}>{notice}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error">{showLiteral(error)}</p>}</article>
    <NativeCopyQueue queue={transfer.queue} blocked={busy||cancelling||directoryBusy||syncBusy||blocked} sharedActive={active}/>
    {job&&<>{unconfirmedAttempt&&<p className={muted+" text-body-sm"}>Dernière tâche enregistrée ; aucune nouvelle copie confirmée.</p>}<TransferDetails job={job}/></>}
  </section>;
}
export function NativeTransfer({api,transfer}:{api:NativeApi|null;transfer:NativeTransferState}) {
  return <section aria-label="Transfert natif" className="flex flex-col gap-gutter-lg">
    <NativeTransferCopyPanel transfer={transfer} origin="transfer"/>
    <NativeDirectoryComparison api={directoryComparisonApiFor(api)} disabled={transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy||transfer.queue.busy||transfer.queue.active} onBusyChange={transfer.comparisonBusy}/>
    <NativeSyncForgePreview api={localSyncPreviewApiFor(api)} disabled={transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy||transfer.queue.busy||transfer.queue.active} onBusyChange={transfer.previewBusy}/>
  </section>;
}
export function NativeTransferHistory({api}:{api:NativeApi|null}) {
  const [rows,setRows]=useState<TransferRecord[]|null>(null),[error,setError]=useState(""),[retry,setRetry]=useState(0);
  useEffect(()=>{if(!api?.transferHistory)return;let stopped=false;setError("");api.transferHistory().then(value=>{if(!stopped)setRows(value);}).catch(e=>{if(!stopped)setError(errorText(e));});return()=>{stopped=true;};},[api,retry]);
  return <section aria-label="Journal natif des transferts" className="flex flex-col gap-gutter-lg"><article className={surface+" p-gutter-lg flex justify-between items-center gap-gutter-md"}><div><h2 className="font-headline text-headline-md">Journal local</h2><p className={muted+" text-body-sm"}>100 opérations récentes. Un état non terminal après une interruption doit être contrôlé manuellement ; aucune reprise automatique.</p></div><button type="button" className={button} onClick={()=>setRetry(v=>v+1)}><RefreshCw className="w-4 h-4"/>Actualiser</button></article>{error&&<p role="alert">{error}</p>}{rows?.length===0&&<p className={muted}>Aucun transfert enregistré.</p>}{rows?.map(job=><TransferDetails key={job.id} job={job}/>)}</section>;
}
