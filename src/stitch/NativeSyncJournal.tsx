import {useEffect,useRef,useState} from "react";
import type {LocalSyncPreviewApi} from "./localSyncPreviewApi";
import type {ReportRow,ReportStatus} from "./reportsApi";
import {NativeSyncBackup} from "./NativeSyncBackup";
import {bytes} from "./nativeApi";
const states=["planned","copying","verified","published","interrupted","failed","verified_unpublished"];
const statusLabels:Record<ReportStatus,string>={
  planned:"Planifiée",copying:"Copie en cours",verified:"Vérifiée, publication non confirmée",
  published:"Publiée",interrupted:"Interrompue",failed:"Échec ou résultat incertain",
  verified_unpublished:"Vérifiée, publication refusée"
};
export function checkedSyncJournal(value:unknown):ReportRow[]{
  if(!Array.isArray(value)||value.length>100)throw Error("Journal SyncForge invalide.");
  let last=Infinity;
  return value.map((r)=>{
    if(!r||!Number.isSafeInteger(r.id)||r.id<=0||r.id>=last||!Number.isSafeInteger(r.total_bytes)||r.total_bytes<0||!Number.isSafeInteger(r.copied_bytes)||r.copied_bytes<0||r.copied_bytes>r.total_bytes||!states.includes(r.status)||!Number.isSafeInteger(r.updated_at)||r.updated_at<0||typeof r.restore_candidate!=="boolean"||(r.restore_candidate&&(r.status!=="published"||r.copied_bytes!==r.total_bytes||r.total_bytes>1024**3)))throw Error("Journal SyncForge invalide.");
    last=r.id;
    return {id:r.id,total_bytes:r.total_bytes,copied_bytes:r.copied_bytes,status:r.status,updated_at:r.updated_at,restore_candidate:r.restore_candidate};
  });
}
export function NativeSyncJournal({api,disabled,onBusyChange}:{api:LocalSyncPreviewApi;disabled:boolean;onBusyChange:(value:boolean)=>void}){
  const [rows,setRows]=useState<ReportRow[]|null>(null),[busy,setBusy]=useState(false),[message,setMessage]=useState(""),[error,setError]=useState("");
  const alive=useRef(false),lock=useRef(false);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  const run=async(format?:"json"|"csv")=>{
    if(disabled||lock.current||!api.listSyncJournal||!api.exportSyncJournal)return;
    lock.current=true;setBusy(true);onBusyChange(true);setError("");setMessage("");
    try {
      if(!format){setRows(null);const items=checkedSyncJournal(await api.listSyncJournal());if(alive.current)setRows(items);}
      else{const name=await api.exportSyncJournal(format);if(alive.current){if(name===null)setMessage("Export annulé.");else if(/^syncforge-journal-[1-9][0-9]*\.(json|csv)$/.test(name)&&name.endsWith("."+format))setMessage("Export vérifié : "+name);else throw Error("Export non confirmé.");}}
    }catch{if(alive.current)setError("Journal ou export indisponible ; vérifiez la sélection et les collisions.");}
    finally{lock.current=false;onBusyChange(false);if(alive.current)setBusy(false);}
  };
  const button="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
  return <section aria-label="Journal SyncForge" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
    <h3 className="font-title">Journal des copies distinctes SyncForge</h3>
    <NativeSyncBackup api={api} rows={rows??[]} disabled={disabled||busy} onBusyChange={onBusyChange}/>
    <p>100 opérations identifiées au maximum, hors anciens transferts non attribués. Aucune preuve de synchronisation complète. Les chemins, noms de fichiers, empreintes et erreurs brutes sont exclus de l’export.</p>
    <div className="flex flex-wrap gap-gutter-sm">
      <button type="button" className={button} disabled={disabled||busy} onClick={()=>void run()}>Consulter le journal SyncForge</button>
      {(["json","csv"] as const).map(f=><button key={f} type="button" className={button} disabled={disabled||busy||!rows?.length} onClick={()=>void run(f)}>Exporter le journal {f.toUpperCase()}</button>)}
    </div>
    {rows&&<p role="status">{rows.length} opérations identifiées. L’export relit l’état actuel après sélection native, puis demande confirmation.</p>}
    {!!rows?.length&&<div className="overflow-auto"><table className="w-full text-body-sm"><thead><tr><th scope="col">Opération</th><th scope="col">Statut</th><th scope="col">Octets copiés / total</th></tr></thead><tbody>{rows.map(r=><tr key={r.id}><td>#{r.id}</td><td>{statusLabels[r.status]}</td><td>{bytes(r.copied_bytes)} / {bytes(r.total_bytes)}</td></tr>)}</tbody></table></div>}
    {busy&&<p role="status">Attente du journal ou de la confirmation native…</p>}{message&&<p role="status">{message}</p>}{error&&<p role="alert">{error}</p>}
  </section>;
}
