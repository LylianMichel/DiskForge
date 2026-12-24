import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("détection locale seulement sur clic, résultats partiels et sélection de secours", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/jeux"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, mode="normal", discoverCalls=0, manualCalls=0;
  const game={id:"steam:42",title:"Jeu de test détection",client:"steam",installation_path:"D:\\Fixture\\common\\Jeu",size_bytes:null,provenance:"Index local Steam",installed:false,directory_classification:{code:"installed_application",explanation:"Observation uniquement"},migration_plan:{decision:"source_unverified",explanation:"Déplacement refusé",support_url:null,steps:[]}};
  const report={games:[game],clients:["steam"],diagnostics:[],source:"D:\\Fixture\\steamapps",complete:true};
  const api={listVolumes:async()=>[],discoverGameLibraries:async()=>{
    discoverCalls++;
    if(mode==="error")throw Error("Détection inaccessible");
    if(mode==="bad")return {reports:[],clients:[],issues:[]};
    if(mode==="badrow")return {reports:[{...report,games:[null]}],clients:[{client:"steam",status:"detected"},{client:"epic_games",status:"not_detected"}],issues:[]};
    return {reports:mode==="empty"?[]:mode==="known"?[{...report,games:[{...game,size_bytes:0}]}]:mode==="mixed"?[{...report,games:[game,{...game,id:"steam:43",title:"Autre jeu",size_bytes:123}]},{...report,source:"C:\\Fixture\\steamapps",games:[{...game,id:"steam:43",title:"Autre jeu",size_bytes:123}]}]:[report],clients:[{client:"steam",status:mode==="empty"?"not_detected":"detected"},{client:"epic_games",status:mode==="mixed"||mode==="known"?"not_detected":"partial"}],issues:mode==="mixed"||mode==="known"?[]:[{client:"epic_games",code:"known_folder_unavailable"}]};
  },chooseGameLibrary:async()=>{manualCalls++; return {...report,games:[{...game,id:"steam:43",title:"Jeu manuel"}],source:"E:\\Secours\\steamapps"};}};
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el);assert.equal(el.disabled,false);await act(async()=>el.click());};
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(discoverCalls,0);assert.equal(manualCalls,0);
    await click("Détecter mes bibliothèques");assert.equal(discoverCalls,1);
    assert.ok(document.body.textContent.includes("Jeu de test détection"));
    assert.equal(document.querySelector('[data-discovery-client="epic_games"]').dataset.discoveryStatus,"partial");
    assert.equal(button("Migration assistée indisponible").disabled,true);
    assert.ok(document.querySelector("[data-game-size-source]").textContent.includes("Taille inconnue"));
    mode="mixed";await click("Détecter mes bibliothèques");
    assert.ok(document.querySelector('[aria-label="Résumé des bibliothèques"]').textContent.includes("Indisponible"));
    assert.ok(document.body.textContent.includes("Résultats partiels"));
    mode="known";await click("Détecter mes bibliothèques");
    assert.ok(document.querySelector("[data-game-size-source]").textContent.includes("Steam SizeOnDisk"));
    assert.ok(!document.querySelector('[aria-label="Résumé des bibliothèques"]').textContent.includes("Indisponible"));
    mode="normal";
    await click("Steam : steamapps");assert.equal(manualCalls,1);assert.ok(document.body.textContent.includes("Jeu manuel"));
    mode="empty";await click("Détecter mes bibliothèques");assert.equal(discoverCalls,4);
    assert.ok(!document.body.textContent.includes("Jeu de test détection"));assert.ok(document.body.textContent.includes("Jeu manuel"));
    assert.equal(document.querySelector('[data-discovery-client="steam"]').dataset.discoveryStatus,"not_detected");
    mode="error";await click("Détecter mes bibliothèques");assert.ok(document.body.textContent.includes("Détection inaccessible"));assert.ok(document.body.textContent.includes("Jeu manuel"));
    mode="bad";await click("Détecter mes bibliothèques");assert.ok(document.body.textContent.includes("Résultat de détection invalide"));
    mode="badrow";await click("Détecter mes bibliothèques");assert.ok(document.body.textContent.includes("Résultat de détection invalide"));
    assert.equal(button("Migration assistée indisponible").disabled,true);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
