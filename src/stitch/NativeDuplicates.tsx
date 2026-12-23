import { useEffect, useState } from "react";
import { CheckCircle2, ChevronDown, ChevronRight, Fingerprint, Loader2 } from "lucide-react";
import { bytes, errorText, type DuplicateGroup, type DuplicatePage, type DuplicatePaths } from "./nativeApi";
import type { NativeState } from "./useNative";
const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
function Pagination({page,total,size,onChange}:{page:number;total:number;size:number;onChange:(next:number)=>void}){
  return <div className="flex items-center justify-between gap-gutter-md flex-wrap" aria-label="Pagination"><button type="button" className={secondary} disabled={page===0} onClick={()=>onChange(page-1)}>Précédent</button><span className={muted+" text-label-sm"}>Page {page+1} / {Math.max(1,Math.ceil(total/size))}</span><button type="button" className={secondary} disabled={(page+1)*size>=total} onClick={()=>onChange(page+1)}>Suivant</button></div>;
}
function GroupCard({group,jobId,state}:{group:DuplicateGroup;jobId:number;state:NativeState}) {
  const [expanded,setExpanded]=useState(false);const [page,setPage]=useState(0);const [paths,setPaths]=useState<DuplicatePaths|null>(null);const [error,setError]=useState("");
  const load=state.duplicatePaths;
  useEffect(()=>{if(!expanded)return;let cancelled=false;setPaths(null);setError("");load(jobId,group.group_index,page).then(result=>{if(!cancelled){if(result.job_id!==jobId||result.group_index!==group.group_index||result.page!==page)throw Error("Résultat obsolète.");setPaths(result);}}).catch(e=>{if(!cancelled)setError(errorText(e));});return()=>{cancelled=true;};},[expanded,jobId,group.group_index,page,load]);
  return <article className={surface+" overflow-hidden"}>
    <header className="px-gutter-lg py-gutter-md bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-md">
      <button type="button" aria-expanded={expanded} className="inline-flex items-center gap-gutter-sm font-title text-title-md" onClick={()=>setExpanded(v=>!v)}>{expanded?<ChevronDown className="w-4 h-4"/>:<ChevronRight className="w-4 h-4"/>}Groupe {group.group_index+1} • {group.path_count} fichiers</button><span className="font-mono text-mono-md text-accent">{bytes(group.size)} par fichier</span>
      <p className={muted+" font-mono text-mono-sm break-all w-full"}>SHA-256 : {group.sha256}</p>
    </header>
    {expanded&&<div className="p-gutter-md flex flex-col gap-gutter-md">
      {error&&<p role="alert" className="text-light-error dark:text-dark-error">{error}</p>}
      {!error&&!paths&&<p role="status" className={muted}>Lecture des chemins…</p>}
      {paths&&<><ul className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">{paths.paths.map(path=><li key={path} className="py-gutter-md font-mono text-mono-sm break-all">{path}</li>)}</ul><Pagination page={page} total={paths.total} size={paths.page_size} onChange={setPage}/></>}
    </div>}
  </article>;
}
export function NativeDuplicates({state}:{state:NativeState}){
  const result=state.duplicate;const jobId=result?.job_id;const done=result?.status==="completed";
  const [page,setPage]=useState(0);const [groups,setGroups]=useState<DuplicatePage|null>(null);const [error,setError]=useState("");
  const load=state.duplicateGroups;
  useEffect(()=>{setPage(0);setGroups(null);setError("");},[jobId]);
  useEffect(()=>{if(!done||jobId===undefined)return;let cancelled=false;setGroups(null);setError("");load(jobId,page).then(value=>{if(!cancelled){if(value.job_id!==jobId||value.page!==page)throw Error("Résultat obsolète.");setGroups(value);}}).catch(e=>{if(!cancelled)setError(errorText(e));});return()=>{cancelled=true;};},[done,jobId,page,load]);
  const valid=state.report?.status==="completed"&&!state.report.cached;
  return <section aria-label="Doublons natifs" className="flex flex-col gap-gutter-lg">
    <div className={surface+" p-gutter-lg flex items-start justify-between flex-wrap gap-gutter-md"}><div><h2 className="font-headline text-headline-md">Vérification des doublons</h2><p className={muted+" text-body-sm"}>Compare les fichiers de même taille par SHA-256, en lecture seule. Aucun fichier ne sera supprimé.</p><p className="font-mono text-mono-sm break-all">{state.report?.root??"Aucun dossier sélectionné"}</p></div><div className="flex gap-gutter-sm"><button type="button" className={button} disabled={!valid||state.duplicateBusy||state.active||state.choosing||state.cacheBusy} onClick={()=>void state.startDuplicates()}><Fingerprint className="w-4 h-4"/>Vérifier les doublons</button>{state.duplicateBusy&&result&&<button type="button" className={secondary} onClick={()=>void state.cancelDuplicates()}>Annuler</button>}</div></div>
    {!valid&&<p className={muted}>Effectuez un nouveau scan natif du dossier, pas un chargement depuis le cache.</p>}
    {state.duplicateBusy&&<p role="status" className="flex items-center gap-gutter-sm text-accent"><Loader2 className="w-4 h-4 animate-spin"/>Calcul des empreintes en streaming…</p>}
    {state.duplicateError&&<div role="alert" className={surface+" p-gutter-md text-light-error dark:text-dark-error"}>{state.duplicateError} {jobId!==undefined&&<button type="button" className={secondary} onClick={state.retryDuplicates}>Réessayer la lecture</button>}</div>}
    {result?.status==="failed"&&<p role="alert" className="text-light-error dark:text-dark-error">Vérification interrompue.</p>}
    {done&&result&&<><div className={surface+" p-gutter-lg flex flex-wrap gap-gutter-lg"}>{[["Groupes détectés",result.group_count],["Candidats",result.candidate_count],["Fichiers vérifiés",result.hashed_count]].map(([label,value])=><div key={label}><p className={muted+" text-label-sm uppercase"}>{label}</p><p className="font-headline text-headline-lg tabular-nums">{value}</p></div>)}</div>
      {!result.complete&&<div role="status" className={surface+" p-gutter-md text-light-warning dark:text-dark-warning"}>Vérification partielle : seuls les candidats vérifiés peuvent apparaître. {result.issue_count} incident(s).{result.issues.map((issue,i)=><p key={i} className="font-mono text-mono-sm break-all">{issue}</p>)}</div>}
      {result.group_count===0&&<div className={surface+" p-gutter-xl flex flex-col items-center gap-gutter-md text-center"}><CheckCircle2 className="w-10 h-10 text-accent"/><h3 className="font-headline text-headline-md">{result.complete?"Aucun doublon détecté":"Aucun groupe confirmé dans les résultats partiels"}</h3><p className={muted}>Uniquement les fichiers du dossier analysé.</p></div>}
      {error&&<p role="alert" className="text-light-error dark:text-dark-error">{error}</p>}
      {result.group_count>0&&!groups&&!error&&<p role="status">Chargement des groupes…</p>}
      {groups&&groups.groups.map(group=><GroupCard key={`${jobId}-${group.group_index}`} group={group} jobId={jobId!} state={state}/>)}
      {groups&&groups.total>0&&<Pagination page={page} total={groups.total} size={groups.page_size} onChange={setPage}/>}
      <p className={muted+" text-body-sm"}>Égalité de taille et d’empreinte au moment de la lecture : l’espace récupérable n’est pas estimé.</p>
    </>}
  </section>;
}
