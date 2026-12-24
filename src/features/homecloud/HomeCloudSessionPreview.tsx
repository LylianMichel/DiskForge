// Dormant presentation for the future native session projection. No route,
// invoke, credentials, endpoint, connection or file operations are registered.
type Entry = Readonly<{ slot:number; kind:"root"|"file"; label:string; sizeBytes:number|null }>;
type Page = Readonly<{ revision:string; source:"homeCloudLoopback"; access:"readOnly"; folderLabel:string|null; entries:readonly Entry[] }>;
type Status = "unavailable"|"disconnected"|"authenticated"|"readOnly"|"offline"|"reauthenticationRequired"|"trustRefused"|"requestRefused"|"unconfirmedLogout";
export type HomeCloudSessionView = Readonly<{ status:Status; page:Page|null }>;
type Props = Readonly<{
  view:HomeCloudSessionView;
  onRoots:()=>void;
  onOpenRoot:(revision:string,slot:number)=>void;
  onDisconnect:()=>void;
}>;
const labels:Record<Status,string> = {
  unavailable:"Connexion native indisponible.",
  disconnected:"Déconnecté.",
  authenticated:"Session authentifiée. Actualisez le catalogue.",
  readOnly:"Catalogue distant actualisé — lecture seule.",
  offline:"Serveur indisponible. Reconnexion explicite requise.",
  reauthenticationRequired:"Accès refusé, session expirée ou révoquée. Reconnectez-vous.",
  trustRefused:"Confiance TLS refusée. Aucun accès.",
  requestRefused:"Demande refusée ou sélection périmée. Actualisez.",
  unconfirmedLogout:"Session locale fermée ; révocation distante non confirmée.",
};
export function HomeCloudSessionPreview({view,onRoots,onOpenRoot,onDisconnect}:Props) {
  const page=view.status==="readOnly"&&view.page?.source==="homeCloudLoopback"&&view.page.access==="readOnly"?view.page:null;
  const canRequest=view.status==="authenticated"||view.status==="readOnly"||view.status==="requestRefused";
  return <section aria-label="HomeCloud — stockage distant" className="space-y-3">
    <h2 className="text-xl font-semibold">HomeCloud — stockage distant</h2>
    <p>Présentation du contrat natif local, non activée dans l’explorateur.</p>
    <p role="status">{labels[view.status]}</p>
    {canRequest&&<div className="flex flex-wrap gap-2">
      <button type="button" onClick={onRoots}>Actualiser les racines</button>
      <button type="button" onClick={onDisconnect}>Déconnecter</button>
    </div>}
    {page&&<><h3>{page.folderLabel??"Racines autorisées"} — lecture seule</h3>
      {page.entries.length===0?<p role="status">Aucune entrée.</p>:<table aria-label="Entrées HomeCloud">
        <thead><tr><th scope="col">Nom</th><th scope="col">Type</th><th scope="col">Taille</th></tr></thead>
        <tbody>{page.entries.map(entry=><tr key={entry.slot}><td>{entry.kind==="root"?
          <button type="button" onClick={()=>onOpenRoot(page.revision,entry.slot)}>{entry.label}</button>:entry.label}</td>
          <td>{entry.kind==="root"?"Racine":"Fichier"}</td><td>{entry.sizeBytes===null?"Inconnue":entry.sizeBytes+" octets"}</td></tr>)}</tbody>
      </table>}
    </>}
  </section>;
}
