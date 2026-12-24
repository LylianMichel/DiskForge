import {ArrowRight,ChartNoAxesCombined,FileText,FolderTree,HardDrive,Layers3,ShieldCheck} from "lucide-react";
import {bytes,type VisualBlock} from "./nativeApi";
import {layoutTreemap} from "./NativeVisualization";
import type {NativeState} from "./useNative";
import {STORAGE_SERIES,storageTone} from "./storageVisuals";
import type {ReactNode} from "react";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const link="flex items-center gap-gutter-xs text-accent text-label-lg underline-offset-2 hover:underline";
const mono="font-mono text-mono-sm tabular-nums";
function PanelTitle({title,description,route,linkLabel}:{title:string;description:string;route?:string;linkLabel?:string}){
  return <header className="flex items-start justify-between gap-gutter-sm flex-wrap"><div><h2 className="font-headline text-headline-md">{title}</h2><p className={muted+" text-body-sm"}>{description}</p></div>{route&&<a href={route} className={link}>{linkLabel??"Voir"}<ArrowRight className="w-4 h-4" aria-hidden="true"/></a>}</header>;
}
function knownPositive(rows:VisualBlock[]){return rows.filter(r=>Number.isSafeInteger(r.logical_bytes)&&r.logical_bytes!>0);}
function totalKnown(rows:VisualBlock[]){const total=rows.reduce((n,r)=>n+(r.logical_bytes??0),0);return Number.isSafeInteger(total)&&total>0?total:null;}
function Distribution({types}:{types:VisualBlock[]}){
  const values=knownPositive(types),total=totalKnown(values);
  const rows=values.slice(0,7);const shown=totalKnown(rows);
  if(!total||shown===null)return <p className={muted+" text-body-sm py-gutter-lg"}>Aucune taille positive connue pour cette répartition.</p>;
  let start=0;
  // Fixed series for a chart of measured type groups, not Smart Library
  // categories inferred from filenames. Additional groups remain an explicit
  // remainder with no invented category or volume.
  const segments=rows.map((r,i)=>{
    const from=start;start+=r.logical_bytes!/total*100;
    return `${STORAGE_SERIES[i]} ${from}% ${Math.min(100,start)}%`;
  });
  const remainder=Math.max(0,total-shown);
  if(remainder>0)segments.push(`#59616C ${Math.min(100,start)}% 100%`);
  return <div className="grid gap-gutter-md sm:grid-cols-[112px_minmax(0,1fr)] items-center">
    <div aria-hidden="true" className="relative w-28 h-28 rounded-full justify-self-center" style={{background:`conic-gradient(${segments.join(",")})`}}><span className="absolute inset-3 rounded-full bg-light-surface-container dark:bg-dark-surface-container flex flex-col items-center justify-center"><span className="font-headline text-title-md">{bytes(total)}</span><span className={muted+" text-label-sm"}>connus</span></span></div>
    <ul className="flex flex-col gap-gutter-xs text-body-sm">
      {rows.map((r,i)=><li className="flex justify-between gap-gutter-sm" key={i}><span className="min-w-0 flex gap-gutter-xs items-center"><span aria-hidden="true" className="shrink-0 w-2 h-2 rounded-sm" style={{backgroundColor:STORAGE_SERIES[i]}}/><span className="truncate" title={r.label}>{r.label}</span></span><span className={mono+" whitespace-nowrap"}>{bytes(r.logical_bytes)}</span></li>)}
      {remainder>0&&<li className="flex justify-between gap-gutter-sm"><span>Autres groupes mesurés</span><span className={mono}>{bytes(remainder)}</span></li>}
      {types.some(t=>t.logical_bytes===null)&&<li className={muted}>Tailles inconnues exclues du graphique.</li>}
    </ul>
  </div>;
}
export function StorageDashboardPanels({state,volumeCards}:{state:NativeState;volumeCards:ReactNode}){
  const report=state.report,terminal=report!==null&&report.status!=="running";
  const folders=terminal?report.visualization?.folders??[]:[];
  const types=terminal?report.visualization?.types??[]:[];
  const rectangles=layoutTreemap(folders);const largest=knownPositive(folders).sort((a,b)=>b.logical_bytes!-a.logical_bytes!).slice(0,6);
  const observed=state.transfer.job;
  return <div className="flex flex-col gap-gutter-md">
    <section className={surface+" p-gutter-md"} aria-label="Raccourcis Storage Suite">
      <div className="flex flex-wrap gap-gutter-sm items-center"><span className={muted+" text-label-sm uppercase me-gutter-xs"}>Centre de commande stockage</span>
      {[["#/disques","Disques",HardDrive],["#/treemap","Cartographie",ChartNoAxesCombined],["#/explorateur","Explorateur",FolderTree],["#/transfert","Transfert",Layers3],["#/rapports","Rapports",FileText]].map(([route,label,Icon])=>{
        const Component=Icon as typeof HardDrive;
        return <a key={String(route)} href={String(route)} className="inline-flex items-center gap-gutter-xs rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-high dark:bg-dark-surface-container-high px-gutter-sm py-gutter-xs text-label-lg"><Component className="w-4 h-4 text-accent" aria-hidden="true"/>{String(label)}</a>;
      })}</div>
    </section>
    <section className="flex flex-col gap-gutter-sm" aria-label="Volumes observés sur le tableau de bord">
      <PanelTitle title="Disques et volumes" description="Capacités déclarées par l’inventaire natif, sans analyse automatique." route="#/disques" linkLabel="Voir les volumes"/>
      {state.volumes===null?<p className={surface+" p-gutter-md "+muted}>{state.volumeLoading?"Lecture de l’inventaire…":"Inventaire indisponible."}</p>:state.volumes.length===0?<p className={surface+" p-gutter-md "+muted}>Aucun volume détecté.</p>:<div className="grid grid-cols-1 lg:grid-cols-2 xl:grid-cols-3 gap-gutter-md">{volumeCards}</div>}{(state.volumes?.length??0)>6&&<p className={muted+" text-body-sm"}>6 premiers volumes sur {state.volumes!.length}. Ouvrez la liste complète.</p>}
    </section>
    <div className="grid grid-cols-1 xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] gap-gutter-md">
      <section className={surface+" p-gutter-md flex flex-col gap-gutter-md"} aria-label="Cartographie synthétique">
        <PanelTitle title="Cartographie proportionnelle" description="Tailles logiques connues dans les groupes de dossiers." route="#/treemap" linkLabel="Ouvrir"/>
        {rectangles.length>0?<a className="relative block min-h-44 h-48 rounded overflow-hidden bg-light-surface-container-low dark:bg-dark-surface-container-low" href="#/treemap" aria-label="Ouvrir la cartographie des dossiers observés">
          {rectangles.map(({block,index,x,y,w,h})=><div key={index} className={"absolute border border-light-outline-variant dark:border-dark-outline-variant rounded-sm overflow-hidden flex flex-col justify-between p-gutter-xs "+storageTone(index)} style={{left:x+"%",top:y+"%",width:w+"%",height:h+"%"}} title={block.label+" : "+bytes(block.logical_bytes)}><span className="text-label-lg truncate">{block.label}</span><span className={mono+" truncate"}>{bytes(block.logical_bytes)}</span></div>)}
        </a>:<div className="min-h-44 grid place-items-center border border-light-outline-variant dark:border-dark-outline-variant rounded text-body-md text-center p-gutter-md"><p className={muted}>{report?.status==="running"?"Analyse en cours.":"Lancez une analyse explicite pour obtenir cette cartographie."}</p></div>}
        {terminal&&<p className={muted+" text-body-sm"}>{report.cached?"Cache local non actualisé. ":""}{report.complete?"Groupes du rapport observé.":"Rapport partiel : aperçu non exhaustif."} Aucun espace récupérable estimé.</p>}
      </section>
      <section className={surface+" p-gutter-md flex flex-col gap-gutter-md"} aria-label="Répartition des types observés">
        <PanelTitle title="Répartition par type" description="Flux principal, tailles logiques connues ; pas une classification automatique des usages." route="#/treemap" linkLabel="Inspecter"/>
        <Distribution types={types}/><p className={muted+" text-body-sm"}>Les couleurs graphiques restent stables lorsque l’accent est personnalisé.</p>
      </section>
    </div>
    <div className="grid grid-cols-1 xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] gap-gutter-md">
      <section className={surface+" p-gutter-md flex flex-col gap-gutter-sm"} aria-label="Groupes de dossiers volumineux">
        <PanelTitle title="Dossiers les plus volumineux" description="Groupes mesurés dans le rapport actuel." route="#/treemap" linkLabel="Voir"/>
        {largest.length>0?<div className="overflow-auto"><table className="w-full text-left text-body-sm"><thead className={muted+" bg-light-surface-container-low dark:bg-dark-surface-container-low"}><tr><th scope="col" className="p-gutter-sm">Groupe</th><th scope="col" className="p-gutter-sm">Taille logique</th></tr></thead><tbody>{largest.map((r,i)=><tr key={i} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="p-gutter-sm break-all">{r.label}</td><td className={"p-gutter-sm "+mono}>{bytes(r.logical_bytes)}</td></tr>)}</tbody></table></div>:<p className={muted+" text-body-sm py-gutter-md"}>Aucune taille de dossier connue dans cette session.</p>}
      </section>
      <section className={surface+" p-gutter-md flex flex-col gap-gutter-sm"} aria-label="Opérations de stockage observées">
        <PanelTitle title="Opérations de stockage" description="État déjà observé par le moteur, jamais de tâche simulée." route="#/historique" linkLabel="Journal"/>
        <div className="flex items-center gap-gutter-sm"><ShieldCheck className="w-5 h-5 text-accent shrink-0" aria-hidden="true"/><p className="text-body-sm">Toute copie conserve sa sélection et sa confirmation séparées.</p></div>
        {observed?<div className="p-gutter-sm bg-light-surface-container-low dark:bg-dark-surface-container-low rounded"><p className="text-label-lg">Transfert #{observed.id} • {observed.status==="published"?"Copie publiée":observed.status==="copying"?"Copie en cours":"État "+observed.status}</p><p className={mono+" "+muted}>{bytes(observed.copied_bytes)} / {bytes(observed.total_bytes)}</p></div>:<p className={muted+" text-body-sm"}>Aucun transfert observé dans cette session. Consultez le journal pour l’historique.</p>}
        <p className={muted+" text-body-sm"}>SyncForge : intégration progressive, aucune synchronisation automatique.</p>
      </section>
    </div>
  </div>;
}
