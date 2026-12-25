import {useEffect,useId,useRef,useState} from "react";
import {CATALOG_PAGE_SIZE,decodeCatalogResponse,normalizedCatalogQuery,type CatalogRequest,type HomeCloudCatalogAdapter,type HomeCloudCatalogState} from "./homeCloudCatalogState";
export type {HomeCloudCatalogItem,HomeCloudCatalogState} from "./homeCloudCatalogState";

const panel="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="px-gutter-sm py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
type Props=Readonly<{query:string;state:HomeCloudCatalogState;onQueryChange:(query:string)=>void;onSearch:()=>void;onPage:(offset:number,revision:number)=>void}>;
const notices={idle:"Saisissez un terme ou lancez une recherche vide pour lister ce dossier.",loading:"Chargement du catalogue…",invalid:"Recherche refusée : 64 caractères ASCII maximum (lettres, chiffres, espaces, points, tirets et soulignés).",offline:"Volume distant indisponible.",refused:"Accès refusé.",stale:"Catalogue modifié. Relancer la recherche.",unavailable:"Catalogue indisponible."} as const;

/** Dormant presentation. No transport, native invocation or default data. */
export function HomeCloudCatalogPreview({query,state,onQueryChange,onSearch,onPage}:Props){
  const searchId=useId(),hintId=useId();
  const heading=useRef<HTMLHeadingElement>(null),navigation=useRef<HTMLElement>(null),focusAfterPage=useRef(false);
  useEffect(()=>{
    if(!focusAfterPage.current||state.kind==="loading")return;
    focusAfterPage.current=false;
    const focused=document.activeElement;
    if(focused===document.body||navigation.current?.contains(focused))heading.current?.focus();
  },[state]);
  const page=state.kind==="page"?state:null;
  const choose=(offset:number)=>{if(!page)return;focusAfterPage.current=true;onPage(offset,page.revision);};
  return <section aria-label="Catalogue HomeCloud" className={panel+" min-w-0 p-gutter-md flex flex-col gap-gutter-md"}>
    <header><h2 ref={heading} tabIndex={-1} className="font-headline text-headline-md focus-visible:ring-2 focus-visible:ring-accent">Catalogue HomeCloud</h2>
      <p className={muted+" text-body-sm"}>Prévisualisation locale, module distant désactivé.</p></header>
    <form className="flex flex-col gap-gutter-xs" onSubmit={event=>{event.preventDefault();onSearch();}}>
      <label htmlFor={searchId} className="text-label-lg">Rechercher dans ce dossier</label>
      <div className="flex flex-wrap gap-gutter-sm items-center min-w-0">
        <input id={searchId} className="fileforge-search min-w-0 flex-1" type="search" maxLength={64} value={query} aria-describedby={hintId} aria-invalid={state.kind==="invalid"||undefined} onChange={event=>onQueryChange(event.currentTarget.value)} />
        <button type="submit" className={button}>Rechercher</button>
      </div>
      <p id={hintId} className={muted+" text-body-sm"}>Recherche littérale dans le seul dossier courant. Lettres ASCII, chiffres, espaces, points, tirets et soulignés.</p>
    </form>
    <div aria-busy={state.kind==="loading"} className="min-w-0">
      {state.kind!=="page"?<p role={state.kind==="invalid"||state.kind==="refused"||state.kind==="unavailable"||state.kind==="stale"?"alert":"status"}>{notices[state.kind]}</p>:<>
        {state.items.length===0?<p role="status">Aucun résultat.</p>:<div className="overflow-auto"><table aria-label="Catalogue de fichiers" className="w-full text-left text-body-sm table-fixed">
          <thead className={muted+" text-label-sm"}><tr><th scope="col" className="p-gutter-sm w-1/2">Nom</th><th scope="col" className="p-gutter-sm">Type</th><th scope="col" className="p-gutter-sm">Taille</th></tr></thead>
          <tbody>{state.items.map(item=><tr key={item.kind+":"+item.id} className="border-t border-light-outline-variant dark:border-dark-outline-variant"><td className="p-gutter-sm break-all">{item.label}</td><td className="p-gutter-sm">{item.kind==="folder"?"Dossier":"Fichier"}</td><td className="p-gutter-sm break-all font-mono">{item.sizeBytes===null?"Inconnue":item.sizeBytes+" octets"}</td></tr>)}</tbody>
        </table></div>}
        <footer className="mt-gutter-md flex flex-wrap items-center justify-between gap-gutter-sm">
          <span role="status" className={muted+" text-body-sm"}>{state.items.length?state.offset+1:0}–{state.offset+state.items.length} / {state.total} résultat(s)</span>
          <nav ref={navigation} aria-label="Pagination du catalogue" className="flex flex-wrap gap-gutter-sm">
            <button type="button" className={button} disabled={state.offset===0} onClick={()=>choose(Math.max(0,state.offset-state.limit))}>Précédent</button>
            <button type="button" className={button} disabled={state.offset+state.limit>=state.total} onClick={()=>choose(state.offset+state.limit)}>Suivant</button>
          </nav>
        </footer>
      </>}
    </div>
  </section>;
}
// Borrow the FileForge catalogue's adapter-identity boundary pattern. Changing
// the adapter remounts this local scope and drops all previously observed rows.
const adapterKeys=new WeakMap<HomeCloudCatalogAdapter,number>();
let adapterSequence=0;
function adapterKey(adapter:HomeCloudCatalogAdapter){let key=adapterKeys.get(adapter);if(key===undefined){key=++adapterSequence;adapterKeys.set(adapter,key);}return key;}
export function HomeCloudCatalogCandidate({adapter}:{readonly adapter:HomeCloudCatalogAdapter}){
  return <ScopedCatalog key={adapterKey(adapter)} adapter={adapter}/>;
}
function ScopedCatalog({adapter}:{readonly adapter:HomeCloudCatalogAdapter}){
  const [query,setQuery]=useState("");
  const [state,setState]=useState<HomeCloudCatalogState>({kind:"idle"});
  const current=useRef<{query:string; state:HomeCloudCatalogState}>({query:"",state:{kind:"idle"}});
  const inFlight=useRef<AbortController|null>(null);
  const show=(next:HomeCloudCatalogState)=>{current.current.state=next;setState(next);};
  const invalidate=()=>{inFlight.current?.abort();inFlight.current=null;};
  useEffect(()=>()=>{inFlight.current?.abort();inFlight.current=null;},[]);
  const edit=(value:string)=>{invalidate();current.current.query=value;setQuery(value);show({kind:"idle"});};
  const request=(request:CatalogRequest,expectedTotal:number|null=null)=>{
    invalidate();const controller=new AbortController();inFlight.current=controller;show({kind:"loading"});
    void Promise.resolve().then(()=>controller.signal.aborted?undefined:adapter.list(request,controller.signal)).then(response=>{
      if(inFlight.current!==controller||controller.signal.aborted)return;
      const decoded=decodeCatalogResponse(response,request);
      inFlight.current=null;show(decoded.kind==="page"&&expectedTotal!==null&&decoded.total!==expectedTotal?{kind:"unavailable"}:decoded);
    }).catch(()=>{if(inFlight.current===controller&&!controller.signal.aborted){inFlight.current=null;show({kind:"unavailable"});}});
  };
  const search=()=>{const normalized=normalizedCatalogQuery(current.current.query);if(normalized===null){invalidate();show({kind:"invalid"});return;}request({query:normalized,offset:0,limit:CATALOG_PAGE_SIZE,expectedRevision:null});};
  const paginate=(offset:number,revision:number)=>{
    const observed=current.current.state,normalized=normalizedCatalogQuery(current.current.query);
    if(normalized===null||observed.kind!=="page"||observed.revision!==revision||offset<0||offset>=observed.total||
      (offset!==Math.max(0,observed.offset-observed.limit)&&offset!==observed.offset+observed.limit)||offset===observed.offset)return;
    request({query:normalized,offset,limit:observed.limit,expectedRevision:revision},observed.total);
  };
  return <HomeCloudCatalogPreview query={query} state={state} onQueryChange={edit} onSearch={search} onPage={paginate}/>;
}
