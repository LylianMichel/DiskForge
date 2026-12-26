import {useCallback,useMemo,useRef,useState} from "react";
import ReactDOM from "react-dom/client";
import {NativeFileForge} from "../../../../src/stitch/NativeFileForge";
import {useFileForge} from "../../../../src/stitch/useFileForge";
import {installDropNavigationGuard} from "../../../../src/stitch/dropNavigationGuard";
import {createControlsApi,controlsInvoke,collectEvidence,type Choice,type StageView} from "./controlsApi";
import "../../../../src/App.css";

function QaControls(){
  const [pending,setPending]=useState<StageView|null>(null);
  const settle=useRef<((choice:Choice)=>void)|null>(null);
  const prompt=useCallback((stage:StageView)=>new Promise<Choice>((resolve,reject)=>{
    if(settle.current){reject(new Error("Confirmation QA déjà en cours."));return;}
    settle.current=resolve;
    setPending(stage);
  }),[]);
  const api=useMemo(()=>createControlsApi(controlsInvoke,prompt),[prompt]);
  const session=useFileForge(api);
  const answer=(choice:Choice)=>{
    const callback=settle.current;
    if(!callback)return;
    settle.current=null;
    setPending(null);
    callback(choice);
  };
  const [evidence,setEvidence]=useState<unknown>(null);
  const [error,setError]=useState("");
  const refreshEvidence=async()=>{
    setError("");
    try{setEvidence(await collectEvidence());}
    catch{setError("Relevé de preuve QA indisponible.");}
  };
  const evidencePanel=<section aria-label="Preuves QA" className="p-gutter-md rounded border">
      <button type="button" onClick={()=>void refreshEvidence()}>Relever les compteurs natifs QA</button>
      {error&&<p role="alert">{error}</p>}
      {evidence!==null&&<pre aria-label="Compteurs natifs" className="whitespace-pre-wrap">{JSON.stringify(evidence,null,2)}</pre>}
      <p>Compteurs du processus actuel, sans chemin. Une valeur seule n’est pas une preuve du sélecteur OS.</p>
    </section>;
  return <main className="p-gutter-lg space-y-gutter-md">
    <header className="rounded border border-accent p-gutter-md">
      <h1 className="font-bold text-xl">FileForge — QA CONTROLS, fixtures uniquement</h1>
      <p>Cette interface utilise des contrôles QA explicites en lieu et place des dialogues système.
        Les actes sont réels dans le backend de fixture ; le sélecteur OS et la confirmation native ne sont pas testés.</p>
      <p>Le produit reste désactivé. Aucune analyse, écriture de fichier, synchronisation ou migration.</p>
    </header>
    {pending&&<section role="dialog" aria-modal="true" aria-label="Confirmation QA explicite" className="rounded border border-accent p-gutter-md space-y-3">
      <h2>Confirmation QA : {pending.action}</h2>
      <p>{pending.counts.tabs} onglet(s), {pending.counts.history} visite(s), {pending.counts.favorites} favori(s), panneau droit : {pending.counts.right?"oui":"non"}</p>
      {pending.action==="save"?
        <button type="button" onClick={()=>answer("confirm")}>Confirmer enregistrement QA</button>:
        <div className="flex flex-wrap gap-4">
          <button type="button" onClick={()=>answer("selected")}>Confirmer fixture selected</button>
          <button type="button" onClick={()=>answer("wrong")}>Confirmer fixture wrong</button>
        </div>}
      <button type="button" onClick={()=>answer(null)}>Annuler contrôle QA</button>
      <p>Aucun chemin ni autorisation de production n'est accordé par ce contrôle.</p>
      {evidencePanel}
    </section>}
    <NativeFileForge session={session}/>
    {!pending&&evidencePanel}
  </main>;
}
installDropNavigationGuard(document);
ReactDOM.createRoot(document.getElementById("root")!).render(<QaControls/>);
