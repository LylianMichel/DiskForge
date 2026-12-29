import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("FileForge layout is opt-in and restores only after a fresh explicit root selection", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,loadCalls=0,clearCalls=0,chooseCalls=0,lists=[],saves=[],closeCalls=[];
  let stored=null,nextSelection={root_id:"root-1",initial_parent:null},loadFailure=false,delayLoad=null;
  const fileForgeApi={
    layout:{
      async load(){loadCalls++;if(loadFailure)throw Error("broken db");if(delayLoad)return await delayLoad;return stored;},
      async save(value){saves.push(structuredClone(value));stored=structuredClone(value);},
      async clear(){clearCalls++;stored=null;},
    },
    async choose(origin){chooseCalls++;assert.equal(origin,null);return nextSelection;},
    async close(id){closeCalls.push(id);},
    async list(request){
      lists.push(structuredClone(request));
      return {offset:request.offset,total:1,items:[{entry_ref:{id:"file",root_id:request.root_id},display_path:"X:/fixture/"+request.root_id+".txt",kind:"file",size_bytes:32,modified_unix_seconds:null}]};
    },
    async inspect(ref){return {entry_ref:ref,label:"fixture",kind:"file",size_bytes:32,modified_unix_seconds:null};},
    async breadcrumb(){return [{label:"Racine sélectionnée",entry_ref:null}];}
  };
  const button=(text,within=document)=>Array.from(within.querySelectorAll("button")).find(b=>b.textContent.trim()===text);
  const click=async(text,within=document)=>{const el=button(text,within);assert.ok(el,text);assert.equal(el.disabled,false);await act(async()=>el.click());};
  const visibleLeft=()=>document.querySelector('[aria-label="Panneau gauche FileForge"] > div:not([hidden])');
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    const mount=()=>act(async()=>reactRoot.render(React.createElement(App,{adapter:{listVolumes:async()=>[],fileForgeApi}})));
    await mount();
    assert.equal(loadCalls,0);assert.equal(chooseCalls,0);assert.equal(lists.length,0);assert.equal(saves.length,0);
    await click("Charger la disposition");
    assert.equal(loadCalls,1);assert.equal(chooseCalls,0);assert.equal(lists.length,0);assert.ok(document.body.textContent.includes("Aucune disposition enregistrée"));
    await click("Choisir la racine FileForge");
    assert.equal(chooseCalls,1);
    await click("Nouvel onglet");await click("Grille",visibleLeft());await click("Double panneau");
    const right=document.querySelector('[aria-label="Panneau droit FileForge"]');
    await click("Grille",right);
    assert.equal(saves.length,0);
    await click("Enregistrer la disposition");
    assert.deepEqual(saves,[{version:1,tabs:["list","grid"],active:1,right_mode:"grid"}]);
    assert.ok(!JSON.stringify(saves).includes("root-1"));
    assert.ok(!JSON.stringify(saves).includes("fixture"));
    await click("Fermer la racine FileForge");
    assert.deepEqual(closeCalls,["root-1"]);
    assert.equal(document.querySelector('[aria-label="Panneau droit FileForge"]'),null);
    // Simulated restart: new React root and same persisted native metadata.
    await act(async()=>reactRoot.unmount());reactRoot=createRoot(document.getElementById("root"));
    const before=lists.length;await mount();
    assert.equal(chooseCalls,1);assert.equal(lists.length,before);assert.equal(loadCalls,1);
    await click("Charger la disposition");
    assert.equal(loadCalls,2);assert.equal(chooseCalls,1);assert.equal(lists.length,before);
    nextSelection=null;
    await click("Choisir une racine et appliquer la disposition");
    assert.equal(chooseCalls,2);assert.equal(lists.length,before);
    assert.ok(button("Choisir une racine et appliquer la disposition"));
    nextSelection={root_id:"root-2",initial_parent:null};
    await click("Choisir une racine et appliquer la disposition");
    assert.equal(chooseCalls,3);assert.ok(lists.length>before);
    assert.ok(lists.slice(before).every(r=>r.root_id==="root-2"&&r.parent===null));
    assert.equal(button("Onglet 2").getAttribute("aria-pressed"),"true");
    assert.ok(visibleLeft().querySelector('[data-fileforge-mode="grid"]'));
    assert.ok(document.querySelector('[aria-label="Panneau droit FileForge"] [data-fileforge-mode="grid"]'));
    assert.equal(saves.length,1,"no implicit save on restore");
    await click("Fermer la racine FileForge");
    assert.deepEqual(closeCalls,["root-1","root-2"]);
    const prevLists=lists.length,prevChoose=chooseCalls;
    stored={version:1,tabs:["list"],active:0,right_mode:null,root_id:"root-1"};
    await click("Charger la disposition");
    assert.ok(document.body.textContent.includes("Disposition indisponible ou invalide"));
    assert.equal(button("Choisir une racine et appliquer la disposition"),undefined);
    assert.equal(lists.length,prevLists);assert.equal(chooseCalls,prevChoose);
    loadFailure=true;
    await click("Charger la disposition");
    assert.ok(document.body.textContent.includes("Disposition indisponible ou invalide"));
    assert.equal(chooseCalls,prevChoose);
    loadFailure=false;
    await click("Effacer la disposition enregistrée");
    assert.equal(clearCalls,1);assert.equal(stored,null);
    assert.equal(lists.length,prevLists);assert.equal(chooseCalls,prevChoose);
    // A delayed layout response from a closed panel must never attach to a
    // different (ordinary) native choice, or survive the next root closure.
    let release;
    delayLoad=new Promise(resolve=>release=resolve);
    await click("Charger la disposition");
    nextSelection={root_id:"root-3",initial_parent:null};
    await click("Choisir la racine FileForge");
    await act(async()=>release({version:1,tabs:["grid","grid"],active:1,right_mode:"grid"}));
    assert.equal(chooseCalls,prevChoose+1);
    assert.equal(button("Onglet 2"),undefined);
    const {MAX_LAYOUT_TABS}=await server.ssrLoadModule("/src/stitch/fileForgeSessionApi.ts");
    assert.ok(MAX_LAYOUT_TABS>1);
    const addTab=button("Nouvel onglet");
    for(let id=2;id<=MAX_LAYOUT_TABS;id++){
      addTab.focus();
      await click("Nouvel onglet");
    }
    const lastTab=button("Onglet "+MAX_LAYOUT_TABS);
    assert.equal(addTab.disabled,true);
    assert.equal(lastTab.getAttribute("aria-pressed"),"true");
    assert.ok(document.activeElement===lastTab,"focus on the new active tab when the add control becomes disabled");
    assert.equal(document.querySelector('[aria-label="Panneau droit FileForge"]'),null);
    await click("Fermer la racine FileForge");
    assert.equal(button("Choisir une racine et appliquer la disposition"),undefined);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("strict FileForge layout wire rejects invalid rows and non-metadata properties",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {checkLayout}=await server.ssrLoadModule("/src/stitch/fileForgeSessionApi.ts");
    const base={version:1,tabs:["list"],active:0,right_mode:null};
    assert.deepEqual(checkLayout(base),base);
    for(const bad of [
      {...base,version:2},{...base,tabs:[]},{...base,tabs:Array(9).fill("grid")},{...base,tabs:["../secret"]},
      {...base,tabs:Array(1)},{...base,active:-1},{...base,active:1},{...base,active:NaN},
      {...base,right_mode:"root-1"},{...base,history:["secret"]},{...base,root_id:"root-1"},{...base,password:"secret"},
      {version:1,tabs:["list"],active:0},null,
    ])assert.throws(()=>checkLayout(bad));
  }finally{await server.close();}
});
