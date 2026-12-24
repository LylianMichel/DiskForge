import {useEffect,useMemo,useState} from "react";
import {ChevronLeft, ChevronRight, Folder, File, Link2} from "lucide-react";
import {fixtureCatalog,FIXTURE_ROOT,isFileItem,type EntryRef,type FileCatalog,type FileDetailsCatalog,type ListPage} from "./fileForgeCatalog";
import {FileForgeMetadata} from "./FileForgeMetadata";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="px-gutter-sm py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const pageSize=50;
type Outcome={catalog:FileCatalog;requestKey:string;page:ListPage;error?:never}|{catalog:FileCatalog;requestKey:string;page?:never;error:string};

/** Pure renderer, supplied with an explicit read-only adapter. No default
 * fixture here: native consumers cannot accidentally fall back to demo data. */
export function FileForgePagination({catalog,rootId,mode,detailsCatalog}:{catalog:FileCatalog;rootId:string;mode:"fixture"|"native";detailsCatalog?:FileDetailsCatalog}) {
  const activeDetails=detailsCatalog===catalog?detailsCatalog:undefined;
  const [parent,setParent]=useState<EntryRef|null>(null);
  const [offset,setOffset]=useState(0);
  const [selected,setSelected]=useState<EntryRef|null>(null);
  const [detailRevision,setDetailRevision]=useState(0);
  const [retry,setRetry]=useState(0);
  const [outcome,setOutcome]=useState<Outcome|null>(null);
  const requestKey=JSON.stringify([rootId,parent?.root_id,parent?.id,offset,retry]);
  const result=outcome?.catalog===catalog&&outcome.requestKey===requestKey?outcome:null;
  useEffect(()=>{
    let active=true;
    const request={root_id:rootId,parent:parent?.root_id===rootId?parent:null,offset,limit:pageSize};
    void Promise.resolve().then(()=>catalog.list(request)).then(page=>{
      if(!Number.isSafeInteger(page.total)||page.total<0||page.offset!==offset||page.items.length>pageSize||page.items.length>Math.max(0,page.total-offset)||page.items.some(item=>!isFileItem(item,rootId)) || new Set(page.items.map(item=>item.entry_ref.id)).size!==page.items.length) throw new Error("Page incohérente.");
      if(active)setOutcome({catalog,requestKey,page});
    }).catch(()=>{
      if(active)setOutcome({catalog,requestKey,error:"Dossier inaccessible ou données indisponibles."});
    });
    return()=>{active=false;};
  },[catalog,rootId,parent,offset,retry,requestKey]);
  const enter=(ref:EntryRef|null)=>{setParent(ref);setSelected(null);setDetailRevision(v=>v+1);setOffset(0);setRetry(v=>v+1);};
  const page=result?.page;
  return <section className={surface+" flex flex-col gap-gutter-md p-gutter-md"} aria-label="FileForge navigation">
    <header className="flex items-start justify-between gap-gutter-md flex-wrap">
      <div><h2 className="font-headline text-headline-md">Navigation FileForge</h2><p className={muted+" text-body-sm"}>{mode==="fixture"?"Données fictives • aucune lecture du disque":"Navigation locale • lecture seule"}</p></div>
      <button type="button" className={button} disabled={!parent} onClick={()=>enter(null)}>Revenir à la racine</button>
    </header>
    <FileForgeMetadata catalog={activeDetails} rootId={rootId} parent={parent?.root_id===rootId?parent:null} selected={selected?.root_id===rootId?selected:null} onNavigate={enter} revision={detailRevision}/>
    {!result&&<p role="status" aria-busy="true">Chargement…</p>}
    {result?.error&&<div role="alert" className="p-gutter-md rounded border border-light-error dark:border-dark-error"><p>{result.error}</p><button className={button} type="button" onClick={()=>setRetry(v=>v+1)}>Réessayer</button></div>}
    {page&&<>
      {page.items.length===0&&<p role="status">Aucune entrée disponible sur cette page.</p>}
      <div className="overflow-auto"><table className="w-full text-left text-body-sm">
        <thead className={muted+" text-label-sm"}><tr><th scope="col" className="p-gutter-sm">Nom affiché</th><th scope="col" className="p-gutter-sm">Type</th><th scope="col" className="p-gutter-sm">Taille logique</th><th scope="col" className="p-gutter-sm">Métadonnées</th></tr></thead>
        <tbody>{page.items.map(item=><tr data-fileforge-row="" key={item.entry_ref.id} className="border-t border-light-outline-variant dark:border-dark-outline-variant">
          <td className="p-gutter-sm break-all">{item.kind==="directory"?<button type="button" className="text-accent flex items-center gap-gutter-sm text-left focus-visible:ring-2 focus-visible:ring-accent" onClick={()=>enter(item.entry_ref)}><Folder aria-hidden="true" className="w-4 h-4 shrink-0"/>{item.display_path}</button>:<span className="flex items-center gap-gutter-sm">{item.kind==="symlink"?<Link2 aria-hidden="true" className="w-4 h-4"/>:<File aria-hidden="true" className="w-4 h-4"/>}{item.display_path}</span>}</td>
          <td className="p-gutter-sm">{item.kind==="directory"?"Dossier":item.kind==="file"?"Fichier":item.kind==="symlink"?"Lien non suivi":"Autre"}</td>
          <td className="p-gutter-sm font-mono">{item.size_bytes===null?"Indisponible":item.size_bytes.toLocaleString("fr-FR")+" octets"}</td>
          <td className="p-gutter-sm"><button type="button" data-fileforge-details={item.entry_ref.id} className={button} disabled={!activeDetails} aria-label={"Métadonnées de l’entrée "+item.entry_ref.id} onClick={()=>{setSelected(item.entry_ref);setDetailRevision(v=>v+1);}}>Détails</button></td>
        </tr>)}</tbody>
      </table></div>
      <footer className="flex justify-between items-center flex-wrap gap-gutter-sm">
        <span role="status" className={muted+" text-body-sm"}>{page.items.length?offset+1:0}–{offset+page.items.length} / {page.total} entrées</span>
        <div className="flex items-center gap-gutter-sm">
          <button type="button" className={button+" inline-flex items-center gap-gutter-xs"} disabled={offset===0} onClick={()=>{setSelected(null);setDetailRevision(v=>v+1);setOffset(v=>Math.max(0,v-pageSize));}}><ChevronLeft className="w-4 h-4" aria-hidden="true"/>Précédent</button>
          <button type="button" className={button+" inline-flex items-center gap-gutter-xs"} disabled={offset+pageSize>=page.total} onClick={()=>{setSelected(null);setDetailRevision(v=>v+1);setOffset(v=>v+pageSize);}}>Suivant<ChevronRight className="w-4 h-4" aria-hidden="true"/></button>
        </div>
      </footer>
    </>}
  </section>;
}
export function FileForgePaginationDemo() {
  const catalog=useMemo(()=>fixtureCatalog(),[]);
  return <FileForgePagination catalog={catalog} rootId={FIXTURE_ROOT} mode="fixture" detailsCatalog={catalog}/>;
}
