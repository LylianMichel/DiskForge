import {useEffect,useState,type ReactNode} from "react";
import {ChevronRight,Info} from "lucide-react";
import {isEntryRef,validateBreadcrumb,validateMetadata,type EntryRef,type FileDetailsCatalog,type BreadcrumbItem,type DisplayMetadata} from "./fileForgeCatalog";

const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="text-accent rounded-sm px-gutter-xs min-h-6 min-w-6 max-w-full text-left whitespace-normal [overflow-wrap:anywhere] focus-visible:ring-2 focus-visible:ring-accent";
type ReadResult<T>={adapter:FileDetailsCatalog;key:string;value:T;error?:never}|{adapter:FileDetailsCatalog;key:string;error:true;value?:never};
export function FileForgeMetadata({catalog,rootId,parent,selected,onNavigate,revision=0,children,observedPath}:{catalog?:FileDetailsCatalog;rootId:string;parent:EntryRef|null;selected:EntryRef|null;onNavigate:(ref:EntryRef|null)=>void;revision?:number;children?:ReactNode;observedPath?:string}) {
  const parentKey=JSON.stringify([rootId,parent?.root_id,parent?.id,revision]);
  const selectedKey=JSON.stringify([rootId,selected?.root_id,selected?.id,revision]);
  const [trail,setTrail]=useState<ReadResult<BreadcrumbItem[]>|null>(null);
  const [metadata,setMetadata]=useState<ReadResult<DisplayMetadata>|null>(null);
  const latestTrail=trail&&trail.adapter===catalog&&trail.key===parentKey?trail:null;
  const latestMetadata=metadata&&metadata.adapter===catalog&&metadata.key===selectedKey?metadata:null;
  useEffect(()=>{
    if(!catalog)return;
    let active=true;
    const adapter=catalog;
    void Promise.resolve().then(()=>adapter.breadcrumb(rootId,parent)).then(value=>{
      const checked=validateBreadcrumb(value,rootId,parent);
      if(active)setTrail({adapter,key:parentKey,value:checked});
    }).catch(()=>{if(active)setTrail({adapter,key:parentKey,error:true});});
    return()=>{active=false;};
  },[catalog,rootId,parent,parentKey]);
  useEffect(()=>{
    if(!catalog||selected===null||!isEntryRef(selected,rootId))return;
    let active=true;
    const adapter=catalog,ref=selected;
    void Promise.resolve().then(()=>adapter.inspect(ref)).then(value=>{
      const checked=validateMetadata(value,ref);
      if(active)setMetadata({adapter,key:selectedKey,value:checked});
    }).catch(()=>{if(active)setMetadata({adapter,key:selectedKey,error:true});});
    return()=>{active=false;};
  },[catalog,rootId,selected,selectedKey]);
  const m=selected!==null?latestMetadata?.value:undefined;
  const typeName=m?.kind==="directory"?"Dossier":m?.kind==="file"?"Fichier":m?.kind==="symlink"?"Lien non suivi":"Autre";
  const candidateDate=m?.modified_unix_seconds===null||m?.modified_unix_seconds===undefined?null:new Date(m.modified_unix_seconds*1000);
  // validateMetadata already rejects values beyond the ECMAScript Date range;
  // keep this presentation guard as defense in depth.
  const date=candidateDate!==null&&Number.isFinite(candidateDate.getTime())?candidateDate:null;
  // Keep the live nodes mounted across asynchronous reads. Announcements are
  // derived only from the same validated, current-generation DTO used on screen.
  // Errors already have a separate role=alert; avoid announcing them twice.
  const trailMessage=!catalog||latestTrail?.error?"":!latestTrail?"Chargement du fil d’Ariane…":"Fil d’Ariane disponible : "+latestTrail.value[latestTrail.value.length-1].label+".";
  const metadataMessage=!catalog||selected===null||!isEntryRef(selected,rootId)||latestMetadata?.error?"":!m?"Chargement des métadonnées…":"Métadonnées disponibles pour "+m.label+".";
  return <section aria-label="Métadonnées et fil d’Ariane" className="flex flex-col gap-gutter-sm">
    <nav aria-label="Fil d’Ariane FileForge" className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-sm">
      <p role="status" aria-live="polite" aria-atomic="true" className="sr-only">{trailMessage}</p>
      {!catalog?<p className={muted}>Fil d’Ariane indisponible.</p>:!latestTrail?<p>Chargement du fil d’Ariane…</p>:latestTrail.error?<p role="alert">Fil d’Ariane indisponible.</p>:<ol className="flex flex-wrap items-center gap-gutter-xs">{latestTrail.value.map((crumb,i)=><li className="flex items-center gap-gutter-xs min-w-0 max-w-full" key={crumb.entry_ref?.id??"root"}>{i>0&&<ChevronRight aria-hidden="true" className="w-4 h-4 shrink-0"/>}{i===latestTrail.value.length-1?<span aria-current="location" className="min-w-0 [overflow-wrap:anywhere]">{crumb.label}</span>:<button type="button" className={button} onClick={()=>onNavigate(crumb.entry_ref)}>{crumb.label}</button>}</li>)}</ol>}
    </nav>
    <div className={children?"fileforge-catalog-body":""}>
    {children&&<div className="min-w-0" aria-label="Catalogue FileForge">{children}</div>}
    <aside aria-label="Détails de l’entrée" className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md">
      <h3 className="font-title text-title-md flex items-center gap-gutter-xs"><Info aria-hidden="true" className="w-4 h-4 text-accent"/>Métadonnées</h3>
      <p role="status" aria-live="polite" aria-atomic="true" className="sr-only">{metadataMessage}</p>
      {!catalog?<p className={muted}>Métadonnées indisponibles.</p>:selected===null?<p className={muted}>Sélectionnez une entrée pour consulter ses métadonnées.</p>:!isEntryRef(selected,rootId)||latestMetadata?.error?<p role="alert">Métadonnées indisponibles.</p>:!m?<p>Chargement des métadonnées…</p>:<dl className="grid grid-cols-2 gap-gutter-xs text-body-sm">
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>Nom</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{m.label}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>Type</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{typeName}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>Taille logique</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{m.size_bytes===null?"Indisponible":m.size_bytes.toLocaleString("fr-FR")+" octets"}</dd>
        <dt className={muted+" min-w-0 [overflow-wrap:anywhere]"}>Modification (UTC)</dt><dd className="min-w-0 [overflow-wrap:anywhere]">{date?<time dateTime={date.toISOString()}>{date.toISOString()}</time>:"Indisponible"}</dd>
      </dl>}
      {selected!==null&&isEntryRef(selected,rootId)&&observedPath!==undefined&&<div className="mt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant pt-gutter-sm text-body-sm">
        <p className={muted}>Chemin observé dans cette page</p>
        <p data-fileforge-observed-path="" className="min-w-0 [overflow-wrap:anywhere]">{observedPath}</p>
      </div>}
    </aside>
    </div>
  </section>;
}
