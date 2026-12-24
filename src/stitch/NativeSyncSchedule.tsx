import {useEffect,useRef,useState} from "react";
import {checkedScheduleReport,type LocalSyncPreviewApi} from "./localSyncPreviewApi";
export function NativeSyncSchedule({api,disabled,onBusyChange}:{api:LocalSyncPreviewApi;disabled:boolean;onBusyChange:(value:boolean)=>void}){
 const [delay,setDelay]=useState(15),[rate,setRate]=useState(4),[busy,setBusy]=useState(false),[paused,setPaused]=useState(false),[control,setControl]=useState(false),[cancel,setCancel]=useState(false),[message,setMessage]=useState(""),[error,setError]=useState("");
 const lock=useRef(false),alive=useRef(false),owner=useRef(api),controlLock=useRef(false);
 useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(lock.current)void owner.current.cancelLocalSyncPreview().catch(()=>{});};},[]);
 const start=async()=>{
  if(disabled||lock.current||!api.chooseAndScheduleLocalSync)return;
  lock.current=true;owner.current=api;setBusy(true);setPaused(false);setCancel(false);setError("");setMessage("");onBusyChange(true);
  try{
   const r=checkedScheduleReport(await api.chooseAndScheduleLocalSync(delay,rate));if(!alive.current)return;
   setMessage(!r?"Sélection ou confirmation annulée.":r.status==="observed"?"Observation enregistrée : révision "+r.revision!.revision+".":r.status==="expired_before_read"?"Fenêtre expirée avant toute lecture.":"Observation annulée; aucun nouvel enregistrement confirmé.");
  }catch{if(alive.current)setError("Observation indisponible : vérifiez les limites, le dossier et l’historique local.");}
  finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setPaused(false);setCancel(false);}}
 };
 const changePause=async()=>{if(!busy||controlLock.current||!api.setSyncSchedulePaused||cancel)return;controlLock.current=true;setControl(true);setError("");
  try{await api.setSyncSchedulePaused(!paused);if(alive.current&&lock.current)setPaused(!paused);}
  catch{if(alive.current&&lock.current)setError("Pause indisponible avant confirmation native ou après début de la lecture.");}
  finally{controlLock.current=false;if(alive.current)setControl(false);}
 };
 const stop=async()=>{if(!lock.current||cancel)return;setCancel(true);setError("");try{await owner.current.cancelLocalSyncPreview();}catch{if(alive.current&&lock.current){setCancel(false);setError("Arrêt non confirmé.");}}};
 const button="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
 return <section aria-label="Planification SyncForge" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
  <h3 className="font-title">Planifier une observation locale</h3>
  <p>Une seule observation, après confirmation native des deux dossiers. Aucun transfert, aucun démarrage automatique, aucune tâche persistante. L’attente expire après trois minutes même en pause. Pause uniquement avant lecture, ensuite annulation.</p>
  <div className="flex flex-wrap gap-gutter-md">
   <label>Délai actif <select className="syncforge-select" value={delay} disabled={busy||disabled} onChange={e=>setDelay(Number(e.target.value))}>{[15,30,60].map(n=><option key={n} value={n}>{n} s</option>)}</select></label>
   <label>Plafond lecture du contenu <select className="syncforge-select" value={rate} disabled={busy||disabled} onChange={e=>setRate(Number(e.target.value))}>{[1,4,16].map(n=><option key={n} value={n}>{n} Mio/s</option>)}</select></label>
   <button type="button" className={button} disabled={busy||disabled||control} onClick={()=>void start()}>Planifier et sélectionner</button>
   {busy&&<><button type="button" className={button} disabled={control||cancel} onClick={()=>void changePause()}>{paused?"Reprendre l’attente":"Mettre l’attente en pause"}</button><button type="button" className={button} disabled={cancel} onClick={()=>void stop()}>Annuler l’observation planifiée</button></>}
  </div>
  {busy&&<p role="status">{cancel?"Arrêt demandé…":paused?"Attente en pause.":"Confirmation native, attente puis observation…"}</p>}
  {message&&<p role="status">{message}</p>}{error&&<p role="alert">{error}</p>}
 </section>;
}
