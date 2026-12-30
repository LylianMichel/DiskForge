import {useEffect,useRef,useState} from "react";
import {checkLayout,type FileForgeLayout,type FileForgeLayoutApi} from "./fileForgeSessionApi";

import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {fileForgeWorkflowText,type FileForgeWorkflowMessage} from "./fileForgeWorkflowLocale";

const button="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container p-gutter-md flex flex-col gap-gutter-xs";
function useMounted(){
  const mounted=useRef(false);
  useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;};},[]);
  return mounted;
}

/** Explicit, root-closed restore. Loading the document only prepares UI
 * metadata and does not call a catalogue, choose a root or restore a path. */
export function FileForgeLayoutLoad({api,blocked,onRestore,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;api:FileForgeLayoutApi;blocked:boolean;onRestore:(layout:FileForgeLayout)=>Promise<boolean>}){
  const t=(message:FileForgeWorkflowMessage)=>fileForgeWorkflowText(locale,message);
  const [pending,setPending]=useState<FileForgeLayout|null>(null);
  const [busy,setBusy]=useState(false);
  const [message,setMessage]=useState<FileForgeWorkflowMessage|"">("");
  const [error,setError]=useState<FileForgeWorkflowMessage|"">("");
  const lock=useRef(false),mounted=useMounted();
  async function perform(action:"load"|"clear"|"restore"){
    if(blocked||lock.current)return;
    lock.current=true;setBusy(true);setError("");setMessage("");
    try{
      if(action==="load"){
        setPending(null);
        const saved=await api.load();
        if(!mounted.current)return;
        if(saved===null){setMessage("Aucune disposition enregistrée.");return;}
        const layout=checkLayout(saved);
        setPending(layout);
        setMessage("Disposition prête. Les données du disque restent inaccessibles.");
      }else if(action==="clear"){
        await api.clear();
        if(!mounted.current)return;
        setPending(null);setMessage("Disposition enregistrée effacée.");
      }else if(pending){
        const accepted=await onRestore(checkLayout(pending));
        if(!mounted.current)return;
        if(accepted){setPending(null);setMessage("Disposition appliquée.");}
        else setMessage("Aucune nouvelle racine sélectionnée. La disposition reste prête.");
      }
    }catch{
      if(mounted.current){setError("Disposition indisponible ou invalide. Aucun accès au disque n’a été accordé.");setPending(null);}
    }finally{
      lock.current=false;
      if(mounted.current)setBusy(false);
    }
  }
  return <section aria-label={t("Reprendre la disposition FileForge")} className={surface}>
    <h3 className="font-headline text-title-md">{t("Disposition enregistrée")}</h3>
    <p className={muted+" text-body-sm"}>{t("Préférences d’affichage locales uniquement. Les noms, chemins, dossiers récents, favoris et autorisations ne sont pas conservés.")}</p>
    <div className="flex flex-wrap gap-gutter-xs">
      <button type="button" className={button} disabled={blocked||busy} onClick={()=>void perform("load")}>{t("Charger la disposition")}</button>
      <button type="button" className={button} disabled={blocked||busy} onClick={()=>void perform("clear")}>{t("Effacer la disposition enregistrée")}</button>
      {pending&&<button type="button" className={button} disabled={blocked||busy} onClick={()=>void perform("restore")}>{t("Choisir une racine et appliquer la disposition")}</button>}
    </div>
    {busy&&<p role="status">{t("Traitement de la disposition…")}</p>}
    {pending&&<p>{pending.tabs.length}{t(" onglet(s), ")}{t(pending.right_mode===null?"panneau simple":"double panneau")}{t(". Une sélection native est obligatoire ; tous les onglets repartiront de cette racine.")}</p>}
    {message&&<p role="status">{t(message)}</p>}
    {error&&<p role="alert">{t(error)}</p>}
  </section>;
}

/** Snapshot only the structural state supplied by the workspace on click.
 * Never writes during mounting, navigation, mode changes, or shutdown. */
export function FileForgeLayoutSave({api,layout,blocked=false,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;api:FileForgeLayoutApi;layout:FileForgeLayout;blocked?:boolean}){
  const t=(message:FileForgeWorkflowMessage)=>fileForgeWorkflowText(locale,message);
  const lock=useRef(false),mounted=useMounted();
  const [busy,setBusy]=useState(false);
  const [message,setMessage]=useState<FileForgeWorkflowMessage|"">("");
  const [error,setError]=useState<FileForgeWorkflowMessage|"">("");
  async function save(){
    if(blocked||lock.current)return;
    lock.current=true;setBusy(true);setError("");setMessage("");
    try{
      await api.save(checkLayout(layout));
      if(mounted.current)setMessage("Disposition enregistrée. Aucun chemin ni droit n’a été conservé.");
    }catch{
      if(mounted.current)setError("Enregistrement indisponible. Rechargez la disposition pour vérifier son état.");
    }finally{lock.current=false;if(mounted.current)setBusy(false);}
  }
  return <section aria-label={t("Enregistrer la disposition FileForge")} className={surface}>
    <div className="flex flex-wrap gap-gutter-xs items-center justify-between">
      <p className={muted+" text-body-sm"}>{t("Enregistrer les onglets, le mode d’affichage et les panneaux, sans chemins ni droits d’accès.")}</p>
      <button type="button" className={button} disabled={blocked||busy} onClick={()=>void save()}>{t("Enregistrer la disposition")}</button>
    </div>
    {busy&&<p role="status">{t("Enregistrement…")}</p>}
    {message&&<p role="status">{t(message)}</p>}
    {error&&<p role="alert">{t(error)}</p>}
  </section>;
}
