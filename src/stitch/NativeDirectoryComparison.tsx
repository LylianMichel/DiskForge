import {useEffect,useRef,useState} from "react";
import {FolderCheck,Loader2} from "lucide-react";
import {bytes,errorText} from "./nativeApi";
import {checkedDirectoryComparisonReport,type DirectoryComparisonApi,type DirectoryComparisonReport} from "./directoryComparisonApi";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";

export function NativeDirectoryComparison({api,disabled,onBusyChange}:{api:DirectoryComparisonApi|null;disabled:boolean;onBusyChange:(value:boolean)=>void}) {
  const [busy,setBusy]=useState(false),[cancelling,setCancelling]=useState(false);
  const [report,setReport]=useState<DirectoryComparisonReport|null>(null),[error,setError]=useState(""),[message,setMessage]=useState("");
  const alive=useRef(false),lock=useRef(false),cancelRequested=useRef(false),currentApi=useRef(api);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(lock.current)void currentApi.current?.cancelDirectoryComparison().catch(()=>{});};},[]);
  const compare=async()=>{
    if(!api||disabled||lock.current)return;
    lock.current=true;cancelRequested.current=false;currentApi.current=api;setBusy(true);onBusyChange(true);setError("");setMessage("");setReport(null);setCancelling(false);
    try{
      const result=checkedDirectoryComparisonReport(await api.chooseDirectoryComparison());
      if(!alive.current)return;
      if(cancelRequested.current)setMessage("Annulation demandée. Aucun résultat positif affiché.");
      else if(result)setReport(result);
      else setMessage("Sélection ou confirmation annulée. Aucun résultat de vérification.");
    }catch(e){if(alive.current)setError(errorText(e));}
    finally{lock.current=false;onBusyChange(false);if(alive.current){setBusy(false);setCancelling(false);}}
  };
  const cancel=async()=>{
    if(!api||!lock.current||cancelling)return;
    cancelRequested.current=true;setCancelling(true);
    try{await api.cancelDirectoryComparison();}
    catch(e){if(alive.current){setError(errorText(e));setCancelling(false);}}
  };
  return <article aria-label="Comparaison de répertoires" className={surface+" p-gutter-lg flex flex-col gap-gutter-md"}>
    <div className="flex items-start gap-gutter-md"><FolderCheck className="w-8 h-8 text-accent shrink-0"/><div>
      <h2 className="font-headline text-headline-md">Vérification de deux répertoires V0.5</h2>
      <p className={muted+" text-body-md"}>Sélectionnez deux dossiers existants, une référence puis un dossier à vérifier, dans les fenêtres natives. Les chemins relatifs, dossiers vides, tailles et SHA-256 des fichiers ordinaires sont comparés en lecture seule. Fermez les applications qui utilisent ces dossiers ; aucune copie, migration ou suppression n'est effectuée.</p>
      <p className={muted+" text-body-sm"}>256 Gio / 10 min par dossier au maximum par défaut. Les ACL, flux secondaires et le fonctionnement d'un jeu ne sont pas vérifiés. Une égalité observée ne permet pas de supprimer les données.</p>
    </div></div>
    <div className="flex flex-wrap gap-gutter-sm">
      <button type="button" className={button} disabled={!api||disabled||busy} onClick={()=>void compare()}>Choisir deux dossiers à comparer</button>
      {busy&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>Annuler la vérification</button>}
    </div>
    {!api&&<p className={muted}>Fonction disponible dans l’application native uniquement.</p>}
    {busy&&<p role="status" className="flex gap-gutter-sm"><Loader2 className="w-4 h-4 animate-spin"/>{cancelling?"Annulation demandée ; attente de la fin de la lecture…":"Sélections et confirmation natives, puis lecture des deux dossiers…"}</p>}
    {message&&<p role="status" className={muted}>{message}</p>}
    {error&&<p role="alert" className="text-light-error dark:text-dark-error break-all">Comparaison non validée : {error}</p>}
    {report&&<div role="status" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md">
      <p className="font-title text-light-success dark:text-dark-success">Contenu principal identique, observé par SHA-256.</p>
      <p>{report.entry_count} {report.entry_count===1?"entrée":"entrées"} • {report.file_count} {report.file_count===1?"fichier":"fichiers"} • {bytes(report.total_bytes)} vérifiés</p>
      <p className={muted+" text-body-sm"}>DiskForge n’a effectué aucune écriture de contenu. Ce résultat n’est pas un contrôle d’installation ni une autorisation de suppression.</p>
    </div>}
  </article>;
}
