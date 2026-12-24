// Dormant data projection only; no IPC, path, launcher or OS operation.
type Row=Readonly<{
 displayName:string;
 publisher:string|null;
 version:string|null;
 estimatedBytes:number|null;
 sizeKind:"estimated"|"unknown";
 provenance:readonly string[];
 observationCount:number;
 conflictingMetadata:boolean;
}>;
type Coverage=Readonly<{source:string;status:string}>;
export type ApplicationProjection=Readonly<{
 apps:readonly Row[];
 sources:readonly Coverage[];
 partial:boolean;
 groupedDuplicates:number;
 conflictingIdentities:number;
 rejectedObservations:number;
 omittedOrInvalidEntries:number;
 totalBytes:null;
}>;
const sources:Record<string,string>={
 machine64:"Machine (64 bits)",machineX86:"Machine (x86)",
 currentUserShared:"Utilisateur courant (vue partagée)",currentUserX86Alias:"Alias x86 partagé",
 packagesCurrentUser:"Packages utilisateur",
};
const statuses:Record<string,string>={
 observed:"Observé",partial:"Partiel",accessDenied:"Accès refusé",
 unsupported:"Non pris en charge",notRequested:"Non demandé",notPresent:"Clé absente",sharedWithNative:"Déjà couvert par la vue partagée",
};
function label(entries:Record<string,string>,key:string,fallback:string):string {
 return Object.prototype.hasOwnProperty.call(entries,key)?entries[key]:fallback;
}
function displaySize(row:Row):string {
 if(row.conflictingMetadata||row.sizeKind!=="estimated"||row.estimatedBytes===null
    ||!Number.isSafeInteger(row.estimatedBytes)||row.estimatedBytes<=0) return "Inconnue";
 return `${row.estimatedBytes.toLocaleString("fr-FR")} octets (estimation déclarée)`;
}
export function ApplicationInventoryPreview({mode="disabled",projection=null}:{
 mode?:"disabled"|"contractPreview";
 projection?:ApplicationProjection|null;
}) {
 const view=mode==="contractPreview"?projection:null;
 return <section aria-label="Inventaire des applications" className="rounded-lg border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md space-y-3">
  <h3 className="font-title text-title-md">Applications installées</h3>
  <p>Inventaire optionnel en lecture seule. La gestion système reste séparée dans PCForge.</p>
  {!view?<p role="status">Option inactive. Aucun inventaire Windows lancé.</p>:<>
   <p role="status">Projection de contrat non activée — {view.partial?"Couverture partielle":"Sources couvertes"}</p>
   <p>Les tailles déclarées ne sont pas mesurées. Aucun total ni espace récupérable calculé.</p>
   <p>{view.groupedDuplicates} doublon(s) regroupé(s) ; {view.conflictingIdentities} identité(s) en conflit ; {view.rejectedObservations+view.omittedOrInvalidEntries} observation(s) omise(s) ou invalide(s).</p>
   <ul aria-label="Couverture des sources">{view.sources.map(s=><li key={s.source}>{label(sources,s.source,"Source non reconnue")} — {label(statuses,s.status,"État inconnu")}</li>)}</ul>
   {view.apps.length===0?<p role="status">Aucune entrée observée.</p>:<table aria-label="Applications observées">
    <thead><tr><th scope="col">Nom</th><th scope="col">Éditeur</th><th scope="col">Version</th><th scope="col">Taille</th><th scope="col">Provenance</th></tr></thead>
    <tbody>{view.apps.map((app,index)=><tr key={index}><td>{app.conflictingMetadata?"Métadonnées en conflit":app.displayName}</td>
     <td>{!app.conflictingMetadata&&app.publisher?app.publisher:"Inconnu"}</td><td>{!app.conflictingMetadata&&app.version?app.version:"Inconnue"}</td>
     <td>{displaySize(app)}</td><td>{app.provenance.map(s=>label(sources,s,"Source non reconnue")).join(", ")} ({app.observationCount} observation(s))</td></tr>)}</tbody>
   </table>}
  </>}
  <p>DiskForge ne désinstalle rien et ne supprime aucun répertoire d’installation.</p>
 </section>;
}
