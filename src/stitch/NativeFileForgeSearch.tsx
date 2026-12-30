import { useEffect, useRef, useState, type FormEvent } from "react";
import { Search, ShieldCheck } from "lucide-react";
import { type FileFilters, type FileSort, type ScanSnapshot } from "./nativeApi";
import { checkDirectories, checkSearchPage, sameScope, validScope, type DirectoryChoices, type FileForgeSearchApi, type SearchPage, type SearchScope } from "./fileForgeSearchApi";

import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {formatDisplayBytes} from "./displayFormatting";
import {fileForgeWorkflowText,type FileForgeWorkflowMessage} from "./fileForgeWorkflowLocale";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const input="rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant px-gutter-sm py-gutter-xs placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant";
type Applied={filters:FileFilters;sort:FileSort};
type PendingQuery={scope:SearchScope;id:number;cancelRequested:boolean;ack:Promise<boolean>|null};
const apiKeys=new WeakMap<FileForgeSearchApi,number>();
let lastApiKey=0;
function searchApiKey(api:FileForgeSearchApi){
  let key=apiKeys.get(api);
  if(key===undefined){key=++lastApiKey;apiKeys.set(api,key);}
  return key;
}

function SearchWorkspace({api,rootId,scanId,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;api:FileForgeSearchApi;rootId:string;scanId:number}){
  const t=(message:FileForgeWorkflowMessage)=>fileForgeWorkflowText(locale,message);
  const [scope,setScope]=useState<SearchScope|null>(null);
  const scopeRef=useRef<SearchScope|null>(null);
  const alive=useRef(false);
  const lock=useRef(false);
  const [busy,setBusy]=useState(false);
  const sequence=useRef(0);
  const termInput=useRef<HTMLInputElement>(null);
  const directoryControls=useRef<HTMLDivElement>(null);
  const scopeControls=useRef<HTMLDivElement>(null);
  const activeQuery=useRef<PendingQuery|null>(null);
  const [searching,setSearching]=useState(false);
  const [cancelling,setCancelling]=useState(false);
  const [searchStatus,setSearchStatus]=useState<FileForgeWorkflowMessage|"">("");
  const [message,setMessage]=useState<FileForgeWorkflowMessage|"">("");
  const [result,setResult]=useState<SearchPage|null>(null);
  const [directories,setDirectories]=useState<DirectoryChoices|null>(null);
  const [applied,setApplied]=useState<Applied|null>(null);
  useEffect(()=>{
    alive.current=true;
    return()=>{
      alive.current=false;
      const former=scopeRef.current;
      scopeRef.current=null;
      if(activeQuery.current)activeQuery.current.cancelRequested=true;
      // Exact-revision clear also cancels a running native job; does not affect a newer scope or shared scan.
      if(former)void api.clear(former).catch(()=>{});
    };
  },[api]);
  const activate=(next:SearchScope)=>{scopeRef.current=next;if(alive.current)setScope(next);else void api.clear(next).catch(()=>{});};
  const run=async(task:()=>Promise<void>,failure:FileForgeWorkflowMessage)=>{
    if(lock.current)return;
    lock.current=true;setBusy(true);setMessage("");setSearchStatus("");
    try{await task();}
    catch{if(alive.current)setMessage(failure);}
    finally{lock.current=false;if(alive.current)setBusy(false);}
  };
  const focusScopeControls=(trigger:HTMLButtonElement)=>{
    // Activation and clearing replace their buttons when the scope changes.
    // Keep focus on the stable group before either button can disappear.
    if(document.activeElement===trigger)scopeControls.current?.focus();
  };
  const enable=(trigger:HTMLButtonElement)=>run(async()=>{
    focusScopeControls(trigger);
    const next=await api.enable(rootId,scanId);
    if(!validScope(next,rootId,scanId))throw Error("Scope incohérent.");
    activate(next);
  },"Recherche refusée. Choisissez la même racine FileForge et lancez un scan natif complet.");
  const search=(requested:Applied,page:number,fromButton=false)=>run(async()=>{
    const current=scopeRef.current;
    if(!current)return;
    const id=sequence.current+1;
    if(!Number.isSafeInteger(id))throw Error("Trop de recherches.");
    sequence.current=id;
    const pending:PendingQuery={scope:current,id,cancelRequested:false,ack:null};
    activeQuery.current=pending;
    // Pagination controls unmount during a query. Focus the stable field
    // before removing them, not after a reply that might steal later focus.
    if(fromButton)termInput.current?.focus();
    setResult(null);setApplied(null);
    setSearching(true);setCancelling(false);setSearchStatus("");
    try{
      const response=checkSearchPage(await api.query({scope:current,...requested,page},id),current,page);
      if(!pending.cancelRequested&&alive.current&&sameScope(scopeRef.current,current)&&activeQuery.current===pending){
        setResult(response);setApplied(requested);
      }
    }catch(error){
      if(!pending.cancelRequested)throw error;
    }finally{
      if(pending.cancelRequested&&pending.ack){
        const confirmed=await pending.ack;
        if(alive.current&&sameScope(scopeRef.current,current)&&activeQuery.current===pending){
          setSearchStatus(confirmed?"Recherche annulée. Aucun résultat partiel conservé.":"Annulation non confirmée. Aucun résultat affiché.");
        }
      }
      if(activeQuery.current===pending){
        activeQuery.current=null;
        if(alive.current){setSearching(false);setCancelling(false);}
      }
    }
  },"Recherche indisponible ou scan obsolète. Réactivez-la après un nouveau scan explicite.");
  const cancel=()=>{
    const pending=activeQuery.current;
    if(!pending||pending.cancelRequested)return;
    pending.cancelRequested=true;
    // The cancel control becomes disabled, then disappears when the exact
    // request settles. Keep keyboard focus usable throughout that interval.
    termInput.current?.focus();
    setResult(null);setApplied(null);setCancelling(true);
    // Do not wait on the projection's UI lock: the native job must receive
    // this command while the query is still working. All replies are hidden
    // until the query settles and the exact-job cancellation is acknowledged.
    pending.ack=Promise.resolve().then(()=>api.cancel(pending.scope,pending.id)).then(()=>true,()=>false);
  };
  const submit=(event:FormEvent<HTMLFormElement>)=>{
    event.preventDefault();
    const data=new window.FormData(event.currentTarget);
    const term=String(data.get("term")??"").trim(),extension=String(data.get("extension")??"").trim();
    const sort=String(data.get("sort")??"path-asc") as FileSort;
    const filters:FileFilters={};
    if(term)filters.path_contains=term;if(extension)filters.extension=extension;
    const fromButton=event.currentTarget.querySelector('button[type="submit"]')===document.activeElement;
    void search({filters,sort},0,fromButton);
  };
  const loadDirectories=(page:number,trigger:HTMLButtonElement)=>run(async()=>{
    const current=scopeRef.current;if(!current)return;
    // Move focus before the pager unmounts. A late reply must not steal it.
    if(document.activeElement===trigger)directoryControls.current?.focus();
    setDirectories(null);
    const response=checkDirectories(await api.directories(current,page),current,page);
    if(alive.current&&sameScope(scopeRef.current,current))setDirectories(response);
  },"Dossiers indisponibles pour ce scan.");
  const toggleExclusion=(index:number,excluded:boolean,trigger:HTMLButtonElement)=>run(async()=>{
    const current=scopeRef.current;if(!current)return;
    // Keep focus available while the clicked exclusion button is disabled.
    if(document.activeElement===trigger)directoryControls.current?.focus();
    // Hide old pages immediately; no automatic query after changing scope.
    setResult(null);setApplied(null);
    const next=await api.setExclusion(current,index,excluded);
    // The Rust no-op returns the same scope only if the requested flag is
    // already set. This explicit toggle must confirm a newer revision.
    if(!validScope(next,rootId,scanId)||next.revision<=current.revision)throw Error("Révision incohérente.");
    activate(next);
    if(alive.current){setDirectories(previous=>previous&&sameScope(previous.scope,current)?{...previous,scope:next,items:previous.items.map(row=>row.index===index?{...row,excluded}:row)}:null);}
  },"Exclusion refusée. Rafraîchissez les dossiers du scan.");
  const clear=(trigger:HTMLButtonElement)=>run(async()=>{
    const current=scopeRef.current;if(!current)return;
    focusScopeControls(trigger);
    setResult(null);setApplied(null);setDirectories(null);
    await api.clear(current);
    if(sameScope(scopeRef.current,current)){scopeRef.current=null;if(alive.current)setScope(null);}
  },"Effacement non confirmé. Réessayez ; aucun index persistant n’est créé.");

  return <>
    <div ref={scopeControls} role="group" aria-label={t("Activation de la recherche FileForge")} tabIndex={-1} className="focus-visible:ring-2 focus-visible:ring-accent">
      {!scope?<button className={button+" self-start"} type="button" disabled={busy} onClick={event=>void enable(event.currentTarget)}><ShieldCheck className="w-4 h-4"/>{t("Activer la recherche FileForge")}</button>:
        <div className="flex flex-wrap gap-gutter-sm justify-between items-center">
          <p className={muted+" text-body-sm"}>{t("Autorisée uniquement pour le scan n°")}{scope.scan_id}{t(", révision ")}{scope.revision}.</p>
          <button className={button} type="button" disabled={busy} onClick={event=>void clear(event.currentTarget)}>{t("Effacer et désactiver la recherche")}</button>
        </div>}
    </div>
    {scope&&<>
      <form aria-label={t("Filtres FileForge")} className="flex flex-wrap gap-gutter-sm items-end" onSubmit={submit}>
        <label className="flex flex-col gap-gutter-xs">{t("Nom ou chemin observé")}<input className={input} name="term" ref={termInput} type="search" maxLength={256}/></label>
        <label className="flex flex-col gap-gutter-xs">{t("Extension")}<input className={input} name="extension" maxLength={128} placeholder="txt"/></label>
        <label className="flex flex-col gap-gutter-xs">{t("Trier")}<select className={input} name="sort">
          <option value="path-asc">{t("Chemin A–Z")}</option><option value="path-desc">{t("Chemin Z–A")}</option><option value="size-desc">{t("Taille décroissante")}</option><option value="size-asc">{t("Taille croissante")}</option><option value="date-desc">{t("Date décroissante")}</option><option value="date-asc">{t("Date croissante")}</option>
        </select></label>
        <button type="submit" className={button} disabled={busy}><Search className="w-4 h-4"/>{t("Rechercher dans le scan")}</button>
      </form>
      <div ref={directoryControls} role="group" aria-label={t("Dossiers à exclure")} tabIndex={-1} className="focus-visible:ring-2 focus-visible:ring-accent">
        <button type="button" className={button} disabled={busy} onClick={event=>void loadDirectories(0,event.currentTarget)}>{t("Afficher les dossiers à exclure")}</button>
        {directories&&sameScope(directories.scope,scope)&&<div className="border rounded-md mt-gutter-sm p-gutter-md">
          <p className={muted+" text-body-sm"}>{t("Exclusions temporaires, jusqu’à 64 dossiers. Un dossier exclu retire aussi ses descendants des résultats FileForge.")}</p>
          <ul>{directories.items.map(row=>{
            const action=t(row.excluded?"Inclure":"Exclure");
            return <li key={row.index} className="flex items-center justify-between gap-gutter-sm py-gutter-xs">
              <span className="break-all font-mono text-mono-sm">{row.display_path}</span><button type="button" className={button} aria-label={action+" "+row.display_path} aria-pressed={row.excluded} disabled={busy} onClick={event=>void toggleExclusion(row.index,!row.excluded,event.currentTarget)}>{action}</button>
            </li>;
          })}</ul>
          {!directories.items.length&&<p>{t("Aucun dossier observé sur cette page.")}</p>}
          <div className="flex gap-gutter-xs items-center"><button type="button" className={button} disabled={busy||directories.page===0} onClick={event=>void loadDirectories(directories.page-1,event.currentTarget)}>{t("Dossiers précédents")}</button><span>{t("Page ")}{directories.page+1}</span><button type="button" className={button} disabled={busy||(directories.page+1)*directories.page_size>=directories.total} onClick={event=>void loadDirectories(directories.page+1,event.currentTarget)}>{t("Dossiers suivants")}</button></div>
        </div>}
      </div>
      {result&&sameScope(result.scope,scope)&&<div className="overflow-auto border rounded-md p-gutter-md">
        <p role="status">{result.page.total}{t(" fichier(s) observé(s) dans le scan.")}</p>
        {!result.page.files.length?<p>{t("Aucun résultat sur cette page.")}</p>:<table className="w-full text-left text-body-sm"><thead><tr><th>{t("Chemin observé")}</th><th>{t("Taille logique")}</th></tr></thead><tbody>{result.page.files.map((file,i)=><tr key={file.path+"-"+i} className="border-t"><td className="p-gutter-xs font-mono break-all">{file.path}</td><td className="p-gutter-xs whitespace-nowrap">{formatDisplayBytes(file.size,locale)}</td></tr>)}</tbody></table>}
        <div className="flex gap-gutter-xs items-center"><button type="button" className={button} disabled={busy||!applied||result.page.page===0} onClick={()=>applied&&void search(applied,result.page.page-1,true)}>{t("Résultats précédents")}</button><span>{t("Page ")}{result.page.page+1}</span><button type="button" className={button} disabled={busy||!applied||(result.page.page+1)*result.page.page_size>=result.page.total} onClick={()=>applied&&void search(applied,result.page.page+1,true)}>{t("Résultats suivants")}</button></div>
      </div>}
    </>}
    {searching&&<div className="flex items-center flex-wrap gap-gutter-sm" aria-busy="true">
      <p role="status">{t(cancelling?"Annulation demandée, attente du moteur natif…":"Recherche des métadonnées récursives en cours…")}</p>
      <button type="button" className={button} disabled={cancelling} onClick={cancel}>{t("Annuler la recherche")}</button>
    </div>}
    {busy&&!searching&&<p role="status">{t("Traitement de la projection…")}</p>}
    {searchStatus&&<p role="status">{t(searchStatus)}</p>}
    {message&&<p role="alert" className="text-light-error dark:text-dark-error">{t(message)}</p>}
  </>;
}

export function NativeFileForgeSearch({api,rootId,report,locale=DEFAULT_LOCALE}:{locale?:DisplayLocale;api:FileForgeSearchApi;rootId:string;report:ScanSnapshot|null}){
  const t=(message:FileForgeWorkflowMessage)=>fileForgeWorkflowText(locale,message);
  const ready=!!report&&report.complete&&report.status==="completed"&&!report.cached;
  return <section aria-label={t("Recherche FileForge native")} className={surface+" flex flex-col gap-gutter-md p-gutter-lg"}>
    <h2 className="font-headline text-headline-md">{t("FileForge — recherche dans le scan")}</h2>
    <p className={muted+" text-body-sm"}>{t("Lecture seule des métadonnées récursives déjà observées. Pas de nouvelle analyse, de base persistante ni d’accès au contenu des fichiers. Les résultats représentent l’état du scan, pas le disque en temps réel.")}</p>
    {!ready?<p>{t("Un scan natif complet de la même racine, non chargé depuis le cache, est nécessaire.")}</p>:<SearchWorkspace key={JSON.stringify([searchApiKey(api),rootId,report.scan_id])} api={api} rootId={rootId} scanId={report.scan_id} locale={locale}/>}
  </section>;
}
