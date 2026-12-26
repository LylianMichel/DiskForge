import {useState} from "react";
import ReactDOM from "react-dom/client";
import { NativeFileForge } from "../../../../src/stitch/NativeFileForge";
import { useFileForge } from "../../../../src/stitch/useFileForge";
import { installDropNavigationGuard } from "../../../../src/stitch/dropNavigationGuard";
import { qaApi,collectQaEvidence } from "./qaApi";
import "../../../../src/App.css";

function Qa(){
  const session=useFileForge(qaApi);
  const [evidence,setEvidence]=useState<unknown>(null);
  const [error,setError]=useState("");
  const refreshEvidence=async()=>{
    setError("");
    try{setEvidence(await collectQaEvidence());}
    catch{setError("Relevé de preuve QA indisponible.");}
  };
  return <main className="p-gutter-lg space-y-gutter-md">
    <header className="rounded border border-accent p-gutter-md">
      <h1 className="font-bold text-xl">FileForge — recette QA fictive uniquement</h1>
      <p>Ne jamais choisir un fichier ou un dossier personnel. Seuls les deux répertoires
        <code> selected </code> et <code> wrong </code> préparés dans l’environnement jetable sont autorisés.</p>
      <p>Le produit reste désactivé. Aucune analyse, écriture de fichier, synchronisation ou migration.</p>
    </header>
    <NativeFileForge session={session}/>
    <section aria-label="Preuves QA" className="p-gutter-md rounded border">
      <button type="button" onClick={()=>void refreshEvidence()}>Relever les compteurs natifs QA</button>
      {error&&<p role="alert">{error}</p>}
      {evidence!==null&&<pre aria-label="Compteurs natifs" className="whitespace-pre-wrap">{JSON.stringify(evidence,null,2)}</pre>}
      <p>Compteurs du processus actuel, sans chemin. Une valeur seule n’est pas une validation physique.</p>
    </section>
  </main>;
}
installDropNavigationGuard(document);
ReactDOM.createRoot(document.getElementById("root")!).render(<Qa/>);
