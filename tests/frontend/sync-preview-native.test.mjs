import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("SyncForge local: selection explicite, différences bornées, refus, annulation et aucune action",async t=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,choices=0,cancels=0,records=0,purges=0,watches=0,conflictChecks=0,distinctCalls=0,resolveJob,delayCancel=false,mode="cancelled";
  const report={source_entries:3,destination_entries:3,source_bytes:5,destination_bytes:5,equal:1,source_only:1,destination_only:1,different:0,conflicts:1,preview:[
    {kind:"source_only",source:"new.txt",destination:null},
    {kind:"destination_only",source:null,destination:"keep.txt"},
    {kind:"case_conflict",source:"Case.txt",destination:"case.txt"}
  ],preview_truncated:false};
  const api={
    listVolumes:async()=>[],transferStatus:async()=>null,
    fileForgeApi:{choose:async()=>{throw new Error("No root selected");},close:async()=>{},list:async()=>({offset:0,total:0,items:[]}),inspect:async()=>{throw new Error("No entry selected");},breadcrumb:async()=>[]},
    chooseTransfer:async()=>{throw new Error("No mutation permitted");},
    chooseDistinctCopy:async(...args)=>{assert.deepEqual(args,[]);distinctCalls++;return null;},
    chooseDirectoryComparison:async()=>{throw new Error("Other comparison cannot run during preview");},
    cancelDirectoryComparison:async()=>{},
    chooseLocalSyncPreview:async(...args)=>{
      assert.deepEqual(args,[]);choices++;
      if(mode==="cancelled")return null;
      if(mode==="malformed")return {...report,preview:[{kind:"source_only",source:"../outside",destination:null},...report.preview.slice(1)]};
      return new Promise(resolve=>{resolveJob=resolve;});
    },
    chooseAndRecordLocalSync:async(...args)=>{assert.deepEqual(args,[]);records++;return {...report,history:{revision:1,new_versions:6,unchanged:0,absent:0,history_count:6}};},
    chooseAndWatchLocalSync:async(...args)=>{assert.deepEqual(args,[]);watches++;return {status:"cancelled",observations:1,notifications:2,last_version:{revision:1,new_versions:6,unchanged:0,absent:0,history_count:6}};},
    chooseAndInspectSyncConflicts:async(...args)=>{assert.deepEqual(args,[]);conflictChecks++;return {source_entries:2,destination_entries:2,equal:0,source_changed:0,destination_changed:0,concurrent_change:1,source_absent:0,destination_absent:0,structural_conflict:0,indeterminate:1,history_revision:2,preview:[{kind:"concurrent_change",source:"edited.txt",destination:"edited.txt",base_revision:1},{kind:"indeterminate",source:"new.txt",destination:"new.txt",base_revision:null}],preview_truncated:false};},
    clearLocalSyncHistory:async(...args)=>{assert.deepEqual(args,[]);purges++;return true;},
    cancelLocalSyncPreview:async(...args)=>{assert.deepEqual(args,[]);cancels++;if(!delayCancel)resolveJob(report);}
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{await act(async()=>button(text).click());};
  const navigate=async page=>{await act(async()=>{window.location.hash="#/"+page;window.dispatchEvent(new window.Event("hashchange"));});};
  const panel=()=>document.querySelector('[aria-label="Aperçu local SyncForge"]');
  const content=()=>panel().textContent;
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(choices,0);assert.equal(records,0);assert.equal(purges,0);assert.equal(watches,0);assert.equal(conflictChecks,0);assert.equal(distinctCalls,0);assert.ok(content().includes("Aucune copie"));
    await click("Observer et enregistrer les versions");
    assert.equal(records,1);assert.equal(choices,0);assert.ok(content().includes("révision 1"));assert.ok(content().includes("6 nouvelles versions"));
    await click("Effacer l’aperçu");assert.equal(purges,0);assert.ok(!content().includes("révision 1"));
    await click("Effacer l’historique local");assert.equal(purges,1);assert.ok(content().includes("Historique local effacé"));
    await click("Surveiller deux dossiers");assert.equal(watches,1);assert.equal(records,1);assert.equal(choices,0);assert.ok(content().includes("1 observations confirmées"));assert.ok(content().includes("Dernière révision enregistrée : 1"));assert.ok(content().includes("Arrêt demandé."));
    await click("Analyser les conflits");assert.equal(conflictChecks,1);assert.equal(records,1);assert.ok(content().includes("edited.txt"));assert.ok(content().includes("Base commune indéterminée"));assert.ok(content().includes("aucun")||content().includes("Aucun"));
    const handoff=panel().querySelector('a[href="#/transfert"]');assert.ok(handoff);assert.equal(distinctCalls,0);
    await act(async()=>handoff.click());assert.equal(distinctCalls,0,"a conflict observation never authorizes or begins the copy");
    await click("Conserver une copie distincte");assert.equal(distinctCalls,1);assert.ok(document.body.textContent.includes("Aucune nouvelle copie"));
    await click("Effacer l’analyse");assert.ok(!content().includes("edited.txt"));
    await click("Prévisualiser deux dossiers");assert.equal(choices,1);assert.ok(content().includes("annulée"));
    mode="running";
    await click("Prévisualiser deux dossiers");
    assert.equal(button("Choisir un fichier").disabled,true);
    assert.equal(button("Choisir deux dossiers").disabled,true);
    assert.equal(button("Prévisualiser deux dossiers").disabled,true);
    await act(async()=>resolveJob(report));
    assert.ok(content().includes("new.txt"));assert.ok(content().includes("keep.txt"));assert.ok(content().includes("Conflit de casse"));
    assert.deepEqual(Array.from(panel().querySelectorAll('[aria-label="Différences observées"] button')).map(b=>b.textContent),["Effacer l’aperçu"]);
    await click("Effacer l’aperçu");assert.ok(!content().includes("keep.txt"));
    mode="malformed";
    await click("Prévisualiser deux dossiers");
    assert.ok(content().includes("Aperçu natif invalide"));assert.ok(!content().includes("../outside"));
    mode="running";
    await click("Prévisualiser deux dossiers");
    await click("Annuler l’aperçu");assert.equal(cancels,1);
    assert.ok(content().includes("aucun aperçu confirmé"));assert.ok(!content().includes("new.txt"));
    assert.equal(button("Choisir un fichier").disabled,false);
    delayCancel=true;
    await click("Prévisualiser deux dossiers");
    await navigate("explorateur");
    assert.equal(cancels,2,"la navigation demande l’annulation de l’aperçu");
    assert.equal(button("Copier un fichier").disabled,true,"la lecture précédente n’a pas encore rendu son permis");
    await navigate("transfert");
    assert.equal(button("Prévisualiser deux dossiers").disabled,true,"aucun nouvel aperçu avant la fin du précédent");
    assert.equal(button("Choisir deux dossiers").disabled,true);
    await act(async()=>resolveJob(null));
    assert.equal(button("Choisir un fichier").disabled,false);
    assert.equal(button("Prévisualiser deux dossiers").disabled,false);

    const sentinel=String.raw`C:\QA-fictive\secret-sync.fixture`;
    for(const [method,label,message] of [
      ["chooseLocalSyncPreview","Prévisualiser deux dossiers","Aperçu local indisponible."],
      ["chooseAndRecordLocalSync","Observer et enregistrer les versions","Enregistrement des versions non confirmé."],
      ["chooseAndWatchLocalSync","Surveiller deux dossiers","Surveillance locale non confirmée."],
      ["chooseAndInspectSyncConflicts","Analyser les conflits","Analyse des conflits non confirmée."],
      ["clearLocalSyncHistory","Effacer l’historique local","Effacement de l’historique non confirmé."],
    ]){
      await t.test(method,async()=>{
        let attempts=0;
        const rejecting={...api,[method]:async()=>{attempts++;throw new Error(sentinel);}};
        await act(async()=>root.render(React.createElement(App,{key:method,adapter:rejecting})));
        await click(label);
        assert.equal(attempts,1);
        assert.ok(!document.body.textContent.includes(sentinel),"Le détail natif brut doit rester masqué");
        const alert=panel().querySelector('[role="alert"]');
        assert.ok(alert?.textContent.includes(message));
        assert.ok(!content().includes("Historique local effacé"));
        assert.equal(button(label).disabled,false);
      });
    }

  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
