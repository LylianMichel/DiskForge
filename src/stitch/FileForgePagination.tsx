import { FileForgeEditControls, type EditControls } from "./FileForgeEditControls";
import {useEffect,useLayoutEffect,useMemo,useRef,useState,type PointerEvent,type MouseEvent} from "react";
import {ChevronLeft, ChevronRight, Folder, File, Link2} from "lucide-react";
import {fixtureCatalog,FIXTURE_ROOT,isEntryRef,isFileItem,type EntryRef,type FileCatalog,type FileDetailsCatalog,type FileItem,type ListPage} from "./fileForgeCatalog";
import {displayedEntries,entryName,pageRecommendations,type LibraryFilter,type PageSort} from "./fileForgeIntelligence";
import {FileForgeMetadata} from "./FileForgeMetadata";
import { checkPaneSession,MAX_SESSION_FAVORITES,type FileForgePaneSession } from "./fileForgeResumeApi";
import {FileForgePresentation,navigateFileForgeEntries,type FileForgeViewMode} from "./fileforge/FileForgePresentation";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="min-h-6 min-w-6 max-w-full px-gutter-sm py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent [overflow-wrap:anywhere]";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const pageSize=50;
type CopyIntentControls={start(event:PointerEvent<HTMLButtonElement>):void;choose(event:MouseEvent<HTMLButtonElement>):void};
const MAX_VISITS=64;
const sameRef=(left:EntryRef|null,right:EntryRef|null)=>left===null?right===null:right!==null&&left.root_id===right.root_id&&left.id===right.id;
type Visit={entries:(EntryRef|null)[];cursor:number};
type Navigation={kind:"visit";ref:EntryRef|null}|{kind:"history";ref:EntryRef|null;cursor:number};
const catalogKeys=new WeakMap<FileCatalog,number>();
let lastCatalogKey=0;
function catalogKey(catalog:FileCatalog){
  let key=catalogKeys.get(catalog);
  if(key===undefined){key=++lastCatalogKey;catalogKeys.set(catalog,key);}
  return key;
}
/** A fresh origin in the same catalogue also starts a fresh navigation scope. */
export function fileForgeScopeKey(catalog:FileCatalog,rootId:string,mode:"fixture"|"native",initialParent:EntryRef|null=null){
  const origin=isEntryRef(initialParent,rootId)?initialParent.id:null;
  return JSON.stringify([catalogKey(catalog),rootId,mode,origin]);
}
type PaginationProps={catalog:FileCatalog;rootId:string;mode:"fixture"|"native";detailsCatalog?:FileDetailsCatalog;initialParent?:EntryRef|null;edits?:EditControls;copyIntent?:CopyIntentControls;viewMode?:FileForgeViewMode;onViewModeChange?:(mode:FileForgeViewMode)=>void;initialSession?:FileForgePaneSession;onSessionChange?:(value:FileForgePaneSession|null)=>void};
type Outcome={catalog:FileCatalog;requestKey:string;page:ListPage;error?:never}|{catalog:FileCatalog;requestKey:string;page?:never;error:string};

/** Pure renderer, supplied with an explicit read-only adapter. No default
 * fixture here: native consumers cannot accidentally fall back to demo data. */
export function FileForgePagination(props:PaginationProps) {
  // A replaced catalogue, root or mode revokes old references even when IDs coincide.
  return <ScopedPagination key={fileForgeScopeKey(props.catalog,props.rootId,props.mode,props.initialParent)} {...props}/>;
}
function ScopedPagination({catalog,rootId,mode,detailsCatalog,initialParent=null,edits,copyIntent,viewMode,onViewModeChange,initialSession,onSessionChange}:PaginationProps) {
  const activeDetails=detailsCatalog===catalog?detailsCatalog:undefined;
  const [restored]=useState(()=>initialSession?checkPaneSession(initialSession,rootId):null);
  const [initialRef]=useState<EntryRef|null>(()=>restored?restored.history[restored.cursor]:isEntryRef(initialParent,rootId)?initialParent:null);
  const [history,setHistory]=useState<Visit|null>(()=>restored?{entries:restored.history,cursor:restored.cursor}:null);
  // Restored history supplies locations, but a page must load before it can be a recovery target.
  const [hasValidatedVisit,setHasValidatedVisit]=useState(false);
  const [navigation,setNavigation]=useState<Navigation|null>(null);
  // Only a freshly validated listing commits a cursor. While loading or after
  // a refusal, the old listing is never exposed as an authority.
  const committed=history===null?initialRef:history.entries[history.cursor];
  const parent=navigation===null?committed:navigation.ref;
  const heading=useRef<HTMLHeadingElement>(null);
  const [offset,setOffset]=useState(0);
  const [query,setQuery]=useState("");
  const [library,setLibrary]=useState<LibraryFilter>("all");
  const [sort,setSort]=useState<PageSort>("original");
  // Restored favorites are fresh, revalidated references, not persisted
  // names. A human-readable label is recovered only from a listed page.
  const [favorites,setFavorites]=useState<{entry_ref:EntryRef;label:string}[]>(()=>restored?restored.favorites.map((entry_ref,index)=>({entry_ref,label:"Favori "+(index+1)})):[]);
  const scopedFavorites=favorites.filter(item=>item.entry_ref.root_id===rootId);
  const favoriteSelected=(ref:EntryRef)=>scopedFavorites.some(f=>sameRef(f.entry_ref,ref));
  const removeFavorite=(ref:EntryRef)=>setFavorites(values=>values.filter(item=>!sameRef(item.entry_ref,ref)));
  const toggleFavorite=(item:FileItem)=>setFavorites(values=>{
    if(values.some(old=>sameRef(old.entry_ref,item.entry_ref)))return values.filter(old=>!sameRef(old.entry_ref,item.entry_ref));
    if(item.kind!=="directory"||values.length>=MAX_SESSION_FAVORITES)return values;
    return [...values,{entry_ref:item.entry_ref,label:entryName(item)}];
  });
  const [localMode,setLocalMode]=useState<FileForgeViewMode>("list");
  const presentationMode=viewMode??localMode;
  const setPresentationMode=(mode:FileForgeViewMode)=>{setLocalMode(mode);onViewModeChange?.(mode);};
  const [selected,setSelected]=useState<EntryRef|null>(null);
  const [detailRevision,setDetailRevision]=useState(0);
  const [retry,setRetry]=useState(0);
  const intentRevision=useRef(0);
  const renew=()=>setRetry(++intentRevision.current);
  const [outcome,setOutcome]=useState<Outcome|null>(null);
  const requestKey=JSON.stringify([rootId,parent?.root_id,parent?.id,offset,retry]);
  const result=outcome?.catalog===catalog&&outcome.requestKey===requestKey?outcome:null;
  useEffect(()=>{
    let active=true;
    const request={root_id:rootId,parent:parent?.root_id===rootId?parent:null,offset,limit:pageSize};
    void Promise.resolve().then(()=>catalog.list(request)).then(page=>{
      if(!Number.isSafeInteger(page.total)||page.total<0||page.offset!==offset||!Number.isSafeInteger(offset)||offset<0||!Array.isArray(page.items)||page.items.length!==Math.min(pageSize,Math.max(0,page.total-offset))||page.items.some(item=>!isFileItem(item,rootId)) || new Set(page.items.map(item=>item.entry_ref.id)).size!==page.items.length) throw new Error("Page incohérente.");
      if(active&&intentRevision.current===retry){
        setOutcome({catalog,requestKey,page});
        setHasValidatedVisit(true);
        setHistory(previous=>{
          if(navigation?.kind==="history"&&previous&&sameRef(previous.entries[navigation.cursor],parent))return {...previous,cursor:navigation.cursor};
          if(!previous)return {entries:[parent],cursor:0};
          if(sameRef(previous.entries[previous.cursor],parent))return previous;
          const entries=[...previous.entries.slice(0,previous.cursor+1),parent].slice(-MAX_VISITS);
          return {entries,cursor:entries.length-1};
        });
        setFavorites(values=>{
          let changed=false;
          const next=values.map(favorite=>{
            const observed=page.items.find(item=>item.kind==="directory"&&sameRef(item.entry_ref,favorite.entry_ref));
            if(!observed||favorite.label===entryName(observed))return favorite;
            changed=true;return {...favorite,label:entryName(observed)};
          });
          return changed?next:values;
        });
        setNavigation(null);
      }
    }).catch(()=>{
      if(active&&intentRevision.current===retry)setOutcome({catalog,requestKey,error:"Dossier inaccessible ou données indisponibles."});
    });
    return()=>{active=false;};
  },[catalog,requestKey]);
  // Publish only a committed, current listing. A pending/error/replaced
  // page or unmounted pane never supplies a snapshot to the explicit save.
  useLayoutEffect(()=>{
    if(!onSessionChange)return;
    const value=result?.page&&navigation===null&&history
      ?{history:[...history.entries],cursor:history.cursor,favorites:scopedFavorites.map(item=>item.entry_ref)}:null;
    onSessionChange(value);
    return()=>onSessionChange(null);
  },[onSessionChange,result,navigation,history,favorites]);
  const startNavigation=(next:Navigation)=>{
    if(next.ref!==null&&!isEntryRef(next.ref,rootId))return;
    // Explicit navigation can remove the focused row or disable a control.
    // Move focus before the request; an async reply must never steal it back.
    heading.current?.focus();
    setNavigation(next);setQuery("");setLibrary("all");setSelected(null);setDetailRevision(v=>v+1);setOffset(0);renew();
  };
  const enter=(ref:EntryRef|null)=>startNavigation({kind:"visit",ref});
  const moveHistory=(step:number)=>{
    if(!history)return;
    const cursor=history.cursor+step;
    if(cursor>=0&&cursor<history.entries.length)startNavigation({kind:"history",ref:history.entries[cursor],cursor});
  };
  const returnToLastVisit=()=>{
    if(history)startNavigation({kind:"history",ref:history.entries[history.cursor],cursor:history.cursor});
  };
  const changePage=(step:number)=>{
    // The pagination controls unmount during a fresh listing. Move focus
    // before that happens, and never steal it back when the async reply arrives.
    heading.current?.focus();
    setSelected(null);setDetailRevision(v=>v+1);
    setOffset(v=>Math.max(0,v+step*pageSize));renew();
  };
  const page=result?.page;
  const visible=page?displayedEntries(page.items,query,library,sort):[];
  const filteredEmpty=!!page&&page.items.length>0&&visible.length===0;
  const recommendations=mode==="native"&&page?pageRecommendations(page.items):[];
  // Both projections use exactly the same validated page and capabilities.
  const grid=presentationMode==="grid";
  const inspect=(ref:EntryRef)=>{setSelected(ref);setDetailRevision(v=>v+1);};
  const selectedEntry=visible.find(item=>item.entry_ref.id===selected?.id&&item.entry_ref.root_id===selected?.root_id)??null;
  const selectedIndex=selectedEntry?visible.indexOf(selectedEntry):0;
  const secondaryActions=(item:FileItem)=><>
    {item.kind==="directory"&&<button type="button" className={button} aria-label={"Favori "+entryName(item)} aria-pressed={favoriteSelected(item.entry_ref)} disabled={!favoriteSelected(item.entry_ref)&&scopedFavorites.length>=MAX_SESSION_FAVORITES} onClick={()=>toggleFavorite(item)}>★</button>}
    {mode==="native"&&copyIntent&&item.kind==="file"&&<button type="button" className={button+" cursor-grab active:cursor-grabbing touch-none select-none"} data-copy-intent-source="" draggable={false} onPointerDown={copyIntent.start} onClick={copyIntent.choose} aria-label={"Marquer une intention de copie : "+entryName(item)}>Intention de copie</button>}
  </>;
  return <section className={surface+" min-w-0 flex flex-col gap-gutter-md p-gutter-md"} aria-label="FileForge navigation">
    <header className="flex items-start justify-between gap-gutter-md flex-wrap">
      <div><h2 ref={heading} tabIndex={-1} className="font-headline text-headline-md focus-visible:ring-2 focus-visible:ring-accent">Navigation FileForge</h2><p className={muted+" text-body-sm"}>{mode==="fixture"?"Données fictives • aucune lecture du disque":"Navigation locale • lecture seule"}</p></div>
      <div className="flex flex-wrap gap-gutter-xs">
      {<div role="group" aria-label="Mode d’affichage FileForge" className="flex gap-gutter-xs">
        <button type="button" className={button+(presentationMode==="list"?" bg-light-primary-container dark:bg-dark-primary-container":"")} aria-pressed={presentationMode==="list"} onClick={()=>setPresentationMode("list")}>Liste</button>
        <button type="button" className={button+(presentationMode==="grid"?" bg-light-primary-container dark:bg-dark-primary-container":"")} aria-pressed={presentationMode==="grid"} onClick={()=>setPresentationMode("grid")}>Grille</button>
      </div>}
      <div role="group" aria-label="Historique des dossiers" className="flex flex-wrap gap-gutter-xs">
        <button type="button" className={button} disabled={!history||history.cursor===0||(restored!==null&&!result)} onClick={()=>moveHistory(-1)}><ChevronLeft aria-hidden="true" className="w-4 h-4 inline"/>Dossier précédent</button>
        <button type="button" className={button} disabled={!history||history.cursor===history.entries.length-1||(restored!==null&&!result)} onClick={()=>moveHistory(1)}>Dossier suivant<ChevronRight aria-hidden="true" className="w-4 h-4 inline"/></button>
      </div>
      <button type="button" className={button} disabled={!parent} onClick={()=>enter(null)}>Revenir à la racine</button>
      </div>
    </header>
    <div className="flex flex-col gap-gutter-xs">
      <div className="flex flex-wrap gap-gutter-sm">
        <label className="flex flex-col gap-gutter-xs">Filtrer cette page<input className="fileforge-search" value={query} onChange={event=>setQuery(event.target.value)} type="search" placeholder="Nom ou chemin observé"/></label>
        <label className="flex flex-col gap-gutter-xs">Trier cette page<select className="fileforge-select" value={sort} onChange={event=>setSort(event.target.value as PageSort)}><option value="original">Ordre du catalogue</option><option value="name">Nom</option><option value="size">Taille décroissante</option></select></label>
        <label className="flex flex-col gap-gutter-xs">Bibliothèques repérées<select className="fileforge-select" value={library} onChange={event=>setLibrary(event.target.value as LibraryFilter)}><option value="all">Toutes</option><option value="games">Jeux (indices)</option><option value="projects">Projets (indices)</option><option value="documents">Documents</option><option value="large">Fichiers ≥ 1 Gio</option></select></label>
      </div>
      <p className={muted+" text-body-sm"}>Filtrage instantané des seules entrées déjà affichées sur cette page, pas de recherche récursive. Les bibliothèques sont des indices fondés sur leurs noms, extensions et tailles observées.</p>
      {page&&<p role="status">{visible.length} résultat(s) sur {page.items.length} entrées de la page.</p>}
      {scopedFavorites.length>0&&<div role="group" aria-label="Favoris de la session" className="flex flex-wrap gap-gutter-xs">{scopedFavorites.map(item=><span key={item.entry_ref.id} className="inline-flex gap-gutter-xs"><button className={button} type="button" onClick={()=>enter(item.entry_ref)}>{item.label}</button><button className={button} type="button" aria-label={"Retirer le favori "+item.label} onClick={event=>{if(document.activeElement===event.currentTarget)heading.current?.focus();removeFavorite(item.entry_ref);}}>×</button></span>)}</div>}
    </div>
    {!result&&<p role="status" aria-busy="true">Chargement…</p>}
    {result?.error&&<div role="alert" className="p-gutter-md rounded border border-light-error dark:border-dark-error"><p>{result.error}</p><button className={button} type="button" onClick={()=>{heading.current?.focus();renew();}}>Réessayer</button>{hasValidatedVisit&&history&&<button className={button} type="button" onClick={returnToLastVisit}>Revenir au dernier dossier validé</button>}</div>}
    {page&&<>
      <FileForgeMetadata catalog={activeDetails} rootId={rootId} parent={parent?.root_id===rootId?parent:null} selected={selectedEntry?.entry_ref??null} onNavigate={enter} revision={detailRevision} observedPath={selectedEntry?.display_path}>
      {!grid&&visible.length===0&&<p role="status">{filteredEmpty?"Aucune entrée ne correspond aux filtres de cette page.":"Aucune entrée disponible sur cette page."}</p>}
      {grid?<FileForgePresentation state={{kind:"ready",items:visible}} filteredEmpty={filteredEmpty} mode="grid" onModeChange={setPresentationMode} showModePicker={false} selectedRef={selected} onSelect={inspect} onEnter={enter} onInspect={activeDetails?inspect:undefined} provenance={mode} renderActions={secondaryActions}/>:<div className="min-w-0 overflow-auto"><table className="fileforge-list-table w-full table-fixed text-left text-body-sm">
        <thead className={muted+" text-label-sm"}><tr><th scope="col" className="p-gutter-sm">Nom affiché</th><th scope="col" className="fileforge-list-wide-meta p-gutter-sm">Type</th><th scope="col" className="fileforge-list-wide-meta p-gutter-sm">Taille logique</th><th scope="col" className="p-gutter-sm">Métadonnées</th></tr></thead>
        <tbody>{visible.map((item,index)=>{
          const isSelected=selected?.root_id===item.entry_ref.root_id&&selected?.id===item.entry_ref.id;
          const Icon=item.kind==="directory"?Folder:item.kind==="symlink"?Link2:File;
          const kind=item.kind==="directory"?"Dossier":item.kind==="file"?"Fichier":item.kind==="symlink"?"Lien non suivi":"Autre";
          const size=item.size_bytes===null?"Indisponible":item.size_bytes.toLocaleString("fr-FR")+" octets";
          return <tr data-fileforge-row="" key={item.entry_ref.id} className={"border-t border-light-outline-variant dark:border-dark-outline-variant"+(isSelected?" bg-light-primary-container dark:bg-dark-primary-container text-light-on-primary-container dark:text-dark-on-primary-container":"")}>
            <td className="p-gutter-sm min-w-0 [overflow-wrap:anywhere]">
              <button type="button" title={item.display_path} aria-label={(item.kind==="directory"?"Ouvrir le dossier ":"Sélectionner ")+item.display_path} aria-pressed={item.kind==="directory"?undefined:isSelected} data-fileforge-list-item="" tabIndex={index===selectedIndex?0:-1} className={"min-h-6 min-w-6 w-full flex items-center gap-gutter-xs rounded text-left focus-visible:ring-2 focus-visible:ring-accent "+(item.kind==="directory"&&!isSelected?"text-accent":"")} onKeyDown={event=>navigateFileForgeEntries(event,index,visible,"tbody","[data-fileforge-list-item]",entry=>inspect(entry.entry_ref))} onClick={()=>item.kind==="directory"?enter(item.entry_ref):inspect(item.entry_ref)}>
                <Icon aria-hidden="true" className="w-4 h-4 shrink-0"/><span data-fileforge-name="" className="min-w-0 font-semibold [overflow-wrap:anywhere]">{entryName(item)}</span>
              </button>
              <span className={"fileforge-list-compact-meta text-body-sm [overflow-wrap:anywhere] "+(isSelected?"":muted)}>{kind} • {size}</span>
            </td>
            <td className="fileforge-list-wide-meta p-gutter-sm [overflow-wrap:anywhere]">{kind}</td>
            <td className="fileforge-list-wide-meta p-gutter-sm font-mono [overflow-wrap:anywhere]">{size}</td>
            <td className="p-gutter-sm"><div className="flex flex-wrap gap-gutter-xs"><button type="button" data-fileforge-details={item.entry_ref.id} aria-pressed={isSelected} className={button} disabled={!activeDetails} aria-label={"Détails de l’entrée "+item.display_path} onClick={()=>inspect(item.entry_ref)}>Détails</button>{secondaryActions(item)}</div></td>
          </tr>;
        })}</tbody>
      </table></div>}
      </FileForgeMetadata>
      <footer className="flex justify-between items-center flex-wrap gap-gutter-sm">
        <span role="status" className={muted+" text-body-sm"}>{page.items.length?offset+1:0}–{offset+page.items.length} / {page.total} entrées</span>
        <div className="flex items-center gap-gutter-sm">
          <button type="button" className={button+" inline-flex items-center gap-gutter-xs"} disabled={offset===0} onClick={()=>changePage(-1)}><ChevronLeft className="w-4 h-4" aria-hidden="true"/>Précédent</button>
          <button type="button" className={button+" inline-flex items-center gap-gutter-xs"} disabled={offset+pageSize>=page.total} onClick={()=>changePage(1)}>Suivant<ChevronRight className="w-4 h-4" aria-hidden="true"/></button>
        </div>
      </footer>
    </>}
    {mode==="native"&&recommendations.length>0&&<section aria-label="Recommandations de vérification" className={surface+" p-gutter-md"}>
      <h3 className="font-headline text-title-md">À examiner • fichiers volumineux observés</h3>
      <p className={muted+" text-body-sm"}>Risque : usage et impact inconnus. Taille logique observée, espace récupérable non estimable. Aucune action automatique ni suppression.</p>
      <ul>{recommendations.map(item=><li key={item.entry_ref.id} className="break-all">{entryName(item)} — {item.size_bytes?.toLocaleString("fr-FR")} octets</li>)}</ul>
    </section>}
    {mode==="native"&&edits&&page&&<FileForgeEditControls controls={edits} rootId={rootId} parent={parent?.root_id===rootId?parent:null} selected={selectedEntry}/>}
  </section>;
}
export function FileForgePaginationDemo() {
  const catalog=useMemo(()=>fixtureCatalog(),[]);
  return <FileForgePagination catalog={catalog} rootId={FIXTURE_ROOT} mode="fixture" detailsCatalog={catalog}/>;
}
