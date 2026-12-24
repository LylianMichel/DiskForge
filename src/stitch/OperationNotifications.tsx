import {useEffect,useRef,useState} from "react";
import {Bell} from "lucide-react";
import type {ScanSnapshot,TransferRecord} from "./nativeApi";

type ScanObservation={id:number;status:ScanSnapshot["status"];complete:boolean;cached:boolean};
type CopyObservation={id:number;status:TransferRecord["status"];distinct:boolean;publicationProven:boolean};
export type OperationObservation={scan:ScanObservation|null;copy:CopyObservation|null;scanUnavailable:boolean;copyUnavailable:boolean};
type NativeObservationSource={report:ScanSnapshot|null;scanError:string;pollError:boolean;transfer:{job:TransferRecord|null;error:string;unconfirmedAttempt:boolean}};
const validId=(id:unknown):id is number=>typeof id==="number"&&Number.isSafeInteger(id)&&id>0;
const validBytes=(n:unknown):n is number=>typeof n==="number"&&Number.isSafeInteger(n)&&n>=0;

/** Minimise observed state before it enters the centre. Never copy paths,
 * hashes, error strings, journal rows, file names or other user data. */
export function projectOperations(state:NativeObservationSource):OperationObservation{
  const report=state.report,job=state.transfer.job;
  return {
    scan:report&&validId(report.scan_id)?{
      id:report.scan_id,status:report.status,complete:report.complete===true,cached:report.cached===true,
    }:null,
    copy:job&&validId(job.id)&&!state.transfer.unconfirmedAttempt?{
      id:job.id,status:job.status,distinct:job.origin==="sync_forge_distinct",
      publicationProven:job.status==="published"&&job.partial_name===null&&job.error===null&&typeof job.sha256==="string"&&/^[0-9a-f]{64}$/i.test(job.sha256)&&validBytes(job.total_bytes)&&validBytes(job.copied_bytes)&&job.total_bytes===job.copied_bytes,
    }:null,
    scanUnavailable:!!state.scanError||state.pollError,
    copyUnavailable:!!state.transfer.error,
  };
}
type Severity="success"|"warning"|"error"|"interrupted";
type Filter="all"|Severity;
type Notice={key:string;severity:Severity;title:string;description:string;route:"dashboard"|"transfert"};
const labels:Record<Severity,string>={success:"Succès",warning:"À vérifier",error:"Erreur",interrupted:"Interruption"};
const colors:Record<Severity,string>={
  success:"text-light-success dark:text-dark-success",
  warning:"text-light-warning dark:text-dark-warning",
  error:"text-light-error dark:text-dark-error",
  interrupted:"text-light-on-surface-variant dark:text-dark-on-surface-variant",
};
const filters:readonly [Filter,string][]=[["all","Toutes"],["success","Succès"],["warning","À vérifier"],["error","Erreurs"],["interrupted","Interrompues"]];
const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="rounded-md border border-light-outline-variant dark:border-dark-outline-variant px-gutter-xs py-gutter-xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high disabled:opacity-40";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const MAX_NOTICES=32,MAX_SEEN=256;

function terminalObservations(observation:OperationObservation):Notice[]{
  const notices:Notice[]=[];
  const scan=observation.scan;
  if(scan&&!scan.cached&&validId(scan.id)){
    const key="scan-"+scan.id+"-"+scan.status;
    if(scan.status==="completed")notices.push({key,severity:scan.complete?"success":"warning",title:scan.complete?"Analyse terminée":"Analyse partielle",description:scan.complete?"Résultat de l’analyse confirmé par le moteur.":"L’analyse s’est terminée avec un résultat incomplet ; certaines entrées peuvent manquer.",route:"dashboard"});
    else if(scan.status==="cancelled")notices.push({key,severity:"interrupted",title:"Analyse annulée",description:"L’annulation est signalée par le moteur ; les observations peuvent être incomplètes.",route:"dashboard"});
    else if(scan.status==="failed")notices.push({key,severity:"error",title:"Échec de l’analyse",description:"Le moteur signale un échec. Consultez le détail dans la vue d’analyse.",route:"dashboard"});
  }
  const copy=observation.copy;
  if(copy&&validId(copy.id)){
    // Distinct is used by multiple flows, including mono-file backups.
    // It does not prove that the user chose a backup rather than a copy.
    const name=copy.distinct?"Copie distincte":"Copie";
    const key="copy-"+copy.id+"-"+copy.status+(copy.status==="published"?(copy.publicationProven?"-confirmed":"-unconfirmed"):"");
    if(copy.status==="published")notices.push({key,severity:copy.publicationProven?"success":"warning",title:copy.publicationProven?name+" vérifiée et publiée":name+" : publication non confirmée",description:copy.publicationProven?"Le moteur indique une publication avec la preuve SHA-256 et les octets attendus.":"Les preuves de publication ou d’intégrité ne sont pas suffisantes pour annoncer un succès.",route:"transfert"});
    else if(copy.status==="interrupted")notices.push({key,severity:"interrupted",title:name+" interrompue",description:"Un état interrompu est observé ; aucune reprise automatique.",route:"transfert"});
    else if(copy.status==="failed")notices.push({key,severity:"error",title:name+" : échec ou résultat incertain",description:"Le moteur n’a pas confirmé le succès. Consultez la tâche dans Transferts.",route:"transfert"});
    else if(copy.status==="verified_unpublished")notices.push({key,severity:"warning",title:name+" vérifiée, publication refusée",description:"La vérification ne suffit pas à confirmer la publication.",route:"transfert"});
    // planned, copying and verified are not success states.
  }
  return notices;
}

export function OperationNotifications({native,expanded,onExpand,observation}:{native:boolean;expanded:boolean;onExpand:()=>void;observation:OperationObservation}){
  const [open,setOpen]=useState(false),[enabled,setEnabled]=useState(false);
  const [rows,setRows]=useState<Notice[]>([]),[filter,setFilter]=useState<Filter>("all"),[limited,setLimited]=useState(false);
  const seen=useRef(new Set<string>());
  const errors=useRef({scan:false,copy:false,sequence:0});
  const trigger=useRef<HTMLButtonElement>(null),heading=useRef<HTMLHeadingElement>(null);
  const focusHeading=useRef(false);
  const visible=open&&expanded;
  useEffect(()=>{
    if(visible&&focusHeading.current){heading.current?.focus();focusHeading.current=false;}
  },[visible]);
  useEffect(()=>{
    if(!native||!enabled)return;
    const incoming=terminalObservations(observation);
    if(observation.scanUnavailable&&!errors.current.scan)incoming.push({
      key:"observation-scan-"+(++errors.current.sequence),severity:"warning",
      title:"État de l’analyse non confirmé",description:"Une observation ou sélection a échoué. Aucun état de tâche n’est déduit de cette erreur.",route:"dashboard",
    });
    if(observation.copyUnavailable&&!errors.current.copy)incoming.push({
      key:"observation-copy-"+(++errors.current.sequence),severity:"warning",
      title:"État de la copie non confirmé",description:"Une observation ou sélection a échoué. Aucun résultat de copie n’est déduit de cette erreur.",route:"transfert",
    });
    errors.current.scan=observation.scanUnavailable;
    errors.current.copy=observation.copyUnavailable;
    const fresh:Notice[]=[];
    for(const n of incoming){
      if(seen.current.has(n.key))continue;
      if(seen.current.size>=MAX_SEEN){setLimited(true);continue;}
      seen.current.add(n.key);
      fresh.push(n);
    }
    if(fresh.length)setRows(current=>[...fresh.reverse(),...current].slice(0,MAX_NOTICES));
  },[native,enabled,observation]);
  const start=()=>{
    // Only future observed transitions are announced; opting in cannot cause a
    // fresh request and does not retroactively label an old snapshot as new.
    seen.current=new Set(terminalObservations(observation).map(n=>n.key));
    errors.current={scan:observation.scanUnavailable,copy:observation.copyUnavailable,sequence:0};
    setRows([]);setFilter("all");setLimited(false);setEnabled(true);heading.current?.focus();
  };
  const stop=()=>{setEnabled(false);setRows([]);seen.current.clear();setLimited(false);heading.current?.focus();};
  const close=()=>{setOpen(false);trigger.current?.focus();};
  const toggle=()=>{
    if(visible){close();return;}
    if(!expanded)onExpand();
    focusHeading.current=true;setOpen(true);
  };
  const filtered=filter==="all"?rows:rows.filter(n=>n.severity===filter);
  return <div className="min-w-0">
    <button ref={trigger} type="button" className={button+" w-full flex items-center justify-center gap-gutter-xs"} aria-label="Centre de notifications locales" aria-expanded={visible} aria-controls={visible?"operation-notification-panel":undefined} onClick={toggle}>
      <Bell className="w-4 h-4 shrink-0" aria-hidden="true"/><span hidden={!expanded}>Notifications <span aria-live={enabled?"polite":"off"}>({rows.length})</span></span>
    </button>
    {visible&&<section id="operation-notification-panel" aria-labelledby="operation-notification-heading" className={surface+" mt-gutter-xs p-gutter-sm flex flex-col gap-gutter-sm min-w-0"} onKeyDown={e=>{if(e.key==="Escape"){e.stopPropagation();close();}}}>
      <h2 id="operation-notification-heading" ref={heading} tabIndex={-1} className="font-title text-title-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent rounded">Notifications locales</h2>
      {!native?<p className={muted+" text-body-sm"}>Indisponible en démonstration ; aucune tâche simulée n’est annoncée.</p>:!enabled?<><p className={muted+" text-body-sm"}>Désactivé. Activez le suivi de cette session pour voir les prochains états réels observés, sans requête supplémentaire.</p><button className={button} type="button" aria-label="Activer les notifications locales" onClick={start}>Activer pour cette session</button></>:<>
        <p className={muted+" text-body-sm"}>États déjà reçus du moteur. Aucun chemin, export, notification système ou lecture supplémentaire. Copies distinctes et sauvegardes mono-fichier partagent les mêmes preuves de tâche.</p>
        <div role="group" aria-label="Filtrer les notifications" className="flex flex-wrap gap-gutter-xs">{filters.map(([id,label])=><button type="button" key={id} className={button+(filter===id?" bg-light-primary-container dark:bg-dark-primary-container":"")} aria-label={"Filtrer les notifications : "+label} aria-pressed={filter===id} onClick={()=>setFilter(id)}>{label}</button>)}</div>
        {filtered.length===0?<p className={muted+" text-body-sm"}>{rows.length?"Aucune notification dans cette catégorie.":"Aucune notification."}</p>:<ul className="max-h-80 overflow-y-auto flex flex-col gap-gutter-xs">{filtered.map(n=><li key={n.key} data-operation-notice={n.key} className={surface+" p-gutter-sm min-w-0"}>
          <p className={colors[n.severity]+" text-label-sm"}>{labels[n.severity]}</p><p className="font-label text-label-lg break-words">{n.title}</p><p className={muted+" text-body-sm break-words"}>{n.description}</p>
          <div className="flex flex-wrap gap-gutter-xs items-center justify-between mt-gutter-xs"><a className="text-accent underline text-label-sm" href={"#/"+n.route}>Voir la vue</a><button type="button" className={button} aria-label={"Masquer : "+n.title} onClick={()=>{setRows(current=>current.filter(row=>row.key!==n.key));heading.current?.focus();}}>Masquer</button></div>
        </li>)}</ul>}
        {limited&&<p className={muted+" text-body-sm"}>Limite de suivi de cette session atteinte. Désactivez puis réactivez pour une nouvelle session de notifications.</p>}
        <button type="button" className={button} aria-label="Effacer les notifications affichées" onClick={()=>{setRows([]);heading.current?.focus();}} disabled={rows.length===0}>Effacer l’affichage</button>
        <button type="button" className={button} aria-label="Désactiver les notifications locales" onClick={stop}>Désactiver</button>
      </>}
      <p className={muted+" text-label-sm"}>Masquer ou effacer ici ne modifie jamais le journal des opérations.</p>
    </section>}
  </div>;
}
