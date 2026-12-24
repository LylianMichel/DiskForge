import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Storage Suite V2 : six écrans SyncForge/HomeCloud d'information sans effet ou télémetrie fictive",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/synchronisation"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,calls=[];
  const api=new Proxy({listVolumes:async()=>{calls.push("volumes");return [];}},{get(t,key){return key in t?t[key]:undefined;}});
  const paths=[
    ["synchronisation","Synchronisation locale","Paires de synchronisation"],
    ["conflits","Aperçu des différences","Différences observées"],
    ["sauvegardes","Sauvegardes & historique","Historique des instantanés"],
    ["homecloud","Explorateur Cloud & NAS","Explorateur distant"],
    ["partages-cloud","Partages & contrôle","Ressources partagées"],
    ["restauration-cloud","Restauration de sauvegardes","Contenu sélectionné pour restauration"]
  ];
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    for(const [route,title,table] of paths){
      await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
      assert.ok(document.querySelector("h1").textContent.includes(title));
      assert.ok(document.querySelector('[aria-label="'+table+'"]'));
      assert.ok(document.querySelector("main [role=status]").textContent.includes("Indisponible"));
      const unavailableActions=document.querySelectorAll('header button[aria-label$=" — indisponible"]');
      assert.equal(unavailableActions.length,1,"Une seule action future représentée, même avec le conteneur d’aide");
      assert.equal(unavailableActions[0].disabled,true,"L’action future reste désactivée");
      assert.equal(document.querySelector('[data-future-route="'+route+'"]').getAttribute("aria-current"),"page");
      assert.equal(document.querySelector('nav [data-live-route][aria-current=page]'),null);
      assert.deepEqual(calls,[]);
      assert.doesNotMatch(document.querySelector("main").textContent,/HomeLab-NAS|BLAKE3 OK|Workstation Daily|TLS 1.3 actif|2,4 ms/);
    }
    await act(async()=>document.querySelector(".appearance-panel summary").click());
    const light=[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Clair doux"));
    assert.ok(light);await act(async()=>light.click());
    assert.equal(document.documentElement.classList.contains("dark"),false);
    assert.deepEqual(calls,[]);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
