import {NativeTransferPauseControls} from "./NativeTransferPauseControls";
import {useContext,useEffect,useRef,useState} from "react";
import {ShieldCheck,Copy,Clock,Undo2} from "lucide-react";
import {TransferResolutionContext} from "./transferResolutionContext";
import type {ConflictReport} from "./localSyncConflictApi";
import {canPreserve,emptyDecision,terminalReceipt,distinctProofs,MAX_ATTEMPTS,type RowDecision,type CopyReceipt,type HumanChoice} from "./conflictResolution";
import {bytes} from "./nativeApi";

const secondary="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const primary="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
export const choiceLabels:Record<HumanChoice,string>={undecided:"À examiner",deferred:"Reporté",preserve:"Conservation assistée",acknowledged:"Conservation contrôlée (session)",cancelled:"Choix annulé"};
const receiptLabels:Record<CopyReceipt["status"],string>={published:"Copie vérifiée et publiée",verified_unpublished:"Vérifiée, publication refusée",interrupted:"Interrompue",failed:"Échec ou résultat incertain",unconfirmed:"Publication non confirmée",cancelled:"Sélection ou confirmation annulée",blocked:"Copie bloquée",refused:"Copie refusée"};
export type ResolutionState=ReturnType<typeof useConflictResolution>;

/** Decisions are intentionally held only in this report session. We never
 * turn an observed relative path into a native operation or persist it. */
export function useConflictResolution(report:ConflictReport){
  const transfer=useContext(TransferResolutionContext);
  const [selected,setSelected]=useState<number|null>(null);
  const [decisions,setDecisions]=useState<Record<number,RowDecision>>({});
  const [requesting,setRequesting]=useState(false);
  const [pending,setPending]=useState<{row:number;id:number}|null>(null);
  const lock=useRef(false),alive=useRef(false);
  const used=useRef(new Set<number>());
  const pendingRef=useRef<{row:number;id:number}|null>(null);
  const transferBlocked=!!(transfer&&(transfer.busy||transfer.active||transfer.cancelling||transfer.directoryBusy||transfer.syncBusy));
  const working=requesting||pending!==null;
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  const update=(row:number,fn:(d:RowDecision)=>RowDecision)=>setDecisions(old=>({...old,[row]:fn(old[row]??emptyDecision())}));
  const append=(row:number,receipt:CopyReceipt)=>update(row,d=>({...d,checked:false,receipts:[...d.receipts,receipt].slice(0,MAX_ATTEMPTS)}));
  useEffect(()=>{
    const current=pendingRef.current;
    if(!current||!transfer?.job)return;
    const job=transfer.job;
    if(job.id>current.id){
      pendingRef.current=null;setPending(null);
      append(current.row,{id:current.id,status:"unconfirmed",bytes:null,digest:null});
      return;
    }
    const receipt=terminalReceipt(job,current.id);
    if(receipt){pendingRef.current=null;setPending(null);append(current.row,receipt);}
  },[transfer?.job,pending?.id]);
  const select=(index:number)=>{if(!working&&index>=0&&index<report.preview.length)setSelected(index);};
  const choose=(row:number,choice:HumanChoice)=>{
    if(working||row!==selected||!report.preview[row])return;
    if(choice==="preserve"&&!canPreserve(report.preview[row]))return;
    update(row,d=>{
      if(choice==="acknowledged"&&(d.choice!=="preserve"||!d.checked||distinctProofs(d.receipts)<2))return d;
      return {...d,choice,checked:choice==="acknowledged"?d.checked:false};
    });
  };
  const setChecked=(row:number,checked:boolean)=>{
    if(!working&&row===selected)update(row,d=>({...d,checked:d.choice==="preserve"&&distinctProofs(d.receipts)>=2&&checked}));
  };
  const copy=async(row:number)=>{
    const choice=decisions[row]??emptyDecision();
    if(!transfer?.distinctAvailable||transferBlocked||working||lock.current||row!==selected||!report.preview[row]||choice.choice!=="preserve"||!canPreserve(report.preview[row])||choice.receipts.length>=MAX_ATTEMPTS||distinctProofs(choice.receipts)>=2)return;
    lock.current=true;setRequesting(true);
    try{
      // Only a new native file picker, native target picker and native
      // confirmation. No observation ID, path or fill-in name passed.
      const result=await transfer.choose(true);
      if(!alive.current)return;
      if(result.kind==="started"){
        if(used.current.has(result.id)){
          append(row,{id:result.id,status:"unconfirmed",bytes:null,digest:null});
        }else{
          used.current.add(result.id);const active={row,id:result.id};
          pendingRef.current=active;setPending(active);
        }
      }else append(row,{id:null,status:result.kind,bytes:null,digest:null});
    }catch{
      if(alive.current)append(row,{id:null,status:"unconfirmed",bytes:null,digest:null});
    }finally{lock.current=false;if(alive.current)setRequesting(false);}
  };
  return {transfer,selected,decisions,working,transferBlocked,requesting,pending,select,choose,setChecked,copy};
}
export function NativeSyncResolution({report,state,blocked}:{report:ConflictReport;state:ResolutionState;blocked:boolean}){
  const {selected,decisions,transfer,working,transferBlocked,requesting,pending}=state;
  const heading=useRef<HTMLHeadingElement>(null);
  useEffect(()=>{if(selected!==null)heading.current?.focus();},[selected]);
  if(selected===null)return <p className={muted}>Sélectionnez un écart à examiner. Aucun choix n’est appliqué automatiquement.</p>;
  const row=report.preview[selected];if(!row)return null;
  const d=decisions[selected]??emptyDecision(),eligible=canPreserve(row),verified=distinctProofs(d.receipts);
  const validCopies=d.receipts.filter(r=>r.status==="published"&&r.digest!==null).length;
  const currentPending=pending?.row===selected;
  const unavailable=!transfer?.distinctAvailable;
  const disabled=working||blocked||transferBlocked;
  return <section id="sync-conflict-resolution" aria-labelledby="sync-conflict-resolution-title" className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low p-gutter-md flex flex-col gap-gutter-md">
    <header><h4 id="sync-conflict-resolution-title" tabIndex={-1} ref={heading} className="font-headline text-title-md focus:outline-none">Examiner l’écart {selected+1}</h4>
    <p className={muted}>Base commune : {row.base_revision??"Non prouvée"} • Choix actuel : {choiceLabels[d.choice]}. Décision locale de cette session ; aucune modification de l’index.</p></header>
    <fieldset className="flex flex-col gap-gutter-sm"><legend className="font-title">Choix humain</legend>
      <div className="flex flex-wrap gap-gutter-sm">
        <button type="button" className={primary} disabled={disabled||!eligible||unavailable} aria-pressed={d.choice==="preserve"||d.choice==="acknowledged"} onClick={()=>state.choose(selected,"preserve")}><Copy className="w-4 h-4" aria-hidden="true"/>Conserver deux versions séparément</button>
        <button type="button" className={secondary} disabled={disabled} aria-pressed={d.choice==="deferred"} onClick={()=>state.choose(selected,"deferred")}><Clock className="w-4 h-4" aria-hidden="true"/>Reporter la décision</button>
        <button type="button" className={secondary} disabled={disabled} onClick={()=>state.choose(selected,"cancelled")}><Undo2 className="w-4 h-4" aria-hidden="true"/>Annuler le choix</button>
      </div>
      {!eligible&&<p className={muted}>La présence de deux fichiers et une base commune ne sont pas prouvées pour cet écart. Reportez ou annulez ; aucune résolution de ce type n’est proposée.</p>}
      {eligible&&unavailable&&<p className={muted}>Assistant de copie distincte indisponible sur cette installation. Reportez ou annulez.</p>}
      {d.choice==="deferred"&&<p role="status">Décision reportée, sans opération. Réanalysez après vos vérifications.</p>}
      {d.choice==="cancelled"&&<p role="status">Choix annulé. Les copies éventuellement déjà publiées ne sont pas annulées ni effacées.</p>}
    </fieldset>
    {(d.choice==="preserve"||d.choice==="acknowledged")&&<div className="flex flex-col gap-gutter-sm">
      <p>Choisissez à nouveau chaque fichier ordinaire dans les fenêtres natives et confirmez séparément le dossier cible et le nom de copie proposé. Le résultat de l’analyse n’est jamais transmis à l’assistant.</p>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm">
        <div className="border rounded-md p-gutter-sm"><p className="font-title">1. Première version distincte</p><p className={muted}>{verified>=1?"Un contenu a été publié et vérifié.":"Aucune copie distincte vérifiée pour cet écart."}</p></div>
        <div className="border rounded-md p-gutter-sm"><p className="font-title">2. Seconde version distincte</p><p className={muted}>{verified>=2?"Deux contenus différents ont été publiés.":"Sélection et confirmation indépendantes requises."}</p></div>
      </div>
      {verified<2&&<button type="button" className={primary+" self-start"} disabled={disabled||unavailable||d.receipts.length>=MAX_ATTEMPTS||d.choice!=="preserve"} onClick={()=>void state.copy(selected)}>{verified===0?"Choisir la première copie distincte":"Choisir une autre version distincte"}</button>}
      {requesting&&<p role="status">Sélection et confirmation natives en cours…</p>}
      {currentPending&&<div role="status"><p>Tâche #{pending!.id} : résultat de publication en attente.</p>
        <div className="flex flex-wrap gap-gutter-sm"><button type="button" className={secondary} disabled={!!(transfer?.busy||transfer?.cancelling)} onClick={()=>transfer?.refresh()}>Actualiser la preuve</button>
        {transfer?.active&&transfer.canCancel&&<button type="button" className={secondary} disabled={transfer.cancelling||transfer.job?.phase==="publishing"} onClick={()=>void transfer.cancel()}>Demander l’annulation de la copie</button>}</div>
        {transfer&&pending&&<NativeTransferPauseControls transfer={transfer} expectedId={pending.id}/>}
        {transfer?.error&&<p role="alert">Suivi indisponible ; aucune publication supplémentaire n’est confirmée. Actualisez ou consultez le journal.</p>}</div>}
      {validCopies>verified&&<p role="status">Des copies publiées ont des contenus identiques. Elles ne constituent pas deux contenus distincts.</p>}
      {d.receipts.length>=MAX_ATTEMPTS&&verified<2&&<p role="status">Limite de suivi de cette décision atteinte ; reportez-la ou relancez une analyse explicite.</p>}
      {verified>=2&&<div className="rounded border border-accent p-gutter-sm"><p><ShieldCheck className="w-4 h-4 inline" aria-hidden="true"/> Deux contenus différents copiés et vérifiés. Cela ne prouve pas qu’ils correspondent aux deux versions du rapport.</p>
        {d.choice==="preserve"&&<><label className="flex gap-gutter-sm items-start"><input type="checkbox" checked={d.checked} disabled={disabled} onChange={event=>state.setChecked(selected,event.currentTarget.checked)}/> J’ai personnellement contrôlé la correspondance des deux copies aux versions à conserver.</label>
        <button type="button" className={primary} disabled={disabled||!d.checked} onClick={()=>state.choose(selected,"acknowledged")}>Noter la conservation contrôlée</button></>}
        {d.choice==="acknowledged"&&<p role="status">Conservation contrôlée par vous, pour cette session seulement. Aucun conflit n’a été résolu ou marqué comme synchronisé automatiquement.</p>}
      </div>}
    </div>}
    {d.receipts.length>0&&<section aria-label="Preuves des copies de cette décision"><h5 className="font-title">Historique des tentatives (cette session)</h5><ul className="space-y-gutter-xs">
      {d.receipts.map((receipt,index)=><li className="flex flex-wrap gap-gutter-sm items-center" key={index}><span className="font-mono">{receipt.id===null?"Sans tâche":`#${receipt.id}`}</span><span>{receiptLabels[receipt.status]}</span>{receipt.bytes!==null&&<span>{bytes(receipt.bytes)}</span>}{receipt.status==="published"&&receipt.digest&&<span>SHA-256 vérifié</span>}</li>)}</ul>
      <a href={working?undefined:"#/historique"} aria-disabled={working} className="text-accent underline">Ouvrir le journal commun des transferts</a>
      <p className={muted}>Les preuves ci-dessus n’affichent aucun chemin absolu ni empreinte brute. La consultation du journal est distincte. Quitter cette vue efface les choix locaux de la session, jamais les copies.</p>
    </section>}
  </section>;
}
