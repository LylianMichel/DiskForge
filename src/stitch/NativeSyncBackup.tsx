import {NativeTransferPauseControls} from "./NativeTransferPauseControls";
import {useContext,useEffect,useRef,useState} from "react";
import {ShieldCheck} from "lucide-react";
import {TransferResolutionContext} from "./transferResolutionContext";
import {terminalReceipt} from "./conflictResolution";
import type {LocalSyncPreviewApi} from "./localSyncPreviewApi";
import type {ReportRow} from "./reportsApi";
import {bytes,type BackupQuotaMiB} from "./nativeApi";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
export function NativeSyncBackup({api,rows,disabled,onBusyChange}:{api:LocalSyncPreviewApi;rows:ReportRow[];disabled:boolean;onBusyChange:(value:boolean)=>void}){
 const transfer=useContext(TransferResolutionContext);
 const [pending,setPending]=useState<number|null>(null),[busy,setBusy]=useState(false),[message,setMessage]=useState(""),[error,setError]=useState("");
 const [selected,setSelected]=useState<number|null>(null);
 const [quota,setQuota]=useState<BackupQuotaMiB>(1024);
 const lock=useRef(false),alive=useRef(false),current=useRef<{id:number;quota:BackupQuotaMiB}|null>(null);
 const blocked=disabled||busy||!!(transfer&&(transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy));
 const eligible=rows.filter(r=>r.restore_candidate&&r.status==="published"&&r.total_bytes===r.copied_bytes&&r.total_bytes<=1024**3);
 const selectedRow=eligible.find(r=>r.id===selected);
 useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
 useEffect(()=>{
  if(current.current===null||!transfer?.job)return;
  const job=transfer.job,{id,quota:confirmedQuota}=current.current;
  if(job.id>id){current.current=null;setPending(null);setError("Résultat de sauvegarde non confirmé ; consultez le journal.");return;}
  const receipt=terminalReceipt(job,id);
  if(!receipt)return;
  current.current=null;setPending(null);
  if(receipt.status==="published"&&receipt.digest&&job.origin==="sync_forge_distinct"&&job.partial_name===null&&job.error===null&&job.total_bytes<=confirmedQuota*1024**2)
    setMessage("Copie de sauvegarde mono-fichier vérifiée et publiée #"+id+" ; consultez le journal pour récupérer.");
  else if(job.error==="Préflight sauvegarde refusé : capacité ou sélection modifiée.")setError("Préflight refusé : capacité ou dossier changé avant écriture ; aucune nouvelle copie.");
  else if(receipt.status==="interrupted")setError("Sauvegarde interrompue ; un partiel peut subsister, aucune restauration proposée.");
  else if(receipt.status==="verified_unpublished")setError("Publication refusée après vérification : collision ou destination indisponible. Consultez le journal ; aucun écrasement.");
  else setError("Sauvegarde non confirmée ou interrompue ; aucun fichier ne doit être considéré restaurable.");
 },[transfer?.job,pending]);
 const backup=async()=>{
  if(blocked||lock.current||pending!==null||!transfer?.backupAvailable)return;
  lock.current=true;setBusy(true);setError("");setMessage("");
  try{
   const result=await transfer.chooseBackup(quota);if(!alive.current)return;
   if(result.kind==="started"){current.current={id:result.id,quota};setPending(result.id);}
   else if(result.kind==="cancelled")setMessage("Sauvegarde annulée avant publication.");
   else setError(result.reason==="quota"?"Quota logique dépassé : choisissez un fichier plus petit ou un quota autorisé supérieur. Aucun fichier écrit.":result.reason==="capacity"?"Espace disponible insuffisant, marge de sécurité incluse. Aucun fichier écrit.":result.reason==="destination"?"Destination indisponible ou collision ; aucun remplacement.":"Nouvelle sauvegarde non confirmée.");
  }catch{if(alive.current)setError("Nouvelle sauvegarde non confirmée.");}
  finally{lock.current=false;if(alive.current)setBusy(false);}
 };
 const restore=async()=>{
  if(blocked||lock.current||pending!==null||!api.restoreSyncBackup||!selectedRow)return;
  lock.current=true;setBusy(true);onBusyChange(true);setError("");setMessage("");
  try{
   // Only the historical job ID; the native owner validates provenance and
   // independently selects both file and empty destination, then confirms.
   const r=await api.restoreSyncBackup(selectedRow.id);
   if(!alive.current)return;
   if(r===null)setMessage("Récupération annulée.");
   else if(Number.isSafeInteger(r.id)&&r.id>selectedRow.id&&r.status==="published"&&r.restore_candidate===true&&r.total_bytes===selectedRow.total_bytes&&r.copied_bytes===r.total_bytes)
    setMessage("Nouvelle copie de récupération vérifiée #"+r.id+". La sauvegarde reste intacte ; journal commun mis à jour.");
   else setError("Publication de récupération non confirmée ; vérifiez le journal commun.");
  }catch{if(alive.current)setError("Récupération refusée ou interrompue : preuve, sélection ou dossier cible non valides.");}
  finally{lock.current=false;onBusyChange(false);if(alive.current)setBusy(false);}
 };
 if(!transfer?.backupAvailable&&!api.restoreSyncBackup)return null;
 return <section aria-label="Sauvegarde et récupération SyncForge" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
  <h4 className="font-title"><ShieldCheck className="w-5 h-5 inline text-accent"/> Sauvegarde et récupération mono-fichier</h4>
  <p>Un fichier à la fois, au maximum 1 Gio. Une copie distincte vérifiée est créée sans écrasement. Pour récupérer, consultez le journal puis sélectionnez à nouveau la copie et un dossier vide ; aucun retour automatique à l’emplacement d’origine. Ce n’est pas une sauvegarde complète de dossier.</p>
  {transfer?.backupAvailable&&<div className="flex flex-wrap gap-gutter-sm items-center"><label>Quota par copie <select className="syncforge-select" aria-label="Quota par copie" value={quota} disabled={blocked||pending!==null} onChange={e=>{const n=Number(e.target.value);if(n===64||n===256||n===1024)setQuota(n);}}>{([64,256,1024] as const).map(n=><option key={n} value={n}>{n} Mio</option>)}</select></label><button type="button" className={secondary+" self-start"} disabled={blocked||pending!==null} onClick={()=>void backup()}>Sauvegarder un fichier (sélection native)</button><p className="text-body-sm">Budget logique du fichier sélectionné, non cumulatif ; capacité contrôlée avec 64 Kio de marge. Ce n’est ni une réservation de disque ni un quota permanent du dossier.</p></div>}
  {pending!==null&&<div role="status">Suivi de la copie #{pending}. {transfer?.job?.id===pending&&transfer.active&&transfer.canCancel&&<button type="button" className={secondary} disabled={transfer.cancelling||transfer.job?.phase==="publishing"} onClick={()=>void transfer.cancel()}>Annuler cette sauvegarde</button>}<button type="button" className={secondary} disabled={transfer?.busy||transfer?.cancelling} onClick={()=>transfer?.refresh()}>Actualiser la preuve de sauvegarde</button></div>}
  {pending!==null&&transfer&&<NativeTransferPauseControls transfer={transfer} expectedId={pending}/>}
  {api.restoreSyncBackup&&<div className="flex flex-wrap gap-gutter-sm items-center"><label>Copie publiée admissible <select className="syncforge-select" aria-label="Copie publiée admissible" value={selectedRow?.id??""} disabled={blocked||pending!==null} onChange={e=>setSelected(e.target.value?Number(e.target.value):null)}><option value="">Choisir après consultation du journal</option>{eligible.map(r=><option key={r.id} value={r.id}>#{r.id} — {bytes(r.total_bytes)}</option>)}</select></label><button type="button" className={secondary} disabled={blocked||pending!==null||!selectedRow} onClick={()=>void restore()}>Récupérer dans un nouveau dossier</button></div>}
  {busy&&<p role="status">Sélection et confirmation natives… Après confirmation de récupération, attendre la publication ou le refus.</p>}{message&&<p role="status">{message}</p>}{error&&<p role="alert">{error}</p>}
 </section>;
}
