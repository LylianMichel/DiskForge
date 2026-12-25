import {StorageTypeLibrary} from "./StorageTypeLibrary";
import {StorageDashboardPanels} from "./StorageDashboardPanels";
import {DashboardObservationTime,DashboardReportTime} from "./DashboardObservationTime";
import {NativeVolumeBrowser} from "./NativeVolumeBrowser";
import { NativeFileForge } from "./NativeFileForge";
import { NativeGames } from "./NativeGames";
import { NativeTransfer, NativeTransferCopyPanel, NativeTransferHistory } from "./NativeTransfer";
import { NativeReports } from "./NativeReports";
import { NativeFileForgeSearch } from "./NativeFileForgeSearch";
import { useEffect, useState } from "react";
import { AlertOctagon, Database, Clock, Save, Trash2, FolderOpen, HardDrive, RefreshCw, ScanLine, Sun } from "lucide-react";
import { bytes, type NativeVolume } from "./nativeApi";
import type { NativeState } from "./useNative";
import { NativeFileTable, NativeTreemap } from "./NativeVisualization";
import { NativeDuplicates } from "./NativeDuplicates";
import type { Page, Theme } from "./viewState";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const mono="font-mono text-mono-sm tabular-nums";
const button="inline-flex items-center gap-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-lg disabled:opacity-40";
const labels: Record<Page,string>={dashboard:"Tableau de bord",disques:"Disques & Volumes SMART",treemap:"Cartographie Treemap",explorateur:"Explorateur de fichiers","fichiers-volumineux":"Fichiers volumineux (> 1 Go)",doublons:"Doublons (SHA-256)",transfert:"Assistant de transfert sécurisé",historique:"Historique des opérations",jeux:"Bibliothèques de jeux",rapports:"Rapports et restauration"};
const states={running:"Analyse en cours",completed:"Analyse terminée",cancelled:"Analyse annulée",failed:"Analyse échouée"};
function StatusError({message}:{message:string}) {
  return <div role="alert" className="flex items-start gap-gutter-md rounded-md bg-light-error-container dark:bg-dark-error-container border border-light-error dark:border-dark-error p-gutter-lg text-light-on-error-container dark:text-dark-on-error-container"><AlertOctagon className="w-5 h-5 shrink-0" aria-hidden="true"/><div><h2 className="font-title text-title-md">Erreur native</h2><p className="text-body-sm break-all">{message}</p></div></div>;
}
function ScanPanel({state,explorer}:{state:NativeState;explorer:boolean}) {
  const {scan,report,choosing,cancelling,active,scanError,pollError,choose,cancel,retryScan}=state;
  const filtered=report?.entries??[];
  return <section aria-label="Analyse native" className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <header className="flex items-center justify-between gap-gutter-md flex-wrap">
      <div>
        <h2 className="font-headline text-headline-md">Analyse des fichiers</h2>
        <p className={"text-body-sm "+muted}>Lecture seule. Sélectionnez le dossier à analyser.</p>
      </div>
      <div className="flex gap-gutter-sm">
        <button type="button" className={button} disabled={choosing||active||state.cacheBusy||state.duplicateBusy||state.fileForge.busy} onClick={()=>void choose()}><FolderOpen className="w-4 h-4" aria-hidden="true"/>{choosing?"Sélection en cours…":"Choisir un dossier"}</button>
        {active&&<button type="button" className={secondary} disabled={cancelling} onClick={()=>void cancel()}>{cancelling?"Annulation…":"Annuler l’analyse"}</button>}
      </div>
    </header>
    {scanError&&<StatusError message={scanError}/>}
    {pollError&&<button type="button" className={secondary+" self-start"} onClick={retryScan}>Actualiser le rapport</button>}
    {scan&&<div className={surface+" p-gutter-md"} aria-live="polite">
      <p className="font-title text-title-md">{report?states[report.status]:"Analyse démarrée"}</p>
      <p className={mono+" break-all"}>{scan.root}</p>
      {report&&(!report.complete||report.status!=="completed")&&<p className="text-label-lg text-light-warning dark:text-dark-warning">Rapport partiel — résultats non exhaustifs</p>}
    </div>}
    {!scan&&!choosing&&<p className={"text-body-md "+muted}>Aucun dossier analysé dans cette session.</p>}
    {report&&<>
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-gutter-md">
        {[["Entrées",report.entry_count.toLocaleString("fr-FR")],["Fichiers",report.file_count.toLocaleString("fr-FR")],["Taille logique",bytes(report.logical_bytes)],["Taille sur disque",bytes(report.allocated_bytes)]].map(([label,value])=><article key={label} className={surface+" p-gutter-md"}><p className={"uppercase text-label-sm "+muted}>{label}</p><p className="font-display text-headline-lg tabular-nums">{value}</p></article>)}
      </div>
      <div className={surface+" overflow-auto"}>
        <div className="p-gutter-md flex items-center justify-between gap-gutter-sm">
          <h3 className="font-title text-title-md">Entrées reçues ({report.entries.length})</h3>
        </div>
        <p className={"px-gutter-md pb-gutter-sm text-body-sm "+muted}>Échantillon du rapport, pas un inventaire exhaustif. {explorer&&"Utilisez la recherche complète dans le tableau ci-dessous."}</p>
        <table className="w-full text-body-sm text-left"><thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low"><tr><th className="p-gutter-md">Chemin</th><th className="p-gutter-md">Type</th><th className="p-gutter-md">Taille</th></tr></thead>
          <tbody>{filtered.map((entry,i)=><tr key={entry.path+"-"+i} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className={mono+" p-gutter-md break-all"}>{entry.path}</td><td className="p-gutter-md">{entry.kind}</td><td className={mono+" p-gutter-md whitespace-nowrap"}>{bytes(entry.size)}</td></tr>)}</tbody>
        </table>
        {filtered.length===0&&<p className={"p-gutter-md text-body-sm "+muted}>Aucune entrée reçue correspondant au filtre.</p>}
      </div>
      <div className={surface+" p-gutter-md"}>
        <h3 className="font-title text-title-md">Incidents signalés ({report.issue_count})</h3>
        <p className={"text-body-sm "+muted}>Exemples d’incidents remontés : {report.issues.length}</p>
        {report.issues.map((issue,i)=><p key={i} className={mono+" break-all mt-gutter-xs text-light-warning dark:text-dark-warning"}>{issue.kind} : {issue.path}</p>)}
      </div>
    </>}
  </section>;
}
function VolumeCard({volume}:{volume:NativeVolume}) {
  const total=volume.total_bytes,free=volume.free_bytes;
  const used=total!==null&&free!==null&&total>=free&&free>=0?total-free:null;
  const percent=total!==null&&total>0&&used!==null?used/total*100:null;
  return <article data-native-volume={volume.id} className={surface+" p-gutter-lg flex flex-col justify-between gap-gutter-lg"}>
    <header className="flex items-start justify-between gap-gutter-md">
      <div className="flex items-center gap-gutter-md">
        <span className="w-10 h-10 rounded bg-light-primary-container dark:bg-dark-primary-container text-accent flex items-center justify-center font-mono font-bold"><HardDrive className="w-5 h-5" aria-hidden="true"/></span>
        <div className="min-w-0"><h2 className="font-title text-title-md break-all">{volume.name||volume.root}</h2><p className={mono+" "+muted+" break-all"}>{volume.root} • {volume.filesystem??"Système de fichiers inconnu"} • {volume.kind??"Support SSD/HDD non identifié"}</p></div>
      </div>
      {percent!==null&&<span className={"px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high text-label-sm "+(percent>80?"text-light-warning dark:text-dark-warning":"text-light-success dark:text-dark-success")}>{percent.toLocaleString("fr-FR",{maximumFractionDigits:1})} %</span>}
    </header>
    <div className="flex flex-col gap-gutter-sm">
      <div className={"flex justify-between gap-gutter-md "+mono}><span>{used===null?"Utilisation indisponible":bytes(used)+" utilisés"}</span><span>{free===null?"Libre : indisponible":bytes(free)+" libres"} / {bytes(total)}</span></div>
      {percent!==null&&<div className="w-full h-2.5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden" role="progressbar" aria-label="Occupation du volume" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}><div className="h-full bg-accent" style={{width:percent+"%"}}/></div>}
      <p className={mono+" "+muted}>{volume.removable===null?"Type de lecteur inconnu":volume.removable?"Lecteur amovible":"Lecteur fixe (non amovible)"}</p>
    </div>
    <footer className={"flex items-center justify-between gap-gutter-md pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant text-label-sm "+muted}>SMART non disponible <a href="#/explorateur" className={secondary}>Ouvrir l’explorateur</a></footer>
  </article>;
}
function DrivePanel({state}:{state:NativeState}) {
  const [filter,setFilter]=useState("all");
  const volumes=state.volumes??[];
  const filters=[["all","Tous"],["fixed","Non amovibles"],["removable","Amovibles"],["unknown","Amovibilité inconnue"]] as const;
  const matches=(volume:NativeVolume,key:string)=>key==="all"||(key==="fixed"&&volume.removable===false)||(key==="removable"&&volume.removable===true)||(key==="unknown"&&volume.removable===null);
  const shown=volumes.filter(volume=>matches(volume,filter));
  return <>
    <div className="flex flex-wrap items-center justify-between gap-gutter-md">
      <div className="flex flex-wrap gap-gutter-sm" role="group" aria-label="Filtrer les volumes natifs">{filters.map(([id,label])=><button type="button" key={id} aria-pressed={filter===id} className={filter===id?button:secondary} onClick={()=>setFilter(id)}>{label} ({state.volumes===null?"—":volumes.filter(v=>matches(v,id)).length})</button>)}</div>
      <span className={"text-label-sm "+muted}>Inventaire local • SMART non disponible</span>
    </div>
    {state.volumeLoading&&<p role="status" className={mono+" "+muted}>Lecture des volumes…</p>}
    {state.volumeError&&<StatusError message={state.volumeError}/>}
    {!state.volumeLoading&&!state.volumeError&&state.volumes!==null&&shown.length===0&&<p className={surface+" p-gutter-lg text-body-md "+muted}>{volumes.length===0?"Aucun volume détecté.":"Aucun volume correspondant au filtre."}</p>}
    {!state.volumeError&&<section className="grid grid-cols-1 lg:grid-cols-2 gap-gutter-lg items-stretch">{shown.map(volume=><VolumeCard key={volume.id} volume={volume}/>)}</section>}
  </>;
}
function Capacity({state}:{state:NativeState}) {
  const vols=state.volumes;
  const sum=(field:"total_bytes"|"free_bytes")=>{
    if(!vols?.length||!vols.every(v=>Number.isSafeInteger(v[field])&&v[field]!>=0))return null;
    const value=vols.reduce((n,v)=>n+v[field]!,0);
    return Number.isSafeInteger(value)?value:null;
  };
  const total=sum("total_bytes"),free=sum("free_bytes");
  const occupied=total!==null&&free!==null&&total>=free?total-free:null;
  const duplicateMeasured=!!(state.duplicate?.complete&&state.duplicate.scan_id===state.report?.scan_id&&state.duplicate.status==="completed");
  const volumeDate=<DashboardObservationTime label="Inventaire reçu" value={vols===null?null:state.volumeReceivedAt}/>;
  const cards=[
    {label:"Capacité totale",value:bytes(total),time:volumeDate},
    {label:"Espace occupé",value:bytes(occupied),time:volumeDate},
    {label:"Espace libre",value:bytes(free),time:volumeDate},
    {label:"Volumes détectés",value:vols===null?"Non mesuré":String(vols.length),time:volumeDate},
    {label:"Fichiers analysés",value:state.report===null?"Non mesuré":state.report.file_count.toLocaleString("fr-FR"),time:<DashboardReportTime report={state.report} receivedAt={state.reportReceivedAt}/>},
    {label:"Groupes de doublons",value:duplicateMeasured?state.duplicate!.group_count.toLocaleString("fr-FR"):"Non mesuré",time:<DashboardObservationTime label="Vérification reçue" value={duplicateMeasured?state.duplicateReceivedAt:null}/>}
  ];
  return <section aria-label="Synthèse des capacités" className="grid grid-cols-2 lg:grid-cols-3 xl:grid-cols-6 gap-gutter-md">{cards.map(({label,value,time})=><article key={label} className={surface+" p-gutter-md flex flex-col gap-gutter-sm"}><div className="flex items-center justify-between gap-gutter-xs"><span className={"uppercase text-label-sm "+muted}>{label}</span><Database className="w-4 h-4 text-accent" aria-hidden="true"/></div><p className="font-display text-headline-lg tabular-nums break-words">{value}</p>{time}</article>)}</section>;
}
export function scanAge(timestamp:number|null|undefined,now:number):string {
  if(timestamp===null||timestamp===undefined||!Number.isFinite(timestamp))return "Date inconnue";
  const elapsed=Math.floor(now/1000)-timestamp;
  if(elapsed<0)return "Date future (vérifiez l’horloge)";
  if(elapsed<60)return "À l’instant";
  if(elapsed<3600)return "Il y a "+Math.floor(elapsed/60)+" min";
  if(elapsed<86400)return "Il y a "+Math.floor(elapsed/3600)+" h";
  return "Il y a "+Math.floor(elapsed/86400)+" j";
}
function CachePanel({state}:{state:NativeState}) {
  const [,setClockTick]=useState(0);
  useEffect(()=>{const timer=window.setInterval(()=>setClockTick(tick=>tick+1),60000);return()=>window.clearInterval(timer);},[]);
  // Re-evaluate the clock when a fresh report renders, not only on the next timer tick.
  const now=Date.now();
  const report=state.report;
  const disabled=state.choosing||state.active||state.cacheBusy||state.duplicateBusy||state.fileForge.busy;
  return <section aria-label="Cache de scan" className={surface+" p-gutter-md flex flex-col gap-gutter-sm"}>
    <div className="flex items-center justify-between flex-wrap gap-gutter-md">
      <div className="flex gap-gutter-sm items-start"><Clock className="w-5 h-5 text-accent shrink-0" aria-hidden="true"/><div>
        <h2 className="font-title text-title-md">Dernière analyse : {scanAge(report?.scanned_at,now)}</h2>
        <p className={mono+" "+muted}>{report?.scanned_at!=null?new Date(report.scanned_at*1000).toLocaleString("fr-FR"):"Aucun horodatage disponible"}{report?.cached?" • Cache local, non actualisé":""}</p>
      </div></div>
      <div className="flex flex-wrap gap-gutter-sm">
        <button type="button" className={secondary+" inline-flex items-center gap-gutter-xs"} disabled={disabled||!report?.complete||report.status!=="completed"} onClick={()=>void state.cacheAction("save")}><Save className="w-4 h-4 text-accent"/>Enregistrer le scan</button>
        <button type="button" className={secondary} disabled={disabled} onClick={()=>void state.cacheAction("load")}>Charger le cache</button>
        <button type="button" className={secondary+" inline-flex items-center gap-gutter-xs"} disabled={disabled} onClick={()=>void state.cacheAction("clear")}><Trash2 className="w-4 h-4"/>Effacer le cache</button>
      </div>
    </div>
    <p className={muted+" text-body-sm"}>Le cache contient uniquement les métadonnées et noms des fichiers, enregistrés localement à votre demande. Relancez une analyse pour rafraîchir le dossier.</p>
    {report?.cached&&<p className="text-light-warning dark:text-dark-warning font-medium text-body-sm">Rapport issu du cache : le disque n’a pas été relu.</p>}
    {state.cacheBusy&&<p role="status" className={muted}>Traitement du cache…</p>}
    {state.cacheMessage&&<p role="status" className="text-light-success dark:text-dark-success">{state.cacheMessage}</p>}
    {state.cacheError&&<StatusError message={state.cacheError}/>}
  </section>;
}
export function NativeScreen({page,theme,toggleTheme,state}:{page:Page;theme:Theme;toggleTheme:()=>void;state:NativeState}) {
  const scanSupported=page==="dashboard"||page==="disques"||page==="explorateur"||page==="treemap"||page==="fichiers-volumineux"||page==="doublons";
  const supported=scanSupported||page==="transfert"||page==="historique"||page==="jeux"||page==="rapports";
  return <div className="flex-1 flex flex-col min-w-0">
    <header className="h-14 px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md">
      <div className="flex items-center gap-gutter-md min-w-0"><h1 className="font-headline text-headline-md">{labels[page]}</h1><span className={"inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant text-label-sm "+muted}>{supported?"Données natives":"Indisponible"}</span></div>
      <div className="flex gap-gutter-sm items-center">
        <button id="theme-toggle" type="button" aria-label="Basculer le thème clair ou sombre" className={secondary+" inline-flex items-center gap-gutter-xs"} onClick={toggleTheme}><Sun className="w-4 h-4 text-accent" aria-hidden="true"/>{theme==="dark"?"Mode clair":"Mode sombre"}</button>
        {(page==="treemap"||page==="fichiers-volumineux")&&state.active&&<button type="button" className={secondary} disabled={state.cancelling} onClick={()=>void state.cancel()}>Annuler l’analyse</button>}
        {page==="disques"?<button type="button" className={button} disabled={state.volumeLoading} onClick={()=>void state.refresh()}><RefreshCw className="w-4 h-4" aria-hidden="true"/>Actualiser</button>:scanSupported?<button type="button" className={button} disabled={state.active||state.choosing||state.cacheBusy||state.duplicateBusy} onClick={()=>void state.choose()}><ScanLine className="w-4 h-4" aria-hidden="true"/>{state.report&&state.report.status!=="running"?"Actualiser le scan":"Analyser un dossier"}</button>:null}
      </div>
    </header>
    <main className="flex-1 p-gutter-xl flex flex-col gap-gutter-xl">
      {scanSupported&&page!=="disques"&&<CachePanel state={state}/>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.scanError&&<StatusError message={state.scanError}/>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.pollError&&<button type="button" className={secondary+" self-start"} onClick={state.retryScan}>Actualiser le rapport</button>}
      {(page==="treemap"||page==="fichiers-volumineux")&&state.active&&!state.report&&<p role="status" className={muted}>Analyse démarrée…</p>}
      {page!=="explorateur"&&state.fileForge.error&&<p role="alert" className="text-light-error dark:text-dark-error">{state.fileForge.error}</p>}
      {page==="dashboard"&&<>{state.volumeError&&<StatusError message={state.volumeError}/>}<StorageDashboardPanels state={state} capacity={<Capacity state={state}/>} volumeCards={(state.volumes??[]).slice(0,6).map(volume=><VolumeCard key={volume.id} volume={volume}/>)}/><ScanPanel state={state} explorer={false}/></>}
      {page==="disques"&&<><NativeVolumeBrowser session={state.volumeBrowser} choose={state.chooseVolume} blocked={state.active||state.choosing||state.duplicateBusy||state.cacheBusy||state.fileForge.busy} showCatalog={false}/><DrivePanel state={state}/></>}
      {page==="explorateur"&&<><NativeVolumeBrowser session={state.volumeBrowser} choose={state.chooseVolume} blocked={state.active||state.choosing||state.duplicateBusy||state.cacheBusy||state.fileForge.busy} showCatalog copyIntentAvailable={Boolean(state.fileForge.api&&state.transfer.available)}/>
      {state.fileForge.selection&&!state.fileForge.busy&&state.transferApi?.fileForgeSearchApi&&typeof state.transferApi.fileForgeSearchApi==="object"&&<NativeFileForgeSearch key={state.fileForge.selection.root_id} api={state.transferApi.fileForgeSearchApi} rootId={state.fileForge.selection.root_id} report={state.report}/>}
      <NativeFileForge session={state.fileForge} copyIntentAvailable={Boolean(state.fileForge.api&&state.transfer.available)}/>{state.fileForge.api&&state.transfer.available&&<NativeTransferCopyPanel transfer={state.transfer} origin="fileforge" blocked={state.fileForge.busy||state.choosing}/>}<StorageTypeLibrary report={state.report}/><ScanPanel state={state} explorer/><NativeFileTable key={state.report?.scan_id??0} state={state}/></>}
      {page==="treemap"&&<NativeTreemap key={state.report?.scan_id??0} report={state.report} fileForge={state.fileForge}/>}
      {page==="fichiers-volumineux"&&<NativeFileTable key={state.report?.scan_id??0} state={state} largeOnly/>}
      {page==="doublons"&&<NativeDuplicates key={state.report?.scan_id??0} state={state}/>}
      {page==="transfert"&&<NativeTransfer api={state.transferApi} transfer={state.transfer}/>}
      {page==="historique"&&<NativeTransferHistory api={state.transferApi}/>}
      {page==="jeux"&&<NativeGames api={state.transferApi}/>}
      {page==="rapports"&&<NativeReports api={state.reportsApi}/>}
      {!supported&&<section className={surface+" p-gutter-xl flex flex-col gap-gutter-md items-center text-center"}><HardDrive className="w-10 h-10 text-accent" aria-hidden="true"/><h2 className="font-headline text-headline-md">Fonctionnalité native non disponible</h2><p className={"text-body-md "+muted}>Ce module est une maquette dans la version web. Aucun résultat fictif n’est affiché dans l’application native.</p><a className={button} href="#/explorateur">Revenir à l’explorateur</a></section>}
    </main>
    <footer className="sticky bottom-0 flex flex-wrap items-center justify-between gap-gutter-sm px-gutter-lg py-gutter-xs border-t border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant" aria-label="État local Storage Suite">
      <span>Mode natif • {state.active?"Analyse en cours":state.report?.cached?"Cache non actualisé":state.report?"Rapport observé":"Aucune analyse sélectionnée"}</span><span>DiskForge Ultimate • actions locales confirmées séparément</span>
    </footer>
  </div>;
}
