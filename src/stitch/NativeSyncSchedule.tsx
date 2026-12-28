import {useEffect,useRef,useState} from "react";
import {checkedScheduleReport,type LocalSyncPreviewApi} from "./localSyncPreviewApi";
export function NativeSyncSchedule({api,disabled,onBusyChange}:{api:LocalSyncPreviewApi;disabled:boolean;onBusyChange:(value:boolean)=>void}){
 const [delay,setDelay]=useState(15),[rate,setRate]=useState(4),[busy,setBusy]=useState(false),[paused,setPaused]=useState(false),[control,setControl]=useState(false),[cancel,setCancel]=useState(false),[message,setMessage]=useState(""),[error,setError]=useState("");
 const [settling,setSettling]=useState(false);
 const lock=useRef(false),alive=useRef(false),owner=useRef(api),finishing=useRef(false);
 const pauseAck=useRef<Promise<void>|null>(null),stopAck=useRef<Promise<void>|null>(null);
 useEffect(()=>{
  alive.current=true;
  return()=>{
   alive.current=false;
   if(lock.current&&!finishing.current&&!stopAck.current)void owner.current.cancelLocalSyncPreview().catch(()=>{});
  };
 },[]);
 const start=async()=>{
  if(disabled||lock.current||!api.chooseAndScheduleLocalSync)return;
  lock.current=true;owner.current=api;finishing.current=false;stopAck.current=null;
  setBusy(true);setPaused(false);setCancel(false);setError("");setMessage("");onBusyChange(true);
  try{
   const r=checkedScheduleReport(await api.chooseAndScheduleLocalSync(delay,rate));if(!alive.current)return;
   setMessage(!r?"Sélection ou confirmation annulée.":r.status==="observed"?"Observation enregistrée : révision "+r.revision!.revision+".":r.status==="expired_before_read"?"Fenêtre expirée avant toute lecture.":"Observation annulée; aucun nouvel enregistrement confirmé.");
  }catch{if(alive.current)setError("Observation indisponible : vérifiez les limites, le dossier et l’historique local.");}
  finally{
   // The native controls target the current observation, so drain them before
   // releasing the shared lock or allowing another control.
   finishing.current=true;
   if(pauseAck.current||stopAck.current){
    if(alive.current)setSettling(true);
    await Promise.all([pauseAck.current,stopAck.current]);
   }
   lock.current=false;onBusyChange(false);
   if(alive.current){setBusy(false);setPaused(false);setCancel(false);setSettling(false);}
  }
 };
 const changePause=()=>{
  const adapter=owner.current;
  const setPausedOnSchedule=adapter.setSyncSchedulePaused;
  if(!lock.current||finishing.current||pauseAck.current||stopAck.current||!setPausedOnSchedule)return;
  setControl(true);setError("");
  const nextPaused=!paused;
  pauseAck.current=Promise.resolve()
   .then(()=>setPausedOnSchedule.call(adapter,nextPaused))
   .then(()=>{
    if(alive.current&&!finishing.current)setPaused(nextPaused);
   },()=>{
    if(alive.current&&!finishing.current)setError("Pause indisponible avant confirmation native ou après début de la lecture.");
   }).finally(()=>{
    pauseAck.current=null;
    if(alive.current)setControl(false);
   });
 };
 const stop=()=>{
  if(!lock.current||finishing.current||stopAck.current)return;
  setCancel(true);setError("");
  stopAck.current=Promise.resolve().then(()=>owner.current.cancelLocalSyncPreview()).catch(()=>{
   stopAck.current=null;
   if(alive.current&&!finishing.current){setCancel(false);setError("Arrêt non confirmé.");}
  });
 };
 const button="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
 return <section aria-label="Planification SyncForge" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
  <h3 className="font-title">Planifier une observation locale</h3>
  <p>Une seule observation, après confirmation native des deux dossiers. Aucun transfert, aucun démarrage automatique, aucune tâche persistante. L’attente expire après trois minutes même en pause. Pause uniquement avant lecture, ensuite annulation.</p>
  <div className="flex flex-wrap gap-gutter-md">
   <label>Délai actif <select className="syncforge-select" value={delay} disabled={busy||disabled} onChange={e=>setDelay(Number(e.target.value))}>{[15,30,60].map(n=><option key={n} value={n}>{n} s</option>)}</select></label>
   <label>Plafond lecture du contenu <select className="syncforge-select" value={rate} disabled={busy||disabled} onChange={e=>setRate(Number(e.target.value))}>{[1,4,16].map(n=><option key={n} value={n}>{n} Mio/s</option>)}</select></label>
   <button type="button" className={button} disabled={busy||disabled||control} onClick={()=>void start()}>Planifier et sélectionner</button>
   {busy&&<><button type="button" className={button} disabled={control||cancel||settling} onClick={()=>void changePause()}>{paused?"Reprendre l’attente":"Mettre l’attente en pause"}</button><button type="button" className={button} disabled={cancel||settling} onClick={()=>void stop()}>Annuler l’observation planifiée</button></>}
  </div>
  {busy&&<p role="status">{settling?"Attente de la fin des commandes…":cancel?"Arrêt demandé…":paused?"Attente en pause.":"Confirmation native, attente puis observation…"}</p>}
  {message&&<p role="status">{message}</p>}{error&&<p role="alert">{error}</p>}
 </section>;
}
