import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

const report={source_entries:3,destination_entries:3,equal:0,source_changed:0,destination_changed:0,concurrent_change:1,source_absent:0,destination_absent:0,structural_conflict:1,indeterminate:1,history_revision:2,preview:[
  {kind:"concurrent_change",source:"edited.txt",destination:"edited.txt",base_revision:1},
  {kind:"indeterminate",source:"unknown.txt",destination:"unknown.txt",base_revision:null},
  {kind:"structural_conflict",source:"CASE.txt",destination:"case.txt",base_revision:null}
],preview_truncated:false};
const hashA="a".repeat(64),hashB="b".repeat(64);

test("Résolution SyncForge : choix humain, deux copies indépendantes, preuve liée à la tâche et aucune résolution automatique",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,current=null,copyCalls=0,inspectCalls=0,regularCalls=0,mode="cancel",nextReport=report;
  const make=(id,status,hash=null)=>({id,status,source:"C:/private/source.txt",destination:"D:/private/target.txt",total_bytes:3,copied_bytes:status==="published"?3:1,partial_name:null,sha256:hash,error:null,updated_at:1});
  const api={
    listVolumes:async()=>[],transferStatus:async()=>current,
    chooseTransfer:async()=>{regularCalls++;throw Error("unexpected ordinary copy");},
    cancelTransfer:async(id)=>{assert.equal(id,current.id);current=make(id,"interrupted");},
    chooseLocalSyncPreview:async()=>null,cancelLocalSyncPreview:async()=>{},
    chooseAndInspectSyncConflicts:async(...args)=>{assert.deepEqual(args,[]);inspectCalls++;return nextReport;},
    chooseDistinctCopy:async(...args)=>{
      assert.deepEqual(args,[],"aucune référence, chemin, nom ou confirmation du rapport");
      copyCalls++;
      if(mode==="cancel")return null;
      if(mode==="running"){current=make(201,"copying");return current;}
      if(mode==="same-hash"){current=make(202,"published",hashA);return current;}
      if(mode==="second"){current=make(203,"published",hashB);return current;}
      throw Error("unexpected mode");
    }
  };
  const button=(name,scope=document)=>{const b=[...scope.querySelectorAll("button")].find(el=>(el.getAttribute("aria-label")??el.textContent.trim())===name||el.textContent.trim()===name);assert.ok(b,name);return b;};
  const click=async(name,scope=document)=>{const b=button(name,scope);assert.equal(b.disabled,false,name);await act(async()=>b.click());};
  const reportPanel=()=>document.querySelector('[aria-label="Analyse des conflits SyncForge"]');
  const decision=()=>document.querySelector("#sync-conflict-resolution");
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(copyCalls,0);assert.equal(inspectCalls,0);
    await click("Analyser les conflits");assert.equal(inspectCalls,1);assert.equal(copyCalls,0);
    assert.ok(reportPanel());assert.equal(decision(),null);
    const unknown=button("Examiner l’écart 2",reportPanel());unknown.focus();await act(async()=>unknown.click());
    const preview=reportPanel().querySelector('[aria-label="Aperçu avant décision"]');assert.ok(preview);assert.ok(preview.textContent.includes("Base commune non prouvée"));assert.equal(preview.querySelectorAll("button,a,[draggable]").length,0);
    assert.equal(document.activeElement.id,"sync-conflict-resolution-title","focus sur le détail de l’écart sélectionné");
    assert.equal(unknown.getAttribute("aria-pressed"),"true");
    assert.equal(button("Conserver deux versions séparément",decision()).disabled,true);
    await click("Reporter la décision",decision());assert.match(decision().textContent,/Décision reportée/);
    await click("Annuler le choix",decision());assert.match(decision().textContent,/Choix annulé/);assert.equal(copyCalls,0);
    await click("Examiner l’écart 1",reportPanel());
    assert.equal(button("Conserver deux versions séparément",decision()).disabled,false);
    await click("Conserver deux versions séparément",decision());
    assert.equal(copyCalls,0,"le choix de conservation n’est pas une copie");
    await click("Choisir la première copie distincte",decision());
    assert.equal(copyCalls,1);assert.match(decision().textContent,/Sélection ou confirmation annulée/);
    mode="running";
    await click("Choisir la première copie distincte",decision());
    assert.equal(copyCalls,2);assert.match(decision().textContent,/#201.*attente/);
    assert.equal(button("Reporter la décision",decision()).disabled,true);
    assert.equal(button("Effacer l’analyse",reportPanel()).disabled,true);
    const globalCopy=button("Conserver une copie distincte");assert.equal(globalCopy.disabled,true);
    current=make(200,"published",hashB);await click("Actualiser la preuve",decision());
    assert.match(decision().textContent,/#201.*attente/);
    assert.ok(!decision().textContent.includes("#200"),"une tâche plus ancienne ne constitue pas une preuve");
    current=make(201,"published",hashA);await click("Actualiser la preuve",decision());
    assert.match(decision().textContent,/#201.*Copie vérifiée et publiée/);
    assert.ok(!decision().textContent.includes("C:/private"));assert.ok(!decision().textContent.includes("D:/private"));assert.ok(!decision().textContent.includes(hashA));
    mode="same-hash";await click("Choisir une autre version distincte",decision());
    assert.equal(copyCalls,3);assert.match(decision().textContent,/contenus identiques/);
    assert.equal([...decision().querySelectorAll("button")].some(b=>b.textContent.includes("Noter la conservation contrôlée")),false);
    mode="second";await click("Choisir une autre version distincte",decision());
    assert.equal(copyCalls,4);assert.match(decision().textContent,/Deux contenus différents copiés et vérifiés/);
    assert.equal(button("Noter la conservation contrôlée",decision()).disabled,true);
    const checkbox=decision().querySelector('input[type="checkbox"]');assert.ok(checkbox);await act(async()=>checkbox.click());
    assert.equal(button("Noter la conservation contrôlée",decision()).disabled,false);
    await click("Noter la conservation contrôlée",decision());
    assert.match(decision().textContent,/Conservation contrôlée par vous/);
    assert.ok(!decision().textContent.includes(hashB));assert.equal(regularCalls,0);assert.equal(copyCalls,4);
    await click("Annuler le choix",decision());
    assert.match(decision().textContent,/Choix annulé/);assert.match(decision().textContent,/#203.*Copie vérifiée et publiée/);
    assert.equal(copyCalls,4,"annuler le choix ne touche pas les copies");
    await click("Effacer l’analyse",reportPanel());assert.equal(reportPanel(),null);
    nextReport={source_entries:1,destination_entries:1,equal:1,source_changed:0,destination_changed:0,concurrent_change:0,source_absent:0,destination_absent:0,structural_conflict:0,indeterminate:0,history_revision:null,preview:[],preview_truncated:false};
    await click("Analyser les conflits");
    assert.match(reportPanel().textContent,/Aucun écart observé : aucune décision nécessaire/);
    assert.equal(decision(),null);assert.equal(copyCalls,4);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("Résolution indisponible : une observation prouvée ne permet pas de copier sans assistant natif",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {NativeSyncConflictReport}=await server.ssrLoadModule("/src/stitch/NativeSyncConflictReport.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(NativeSyncConflictReport,{report,onClear:()=>{}})));
    const row=document.querySelector('[aria-label="Examiner l’écart 1"]');assert.ok(row);
    await act(async()=>row.click());
    const panel=document.querySelector("#sync-conflict-resolution");
    assert.ok(panel);
    assert.ok(panel.textContent.includes("Assistant de copie distincte indisponible"));
    const buttons=[...panel.querySelectorAll("button")];
    assert.equal(buttons.find(b=>b.textContent.includes("Conserver deux versions")).disabled,true);
    assert.equal(buttons.find(b=>b.textContent.includes("Reporter")).disabled,false);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
