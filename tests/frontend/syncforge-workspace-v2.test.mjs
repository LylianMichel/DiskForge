import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("SyncForge V2 : aperçu natif explicite partagé entre synchronisation et conflits, sans aucune écriture",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/synchronisation"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,resolvePreview,calls=[];
  const data={source_entries:2,destination_entries:2,source_bytes:5,destination_bytes:5,equal:1,source_only:0,destination_only:0,different:1,conflicts:0,preview:[{kind:"content_different",source:"fixture.txt",destination:"fixture.txt"}],preview_truncated:false};
  const api={
    listVolumes:async()=>{calls.push("volumes");return [];},
    chooseLocalSyncPreview:async(...args)=>{assert.deepEqual(args,[]);calls.push("preview");return new Promise(resolve=>{resolvePreview=resolve;});},
    cancelLocalSyncPreview:async(...args)=>{assert.deepEqual(args,[]);calls.push("cancel");resolvePreview(null);},
    chooseTransfer:async()=>{calls.push("unexpected copy");throw Error("copy forbidden");}
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{await act(async()=>button(text).click());};
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.deepEqual(calls,[]);
    assert.match(document.querySelector("main [role=status]").textContent,/Aperçu local disponible.*aucune synchronisation automatique ni connexion réseau/);
    assert.match(document.querySelector("footer").textContent,/Outils locaux, actions à confirmer/);
    assert.match(document.querySelector("#app-sidebar").textContent,/Outils locaux · actions explicites/);
    assert.doesNotMatch(document.querySelector("main").textContent,/actions de résolution indisponibles|Aucune copie, suppression, écrasement, planification/);
    assert.deepEqual(calls,[]);
    await click("Prévisualiser deux dossiers");
    assert.deepEqual(calls,["preview"]);
    await navigate("conflits");
    assert.deepEqual(calls,["preview"],"changement de vue ne cancelle pas et ne redémarre pas la lecture");
    assert.equal(button("Prévisualiser deux dossiers").disabled,true);
    await act(async()=>resolvePreview(data));
    assert.match(document.querySelector('[aria-label="Différences observées"]').textContent,/fixture.txt/);
    assert.ok(button("Résoudre les conflits").disabled);
    await navigate("synchronisation");
    assert.match(document.querySelector('[aria-label="Différences observées"]').textContent,/fixture.txt/);
    assert.ok(button("Nouvelle paire").disabled);
    assert.deepEqual(calls,["preview"]);
    await navigate("sauvegardes");
    assert.equal(document.querySelector('[aria-label="Différences observées"]'),null);
    assert.match(document.querySelector("main [role=status]").textContent,/Indisponible/);
    assert.ok([...document.querySelectorAll("main a")].some(a=>a.getAttribute("href")==="#/synchronisation"&&a.textContent.includes("journal SyncForge")));
    assert.deepEqual(calls,["preview"]);
    await navigate("syncforge/appareils");
    assert.equal(document.querySelector('[aria-label="Aperçu local SyncForge"]'),null,"deep link non exact reste informatif");
    await navigate("homecloud");
    assert.deepEqual(calls,["preview"]);
    await navigate("conflits");
    await click("Prévisualiser deux dossiers");
    assert.deepEqual(calls,["preview","preview"]);
    await navigate("homecloud");
    assert.deepEqual(calls,["preview","preview","cancel"]);
    await navigate("dashboard");
    assert.deepEqual(calls,["preview","preview","cancel","volumes"]);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
