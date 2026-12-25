import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Centre local : opt-in, observations exactes, filtre, déduplication et confidentialité",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/homecloud"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  let nativeJob=null;
  const privateFixture="C:\\Users\\TestFixture\\private-note.txt";
  const api=new Proxy({
    listVolumes:async()=>{calls.push("volumes");return [];},
    chooseAndStart:async()=>{calls.push("scan-picker");return {scan_id:81,root:privateFixture};},
    snapshot:async(id)=>{assert.equal(id,81);calls.push("scan-status");return {scan_id:id,root:privateFixture,status:"completed",complete:false,cached:false,entry_count:0,file_count:0,logical_bytes:0,allocated_bytes:null,issue_count:1,entries:[],issues:[{path:privateFixture,kind:"fixture"}]};},
    transferStatus:async()=>{calls.push("copy-status");return nativeJob;},
    chooseTransfer:async()=>{calls.push("copy-picker");nativeJob={id:82,source:privateFixture,destination:privateFixture+"-copy",total_bytes:4,copied_bytes:4,status:"published",partial_name:null,error:null,sha256:"a".repeat(64),updated_at:1};return nativeJob;},
  },{get(t,key){return key in t?t[key]:undefined;}});
  const panel=()=>document.getElementById("operation-notification-panel");
  const button=(label)=>{const b=[...document.querySelectorAll("button")].find(b=>b.getAttribute("aria-label")===label);assert.ok(b,label);return b;};
  const click=async(label)=>await act(async()=>button(label).click());
  const rows=()=>[...panel().querySelectorAll("[data-operation-notice]")];
  const empty={scan:null,copy:null,scanUnavailable:false,copyUnavailable:false};
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.ok(document.getElementById("diskforge-tour"),"Le tutoriel #468 reste visible au premier lancement");
    assert.ok(document.querySelector(".app-workspace > div > header"),"En-tête responsive conservé");
    await click("Centre de notifications locales");
    assert.ok(document.getElementById("diskforge-tour"),"Le centre n'efface pas l’aide contextuelle");
    assert.equal(button("Aide et tutoriel").getAttribute("aria-expanded"),"true");
    assert.ok(panel());assert.match(panel().textContent,/Désactivé/);
    await click("Activer les notifications locales");
    assert.match(panel().textContent,/Aucune notification/);
    assert.deepEqual(calls,[],"Ouvrir et activer le centre sur un deep-link ne déclenche aucun IPC");
    assert.equal(localStorage.getItem("diskforge-notifications"),null);
    const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
    const screenClick=async label=>{const b=[...document.querySelectorAll("main button, header button")].find(b=>b.textContent.trim()===label);assert.ok(b,label);await act(async()=>b.click());};
    await navigate("dashboard");
    assert.deepEqual(calls,["volumes"]);
    assert.equal(rows().length,0,"La première activation du moteur ne signale pas une observation inexistante.");
    await screenClick("Choisir un dossier");
    assert.ok(calls.includes("scan-picker")&&calls.includes("scan-status"));
    assert.equal(rows().length,1);assert.match(rows()[0].textContent,/Analyse partielle/);
    await navigate("transfert");
    await screenClick("Choisir un fichier et sa destination");
    assert.ok(calls.includes("copy-picker")&&calls.includes("copy-status"));
    assert.equal(rows().length,2);assert.match(rows()[0].textContent,/Copie vérifiée et publiée/);
    assert.doesNotMatch(panel().textContent,/TestFixture|private-note|aaaaaaa/);
    await act(async()=>root.unmount());root=null;

    const {OperationNotifications,projectOperations}=await server.ssrLoadModule("/src/stitch/OperationNotifications.tsx");
    const privatePath="C:\\Users\\Synthetic\\private.txt";
    const scan=(id,status,complete=true,cached=false)=>({scan_id:id,root:privatePath,status,complete,cached,issues:[{path:privatePath,kind:"private"}]});
    const copy=(id,status,sha256="a".repeat(64),origin="unknown")=>({id,status,sha256,origin,total_bytes:4,copied_bytes:4,source:privatePath,destination:privatePath,partial_name:status==="published"?null:privatePath,error:status==="published"?null:privatePath});
    const project=(report,job,scanError="",copyError="",unconfirmedAttempt=false)=>projectOperations({report,scanError,pollError:false,transfer:{job,error:copyError,unconfirmedAttempt}});
    assert.equal(project(null,{...copy(21,"published"),partial_name:privatePath}).copy.publicationProven,false);
    assert.equal(project(null,{...copy(22,"published"),error:privatePath}).copy.publicationProven,false);
    assert.equal(project(null,{...copy(23,"published"),copied_bytes:3}).copy.publicationProven,false);
    assert.doesNotMatch(JSON.stringify(project(scan(1,"completed"),copy(24,"failed"),privatePath,privatePath)),/Synthetic|private\.txt|aaaaaaa/);
    const observe=async(observation,native=true)=>await act(async()=>root.render(React.createElement(OperationNotifications,{native,expanded:true,onExpand:()=>{},observation})));
    root=createRoot(document.getElementById("root"));
    await observe(empty);
    await click("Centre de notifications locales");
    assert.equal(document.activeElement.id,"operation-notification-heading");
    await observe(project(scan(1,"completed"),null));
    await click("Activer les notifications locales");
    assert.equal(rows().length,0,"Pas d'annonce rétroactive de l'état terminal avant opt-in");
    await observe(project(scan(2,"completed",false),null));
    assert.equal(rows().length,1);assert.match(rows()[0].textContent,/Partielle/i);
    await observe(project(scan(2,"completed",false),null));
    assert.equal(rows().length,1,"Même observation : aucune répétition");
    await observe(project(scan(3,"cancelled"),null));
    assert.equal(rows().length,2);assert.match(rows()[0].textContent,/Annulée/i);
    await observe(project(scan(4,"failed"),null));
    assert.equal(rows().length,3);assert.match(rows()[0].textContent,/Échec/i);
    await observe(project(scan(5,"completed",true,true),null));
    assert.equal(rows().length,3,"Un rapport de cache ne constitue pas un nouveau scan");
    await observe(project(scan(6,"completed"),copy(10,"verified")));
    assert.equal(rows().length,4,"Vérifiée n’est pas publiée");
    await observe(project(scan(6,"completed"),copy(10,"published",null)));
    assert.equal(rows().length,5);assert.match(rows()[0].textContent,/non confirmée/i);
    await observe(project(scan(6,"completed"),copy(11,"published")));
    assert.equal(rows().length,6);assert.match(rows()[0].textContent,/Copie vérifiée et publiée/);
    await observe(project(scan(6,"completed"),copy(12,"interrupted","a".repeat(64),"sync_forge_distinct")));
    assert.equal(rows().length,7);assert.match(rows()[0].textContent,/Copie distincte interrompue/);
    assert.doesNotMatch(rows()[0].textContent,/Sauvegarde/,"Le type de sauvegarde ne se déduit pas de l'origine ambiguë");
    await observe(project(scan(6,"completed"),copy(13,"published"),"", "",true));
    assert.equal(rows().length,7,"Ancien résultat non attribué à une nouvelle tentative");
    await observe(project(scan(6,"completed"),copy(12,"interrupted"),privatePath,privatePath));
    const withErrors=rows().length;assert.equal(withErrors,9);
    await observe(project(scan(6,"completed"),copy(12,"interrupted"),privatePath,privatePath));
    assert.equal(rows().length,withErrors,"Même épisode d'erreur dédupliqué");
    assert.doesNotMatch(panel().textContent,/Synthetic|private\.txt|aaaaaaa/);
    await click("Filtrer les notifications : Succès");
    assert.equal(rows().length,2);
    await click("Filtrer les notifications : Toutes");
    assert.equal(rows().length,withErrors);
    const dismissed=rows()[0].dataset.operationNotice;
    await act(async()=>rows()[0].querySelector('button').click());
    assert.equal(rows().length,withErrors-1);
    assert.equal(document.activeElement.id,"operation-notification-heading");
    await observe(project(scan(6,"completed"),copy(12,"interrupted"),privatePath,privatePath));
    assert.ok(!rows().some(r=>r.dataset.operationNotice===dismissed),"Notification masquée jamais réinsérée à chaque rendu");
    await act(async()=>panel().dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true})));
    assert.equal(panel(),null);assert.equal(document.activeElement,button("Centre de notifications locales"));
    await click("Centre de notifications locales");await click("Effacer les notifications affichées");
    assert.equal(rows().length,0);assert.match(panel().textContent,/journal/);
    await click("Désactiver les notifications locales");
    await observe(project(scan(7,"completed"),copy(14,"published")));
    assert.equal(rows().length,0,"Pas de collecte après désactivation");
    await act(async()=>root.unmount());root=null;
    root=createRoot(document.getElementById("root"));await observe(empty,false);
    await click("Centre de notifications locales");assert.match(panel().textContent,/Indisponible en démonstration/);
    assert.ok(![...panel().querySelectorAll("button")].some(b=>b.getAttribute("aria-label")==="Activer les notifications locales"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
