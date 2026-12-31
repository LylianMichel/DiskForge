import { useEffect, useRef, useState } from "react";
import { AlertOctagon, FlaskConical, FolderOpen, Gamepad2, ShieldCheck, Sun } from "lucide-react";
import { errorText, type GameClient, type GameEntry, type GameDirectoryClassification, type GameDirectoryClassificationCode, type GameMigrationPlan, type GameLibraryReport, type GameDiscoveryReport, type GameDiscoveryStatus, type NativeApi } from "./nativeApi";
import { useView } from "./viewState";
import {LocalGameForgeExport} from "./GameForgeHandoffPreview";

import {DEFAULT_LOCALE,type DisplayLocale} from "./locale";
import {formatDisplayBytes,formatDisplayNumber} from "./displayFormatting";
import {fileForgeReadOnlyText,type FileForgeReadOnlyMessage} from "./fileForgeReadOnlyLocale";

const surface="rounded-md bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const secondary="px-gutter-md py-gutter-xs rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant text-label-lg disabled:opacity-40";
const primary="px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg disabled:opacity-40";
const clientNames:Record<GameClient,string>={steam:"Steam",epic_games:"Epic Games",battle_net:"Battle.net",xbox:"Xbox",riot:"Riot",unknown:"Inconnu"};
const exampleGames:Omit<GameEntry,"migration_plan"|"directory_classification">[]=[
  {id:"demo-steam:1",title:"Cyberpunk 2077",client:"steam",installation_path:"C:\\Exemples\\Cyberpunk 2077",size_bytes:108400000000,provenance:"Manifeste exemple",installed:true},
  {id:"demo-steam:2",title:"Baldur’s Gate 3",client:"steam",installation_path:"D:\\Exemples\\Baldurs Gate 3",size_bytes:142800000000,provenance:"Manifeste exemple",installed:true},
  {id:"demo-epic:1",title:"Alan Wake 2",client:"epic_games",installation_path:"C:\\Exemples\\Alan Wake 2",size_bytes:91200000000,provenance:"Manifeste exemple",installed:false},
  {id:"demo-riot:1",title:"VALORANT",client:"riot",installation_path:"C:\\Exemples\\VALORANT",size_bytes:null,provenance:"Exemple non pris en charge",installed:false},
  {id:"demo-battle:1",title:"Diablo IV",client:"battle_net",installation_path:"D:\\Exemples\\Diablo IV",size_bytes:null,provenance:"Exemple non pris en charge",installed:false},
  {id:"demo-xbox:1",title:"Forza Horizon 5",client:"xbox",installation_path:"E:\\Exemples\\Forza Horizon 5",size_bytes:null,provenance:"Exemple non pris en charge",installed:false},
];
const fixtures:GameEntry[]=exampleGames.map(game=>({...game,migration_plan:{decision:"source_unverified",explanation:"Donnée fictive : aucune décision native.",support_url:null,steps:[]},directory_classification:{code:"unknown",explanation:"Donnée fictive : aucune classification native."}}));
const support:Partial<Record<GameClient,string>>={
  steam:"https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327",
  epic_games:"https://www.epicgames.com/help/c-32735058/c-36403860/a12469649?lang=fr",
};
const knownDecisions=new Set(["official_client_guide","unsupported_client","unknown_client","installation_unverified","installation_absent","permission_denied","protected_system","link_or_remote","source_unverified","protection_restricted","protection_unverified"]);
function readPlan(value:GameMigrationPlan|undefined):GameMigrationPlan|null {
  // A stale/incomplete IPC response is not a valid native policy.
  if(!value||!knownDecisions.has(value.decision)||typeof value.explanation!=="string"||!value.explanation.trim()||value.explanation.length>1024||!Array.isArray(value.steps)||value.steps.length>5||!value.steps.every(step=>typeof step==="string"&&step.length<=512))return null;
  if(value.support_url!==null&&typeof value.support_url!=="string")return null;
  if(value.decision!=="official_client_guide"&&value.steps.length!==0)return null;
  return value;
}
const classificationNames:Record<GameDirectoryClassificationCode,string>={
  ordinary_folder_candidate:"Candidat à confirmer",
  installed_application:"Application gérée",
  protected:"Protégé",
  inaccessible_or_unsupported:"Inaccessible",
  unknown:"Inconnu",
};
const classificationCodes=new Set<string>(Object.keys(classificationNames));
const unknownClassification:GameDirectoryClassification={code:"unknown",explanation:"Classification native indisponible : déplacement refusé."};
function readClassification(game:GameEntry|undefined,demo:boolean):GameDirectoryClassification {
  if(demo)return {code:"unknown",explanation:"Donnée fictive : aucune classification native."};
  const value=game?.directory_classification;
  if(!value||typeof value!=="object"||!classificationCodes.has(value.code)||typeof value.explanation!=="string"||!value.explanation.trim()||value.explanation.length>1024)return unknownClassification;
  // This inventory is not an independent selected-folder assessment. Even a
  // stale/malformed IPC candidate must not turn a game row into a movable folder.
  if(value.code==="ordinary_folder_candidate"||(value.code==="installed_application"&&game?.client!=="steam"&&game?.client!=="epic_games"))return unknownClassification;
  return value;
}
function ClassificationBadge({value,demo}:{value:GameDirectoryClassification;demo:boolean}){
  const tone=value.code==="protected"||value.code==="inaccessible_or_unsupported"?"text-light-error dark:text-dark-error":"text-light-warning dark:text-dark-warning";
  return <span data-game-classification={value.code} className={"inline-block p-gutter-xs rounded bg-light-surface-container-low dark:bg-dark-surface-container-low font-mono text-mono-sm "+tone}>{demo?"Inconnu (démo)":classificationNames[value.code]}</span>;
}
function MigrationOverview({game,demo}:{game:GameEntry|undefined;demo:boolean}){
  const plan=demo?null:readPlan(game?.migration_plan);
  const expected=game?support[game.client]:undefined;
  const supportAddress=plan&&expected&&plan.support_url===expected?expected:null;
  // Only a native guide for the documented Steam UI is rendered as guidance.
  // Never navigate to an IPC URL or turn a plan into an invocation.
  const guide=!!(game?.client==="steam"&&readClassification(game,demo).code==="installed_application"&&plan?.decision==="official_client_guide"&&supportAddress&&plan.steps.length>0);
  const malformedGuide=plan?.decision==="official_client_guide"&&!guide;
  return <div className={surface+" p-gutter-md"}><p className={"uppercase text-label-sm "+muted}>Compatibilité / aperçu avant exécution</p>
    {!game?<p className="text-body-sm mt-gutter-sm">Sélectionnez un titre pour consulter les métadonnées.</p>:demo?<p className="text-body-sm mt-gutter-sm">Géré par un client ou statut inconnu. Données fictives : aucune décision native.</p>:!plan||malformedGuide?<p role="status" className="text-body-sm mt-gutter-sm text-light-warning dark:text-dark-warning">Politique native indisponible : déplacement refusé.</p>:<>
      <p data-game-migration-decision={plan.decision} className={"mt-gutter-sm text-label-lg "+(guide?"text-light-on-surface dark:text-dark-on-surface":"text-light-warning dark:text-dark-warning")}>{guide?"Guide officiel (lecture seule)":"Déplacement refusé"}</p>
      <p className="text-body-sm mt-gutter-xs">{plan.explanation}</p>
      {guide?<ol className="list-decimal pl-5 text-body-sm mt-gutter-sm space-y-gutter-xs">{plan.steps.map((step,i)=><li key={i}>{step}</li>)}</ol>:<p className={"text-body-sm mt-gutter-xs "+muted}>Géré par un client ou statut inconnu. DRM, intégrité, droits et espace cible ne sont pas prouvés.</p>}
      {supportAddress&&<div className="mt-gutter-md"><p className={"uppercase text-label-sm "+muted}>Documentation officielle à consulter manuellement</p><p data-official-support-address className="font-mono text-mono-sm text-accent break-all select-text">{supportAddress}</p></div>}
    </>}
    <p className={"mt-gutter-sm text-body-sm "+muted}>Aucune jonction, suppression ou action native de déplacement n’est disponible dans cet inventaire.</p>
  </div>;
}
function disk(path:string|null){return path?.match(/^[a-zA-Z]:[\\/]/)?.[0].toUpperCase().replace("/","\\")??"Inconnu";}
function rowKey(g:GameEntry):string{return `${g.id}\u0000${g.installation_path??""}`;}
function GameContent({games,clients,complete,demo,observations,locale=DEFAULT_LOCALE}: {locale?:DisplayLocale;games:GameEntry[];clients:GameClient[];complete:boolean;demo:boolean;observations?:Map<string,number|null|undefined>}){
  const t=(message:FileForgeReadOnlyMessage)=>fileForgeReadOnlyText(locale,message);
  const [filter,setFilter]=useState<GameClient|"all">("all"); const [drive,setDrive]=useState("all");const [query,setQuery]=useState("");const [selected,setSelected]=useState<string|null>(null);const [page,setPage]=useState(0); const [layout,setLayout]=useState<"table"|"grid">("table");
  const drives=[...new Set(games.map(g=>disk(g.installation_path)))].sort();
  const filtered=games.filter(g=>(filter==="all"||g.client===filter)&&(drive==="all"||disk(g.installation_path)===drive)&&g.title.toLocaleLowerCase("fr-FR").includes(query.trim().toLocaleLowerCase("fr-FR")));
  const selectedGame=filtered.find(g=>rowKey(g)===selected)??filtered[0]; const count=games.filter(g=>g.size_bytes!==null).length;
  const total=games.reduce((n,g)=>n+(g.size_bytes??0),0);
  const duplicateIds=new Set(games.map(g=>g.id.toLowerCase())).size!==games.length;
  const allKnown=games.length>0&&count===games.length;
  const declared=complete&&allKnown&&!duplicateIds&&Number.isSafeInteger(total)?formatDisplayBytes(total,locale):games.length?t("Indisponible"):"—";
  const cards=[ ["Entrées manifestes",formatDisplayNumber(games.length,locale),`${clients.length}${t(" client(s) identifié(s)")}`], ["Taille déclarée",declared,duplicateIds?t("Identités répétées : total non calculé"):!complete?t("Inventaire partiel : total non calculé"):`${count}/${games.length}${t(" tailles déclarées · jamais mesurées")}`], ["Dossiers présents",String(games.filter(g=>g.installed).length),t("Présence observée, intégrité non vérifiée")], ["Présence non vérifiée",String(games.filter(g=>!g.installed).length),t("Déplacement manuel bloqué")] ] as const;
  const safePage=Math.min(page,Math.max(0,Math.ceil(filtered.length/50)-1));const rows=filtered.slice(safePage*50,safePage*50+50);
  return <>
    <section className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-gutter-md" aria-label={t("Résumé des bibliothèques")}>
      {cards.map(([label,value,note],i)=><article key={label} className={surface+" p-gutter-sm flex flex-col gap-gutter-xs"}><p className={"uppercase text-label-sm "+muted}>{t(label)}</p><p className={"font-display text-headline-md tabular-nums "+(i===2?"text-light-success dark:text-dark-success":i===3?"text-light-warning dark:text-dark-warning":"")}>{value}</p><p className={"text-body-sm "+muted}>{note}</p></article>)}
    </section>
    {!complete&&<p role="status" className="text-light-warning dark:text-dark-warning text-body-sm">{t("Résultats partiels : voir les incidents. Les tailles connues ne sont pas un total mesuré sur disque.")}</p>}
    <div className={surface+" p-gutter-md flex flex-wrap items-center justify-between gap-gutter-md"}>
      <div role="group" aria-label={t("Filtrer par client")} className="flex flex-wrap gap-gutter-xs">
        {(["all","steam","epic_games","battle_net","xbox","riot","unknown"] as const).map(f=><button type="button" className={filter===f?primary:secondary} aria-pressed={filter===f} key={f} onClick={()=>{setFilter(f);setPage(0);}}>{f==="all"?`${t("Tous (")}${games.length})`:clientNames[f]}</button>)}
      </div>
      <div className="flex flex-wrap gap-gutter-sm">
        <div role="group" aria-label={t("Présentation de la bibliothèque de jeux")} className="flex gap-gutter-xs"><button className={layout==="grid"?primary:secondary} type="button" aria-pressed={layout==="grid"} onClick={()=>setLayout("grid")}>{t("Grille")}</button><button className={layout==="table"?primary:secondary} type="button" aria-pressed={layout==="table"} onClick={()=>setLayout("table")}>{t("Tableau")}</button></div>
        <select className={secondary} aria-label={t("Filtrer par disque")} value={drive} onChange={e=>{setDrive(e.target.value);setPage(0);}}><option value="all">{t("Tous les disques")}</option>{drives.map(d=><option key={d}>{d}</option>)}</select>
        <input className={secondary+" placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant"} aria-label={t("Filtrer un titre")} placeholder="Filtrer un titre…" value={query} onChange={e=>{setQuery(e.target.value);setPage(0);}}/>
      </div>
    </div>
    <div className="grid min-w-0 grid-cols-1 xl:grid-cols-[minmax(0,7fr)_minmax(0,4fr)] gap-gutter-md items-start">
      <section className={surface+" min-w-0 overflow-auto"} aria-label={t("Liste des jeux détectés")}>
        {layout==="grid"?<div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm p-gutter-sm">{rows.map(g=><article data-game-id={g.id} key={rowKey(g)} className={surface+" flex flex-col overflow-hidden "+(selectedGame===g?"ring-1 ring-accent":"")}>
          <div className="h-20 bg-light-surface-container-high dark:bg-dark-surface-container-high grid place-items-center"><Gamepad2 className="w-9 h-9 text-accent" aria-hidden="true"/></div>
          <div className="p-gutter-sm flex flex-col gap-gutter-xs"><h3 className="font-title text-title-md break-words">{g.title}</h3><span className={muted+" text-mono-sm"}>{clientNames[g.client]} • {disk(g.installation_path)}</span>
          <span className="font-mono text-mono-md">{formatDisplayBytes(g.size_bytes,locale)}</span><span className={"text-label-sm "+(g.installed?"text-light-success dark:text-dark-success":"text-light-warning dark:text-dark-warning")}>{t(g.installed?"Dossier présent":"Non vérifié")}</span>
          <ClassificationBadge value={readClassification(g,demo)} demo={demo}/>
          <button type="button" aria-pressed={selectedGame===g} className={selectedGame===g?primary:secondary} onClick={()=>setSelected(rowKey(g))}>{t(selectedGame===g?"Sélectionné":"Inspecter")}</button></div>
        </article>)}</div>:<table className="w-full min-w-[35rem] text-left text-body-sm"><thead className="bg-light-surface-container-low dark:bg-dark-surface-container-low"><tr className={"uppercase text-label-sm "+muted}><th className="px-gutter-sm py-gutter-sm">{t("Jeu & client")}</th><th className="px-gutter-sm py-gutter-sm">{t("Disque")}</th><th className="px-gutter-sm py-gutter-sm">{t("Taille déclarée")}</th><th className="px-gutter-sm py-gutter-sm">{t("Statut")}</th><th className="px-gutter-sm py-gutter-sm">{t("Action")}</th></tr></thead>
          <tbody>{rows.map(g=><tr data-game-id={g.id} key={rowKey(g)} className={"border-t border-light-outline-variant dark:border-dark-outline-variant "+(selectedGame===g?"bg-light-surface-container-high dark:bg-dark-surface-container-high":"")}><td className="px-gutter-sm py-gutter-sm"><p className="font-title text-title-md break-words">{g.title}</p><p className={"font-mono text-mono-sm break-words [overflow-wrap:anywhere] "+muted}>{clientNames[g.client]} • {g.id}</p></td><td className="px-gutter-sm py-gutter-sm font-mono whitespace-nowrap">{disk(g.installation_path)}</td><td className="px-gutter-sm py-gutter-sm font-mono tabular-nums whitespace-nowrap">{formatDisplayBytes(g.size_bytes,locale)}</td><td className="px-gutter-sm py-gutter-sm"><span className={"inline-flex whitespace-nowrap px-gutter-xs py-gutter-xs rounded bg-light-surface-container-low dark:bg-dark-surface-container-low text-label-sm font-medium "+(g.installed?"text-light-success dark:text-dark-success":"text-light-warning dark:text-dark-warning")}>{t(g.installed?"Dossier présent":"Non vérifié")}</span><div className="mt-gutter-xs"><ClassificationBadge value={readClassification(g,demo)} demo={demo}/></div></td><td className="px-gutter-sm py-gutter-sm"><button type="button" className={selectedGame===g?primary:secondary} aria-pressed={selectedGame===g} onClick={()=>setSelected(rowKey(g))}>{t(selectedGame===g?"Sélectionné":"Inspecter")}</button></td></tr>)}</tbody>
        </table>}{rows.length===0&&<p className={"p-gutter-lg "+muted}>{t(demo||games.length>0?"Aucun jeu correspondant. Modifiez les filtres.":"Aucun jeu observé. Choisissez une bibliothèque de manifestes.")}</p>}
        {filtered.length>50&&<nav aria-label={t("Pages des jeux")} className="p-gutter-md flex justify-between"><button type="button" className={secondary} disabled={safePage===0} onClick={()=>setPage(safePage-1)}>{t("Précédent")}</button><span>{t("Page ")}{safePage+1}/{Math.ceil(filtered.length/50)}</span><button type="button" className={secondary} disabled={(safePage+1)*50>=filtered.length} onClick={()=>setPage(safePage+1)}>{t("Suivant")}</button></nav>}
      </section>
      <aside className={surface+" p-gutter-lg flex flex-col gap-gutter-md"} aria-label="Assistant de migration sécurisé">
        <header className="flex flex-wrap items-center justify-between gap-gutter-sm"><h2 className="font-title text-title-md flex items-center gap-gutter-sm"><ShieldCheck className="w-5 h-5 text-accent" aria-hidden="true"/>Assistant de migration sécurisé</h2><span className="font-mono text-mono-sm text-light-warning dark:text-dark-warning">Lecture seule</span></header>
        <div className="border-t border-light-outline-variant dark:border-dark-outline-variant pt-gutter-md">
          <p className={"uppercase text-label-sm "+muted}>{t("Titre sélectionné")}</p>
          <div className={surface+" bg-light-surface-container-low dark:bg-dark-surface-container-low p-gutter-md mt-gutter-xs"}><p className="font-title text-title-md">{selectedGame?.title??t("Aucun jeu sélectionné")}</p>{selectedGame&&<><p className="font-mono text-mono-sm break-all">{t(selectedGame.installed?"Chemin observé : ":"Chemin déclaré (non vérifié) : ")}{selectedGame.installation_path??t("Chemin indisponible")}</p><p className={"font-mono text-mono-sm break-all "+muted}>{selectedGame.provenance}</p>
          <p data-game-size-source className="text-body-sm">{selectedGame.size_bytes===null?t("Taille inconnue (aucune taille exploitable dans le manifeste)"):`${t("Taille déclarée : ")}${formatDisplayBytes(selectedGame.size_bytes,locale)} · ${demo?t("Exemple fictif"):selectedGame.client==="steam"?"Steam SizeOnDisk":selectedGame.client==="epic_games"?"Epic InstallSize":t("Source inconnue")}${t(" (non mesurée)")}`}</p></>}</div>
        </div>
        {selectedGame&&<div className={surface+" p-gutter-md"}>
          <p className={"uppercase text-label-sm "+muted}>{t("Classification du dossier")}</p>
          <div className="mt-gutter-xs"><ClassificationBadge value={readClassification(selectedGame,demo)} demo={demo}/></div>
          <p className="text-body-sm mt-gutter-xs" data-game-classification-explanation>{readClassification(selectedGame,demo).explanation}</p>
          <p className={"text-body-sm mt-gutter-xs "+muted}>Un manifeste indique une gestion par un client, pas une installation fonctionnelle ni un droit de déplacement.</p>
        </div>}
        <MigrationOverview game={selectedGame} demo={demo}/>
        {!demo&&<LocalGameForgeExport game={selectedGame} observed={selectedGame?observations?.get(rowKey(selectedGame)):null} complete={complete&&!duplicateIds}/>}
        <button type="button" disabled className={primary+" self-end"}>Migration assistée indisponible</button>
      </aside>
    </div>
  </>;
}
const detectionLabels:Record<GameDiscoveryStatus,string>={detected:"Jeux détectés",no_games_observed:"Aucun jeu observé",not_detected:"Non détecté",partial:"Résultats partiels",unavailable:"Indisponible"};
const discoveryIssues:Record<string,string>={unsafe_location:"Emplacement non sûr refusé.",registry_unavailable:"Lecture du registre limitée ou indisponible.",known_folder_unavailable:"Dossier Windows attendu indisponible.",library_limit:"Limite des bibliothèques atteinte.",library_unavailable:"Bibliothèque inaccessible ou non locale.",library_index_invalid:"Index Steam invalide ou non reconnu.",library_index_missing:"Index Steam absent : autres bibliothèques non vérifiées.",library_index_unavailable:"Index Steam inaccessible ou hors limites.",repeated_game_identity:"Identité de jeu répétée : emplacement à confirmer.",windows_only:"Détection native réservée à Windows."};
function sourceKey(source:string){return source.replace(/\//g,"\\").toLowerCase();}
function readDiscovery(report:GameDiscoveryReport):GameDiscoveryReport{
  if(!report||!Array.isArray(report.reports)||report.reports.length>16||!Array.isArray(report.clients)||report.clients.length!==2||!Array.isArray(report.issues)||report.issues.length>128||
    new Set(report.clients.map(c=>c.client)).size!==2||report.clients.some(c=>(c.client!=="steam"&&c.client!=="epic_games")||!Object.prototype.hasOwnProperty.call(detectionLabels,c.status))||
    report.issues.some(i=>!i||(i.client!=="steam"&&i.client!=="epic_games")||typeof i.code!=="string")||
    report.reports.some(r=>!r||typeof r.source!=="string"||r.source.length>2048||!Array.isArray(r.games)||r.games.length>1024||!Array.isArray(r.clients)||r.clients.some(c=>c!=="steam"&&c!=="epic_games")||!Array.isArray(r.diagnostics)||r.diagnostics.length>128||r.diagnostics.some(d=>!d||(d.client!=="steam"&&d.client!=="epic_games")||typeof d.message!=="string"||(d.manifest!==null&&typeof d.manifest!=="string"))||typeof r.complete!=="boolean"||
      r.games.some(g=>!g||(g.client!=="steam"&&g.client!=="epic_games")||typeof g.id!=="string"||!g.id||g.id.length>300||typeof g.title!=="string"||!g.title||g.title.length>256||typeof g.provenance!=="string"||typeof g.installed!=="boolean"||(g.installation_path!==null&&typeof g.installation_path!=="string")||(g.size_bytes!==null&&(!Number.isSafeInteger(g.size_bytes)||g.size_bytes<0)))))throw new Error("Résultat de détection invalide.");
  return report;
}
export function NativeGames({api,locale=DEFAULT_LOCALE}:{api:NativeApi|null;locale?:DisplayLocale}) {
  const t=(message:FileForgeReadOnlyMessage)=>fileForgeReadOnlyText(locale,message);
  const [manual,setManual]=useState<GameLibraryReport[]>([]);const [detection,setDetection]=useState<GameDiscoveryReport|null>(null);
  const [pending,setPending]=useState(false);const [error,setError]=useState("");
  const alive=useRef(false);const lock=useRef(false);useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  const choose=async(client:GameClient)=>{
    if(!api?.chooseGameLibrary||lock.current)return;
    lock.current=true;setPending(true);setError("");try {
      const report=await api.chooseGameLibrary(client);
      if(alive.current&&report!==null)setManual(current=>[...current.filter(r=>sourceKey(r.source)!==sourceKey(report.source)),report].slice(-16));
    }catch(e){if(alive.current)setError(errorText(e));}finally{lock.current=false;if(alive.current)setPending(false);}
  };
  const discover=async()=>{
    if(!api?.discoverGameLibraries||lock.current)return;
    lock.current=true;setPending(true);setError("");setDetection(null);
    try {
      const result=readDiscovery(await api.discoverGameLibraries());
      if(alive.current){
        // Fresh automatic data supersedes matching older manual observations.
        const sources=new Set(result.reports.map(r=>sourceKey(r.source)));
        setManual(previous=>previous.filter(r=>!sources.has(sourceKey(r.source))));
        setDetection(result);
      }
    }catch(e){if(alive.current)setError(errorText(e));}finally{lock.current=false;if(alive.current)setPending(false);}
  };
  const reportsBySource=new Map<string,GameLibraryReport>();
  for(const report of [...(detection?.reports??[]),...manual]) reportsBySource.set(sourceKey(report.source),report);
  const reports=[...reportsBySource.values()].slice(-16);const truncated=reports.length!==reportsBySource.size;
  const observations=new Map<string,number|null|undefined>();
  const map=new Map<string,GameEntry>();for(const report of reports)for(const game of report.games){map.set(rowKey(game),game);observations.set(rowKey(game),report.observed_unix_seconds);}const games=[...map.values()];
  const clients=[...new Set(reports.flatMap(r=>r.clients))];
  const repeatedRows=reports.reduce((n,r)=>n+r.games.length,0)!==games.length;
  const complete=!truncated&&!repeatedRows&&reports.every(r=>r.complete)&&!detection?.clients.some(c=>c.status==="partial"||c.status==="unavailable");
  return <>
    <section className={surface+" p-gutter-lg flex flex-col gap-gutter-sm"}><header className="flex justify-between gap-gutter-md flex-wrap"><div><h2 className="font-title text-title-md flex gap-gutter-sm items-center"><Gamepad2 className="w-5 h-5 text-accent"/>{t("Inventaire local des bibliothèques")}</h2><p className={"text-body-sm "+muted}>{t("Détection locale à la demande : Steam et Epic, emplacements connus et manifestes uniquement. Aucun contenu de jeu n’est lu ni déplacé.")}</p></div><div className="flex gap-gutter-sm flex-wrap"><button type="button" className={primary} disabled={pending||!api?.discoverGameLibraries} onClick={()=>void discover()}>Détecter mes bibliothèques</button><button type="button" className={secondary+" flex items-center gap-gutter-xs"} disabled={pending||!api?.chooseGameLibrary} onClick={()=>void choose("steam")}><FolderOpen className="w-4 h-4"/>Steam : steamapps</button><button type="button" className={secondary} disabled={pending||!api?.chooseGameLibrary} onClick={()=>void choose("epic_games")}>Epic : Manifests</button></div></header>
      <p className={"text-body-sm "+muted}>{t("Les boutons Steam et Epic restent disponibles pour sélectionner un dossier si la détection ne le trouve pas. Battle.net, Xbox et Riot : adaptateurs indisponibles. Autres clients : inconnus et non recherchés. Un manifeste ne prouve ni installation complète ni droit de déplacement.")}</p>
      {pending&&<p role="status">{t("Sélection et lecture des manifestes…")}</p>}{error&&<p role="alert" className="text-light-error dark:text-dark-error flex gap-gutter-xs"><AlertOctagon className="w-4 h-4 shrink-0"/>{error}</p>}
      {detection&&<section aria-label={t("Résultat de détection")} className="text-body-sm flex flex-col gap-gutter-xs"><p>{t("Dernière détection automatique (périmètre borné) :")}</p>{detection.clients.map(c=><p key={c.client} data-discovery-client={c.client} data-discovery-status={c.status}>{clientNames[c.client]} : {detectionLabels[c.status]}</p>)}{detection.issues.map((issue,i)=><p key={i} className="text-light-warning dark:text-dark-warning">{clientNames[issue.client]} : {Object.prototype.hasOwnProperty.call(discoveryIssues,issue.code)?discoveryIssues[issue.code]:"Incident de détection."}</p>)}<p className={muted}>{t("Non détecté ne signifie pas absent de l’ordinateur.")}</p></section>}
      {reports.length>0&&<p className={"text-mono-sm "+muted}>{reports.length}{t(" dossier(s) consulté(s) dans cette session (16 maximum) ; données non actualisées automatiquement.")}</p>}
    </section>
    <GameContent games={games} clients={clients} demo={false} complete={complete} observations={observations} locale={locale}/>
    {reports.some(r=>r.diagnostics.length>0)&&<section className={surface+" p-gutter-md"}><h2 className="font-title text-title-md">{t("Manifestes non reconnus et incidents de lecture")}</h2><p className={"text-body-sm "+muted}>{t("Ces entrées ne prouvent pas un jeu installé ; aucune taille ni identité de jeu ne leur est attribuée.")}</p>{reports.flatMap(r=>r.diagnostics).slice(0,128).map((d,i)=><p key={i} className="text-body-sm break-all text-light-warning dark:text-dark-warning">{clientNames[d.client]} {d.manifest??""} : {d.message}</p>)}</section>}
  </>;
}
export function GamesDemo({locale=DEFAULT_LOCALE}:{locale?:DisplayLocale}={}){const t=(message:FileForgeReadOnlyMessage)=>fileForgeReadOnlyText(locale,message);const {state,setState,theme,toggleTheme}=useView();return <div className="flex-1 flex flex-col min-w-0"><header className="h-14 px-gutter-lg bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-gutter-md"><div className="flex gap-gutter-sm items-center"><h1 className="font-headline text-headline-md">{t("Bibliothèques de jeux")}</h1><span className={"inline-flex items-center gap-gutter-xs text-label-sm "+muted}><FlaskConical className="w-4 h-4 text-accent"/>{t("Données fictives • Aperçu")}</span></div><div className="flex gap-gutter-xs items-center flex-wrap" role="group" aria-label={t("États de démonstration")}>{([['normal','Normal'],['loading','Chargement'],['error','Erreur IPC'],['unavailable','Indisponible']] as const).map(([id,label])=><button key={id} type="button" className={state===id?primary:secondary} data-state-btn={id} onClick={()=>setState(id)}>{t(label)}</button>)}<button id="theme-toggle" className={secondary+" inline-flex items-center gap-gutter-xs"} onClick={toggleTheme}><Sun className="w-4 h-4 text-accent"/>{t(theme==="dark"?"Mode clair":"Mode sombre")}</button></div></header><main className="p-gutter-xl flex flex-col gap-gutter-lg">{state==="normal"?<GameContent games={fixtures} clients={["steam","epic_games"]} complete={true} demo locale={locale}/>:<section className={surface+" p-gutter-lg"} role={state==="error"?"alert":"status"}>{t(state==="loading"?"Lecture simulée…":state==="error"?"Erreur IPC simulée.":"Bibliothèque indisponible (simulation).")} <button type="button" className={secondary} onClick={()=>setState("normal")}>{t("Revenir à la démo")}</button></section>}</main></div>;}
