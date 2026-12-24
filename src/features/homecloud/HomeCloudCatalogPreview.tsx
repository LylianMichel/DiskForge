// Dormant controlled presentation, no transport, tokens or local paths.
export type HomeCloudCatalogItem={readonly id:string;readonly kind:"folder"|"file";readonly label:string;readonly sizeBytes:number|null};
export type HomeCloudCatalogState =
  | {readonly kind:"offline"|"refused"|"stale"|"unavailable"}
  | {readonly kind:"page";readonly items:readonly HomeCloudCatalogItem[];readonly offset:number;readonly total:number;readonly limit:number;readonly revision:number};
type Props={readonly query:string;readonly state:HomeCloudCatalogState;readonly onSearch:(query:string)=>void;readonly onPage:(offset:number,revision:number)=>void};

export function HomeCloudCatalogPreview({query,state,onSearch,onPage}:Props){
  const notice=state.kind==="offline"?"Volume distant indisponible.":state.kind==="refused"?"Accès refusé.":state.kind==="stale"?"Catalogue modifié. Relancer la recherche.":state.kind==="unavailable"?"Catalogue indisponible.":null;
  return <section aria-label="Catalogue HomeCloud" className="space-y-3">
    <h2 className="text-xl font-semibold">HomeCloud</h2>
    <p>Prévisualisation locale, module distant désactivé.</p>
    <label htmlFor="homecloud-catalog-search">Rechercher dans ce dossier</label>
    <input id="homecloud-catalog-search" type="search" maxLength={64} value={query} onChange={(event)=>onSearch(event.currentTarget.value)} />
    {notice!==null?<p role="status">{notice}</p>:state.kind==="page"&&<>
      {state.items.length===0?<p role="status">Aucun résultat.</p>:<table aria-label="Catalogue de fichiers"><thead><tr><th scope="col">Nom</th><th scope="col">Type</th><th scope="col">Taille</th></tr></thead><tbody>
      {state.items.map(item=><tr key={item.kind+":"+item.id}><td>{item.label}</td><td>{item.kind==="folder"?"Dossier":"Fichier"}</td><td>{item.sizeBytes===null?"Inconnue":item.sizeBytes+" octets"}</td></tr>)}</tbody></table>}
      <p role="status">{state.total} résultat(s)</p>
      <button disabled={state.offset===0} onClick={()=>onPage(Math.max(0,state.offset-state.limit),state.revision)}>Précédent</button>
      <button disabled={state.offset+state.limit>=state.total} onClick={()=>onPage(state.offset+state.limit,state.revision)}>Suivant</button>
    </>}
  </section>;
}
