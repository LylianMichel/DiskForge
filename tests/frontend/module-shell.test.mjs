import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

const paths=["dashboard","disques","treemap","explorateur","fichiers-volumineux","doublons","transfert","historique","jeux","rapports"];
const reserved=["fileforge","recherche","syncforge","synchronisation","sauvegardes","conflits","homecloud","homecloud/pairing","partages-cloud","restauration-cloud","parametres","syncforge/appareils","recherche?mot=foo"];
test("coque modulaire : seules les routes historiques sont actives",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/syncforge"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) {
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  const api=new Proxy({listVolumes:async()=>{calls.push("listVolumes");return [];}},{get(target,key){if(key in target)return target[key];if(key==="reportsApi"||key==="chooseLocalSyncPreview"||key==="cancelLocalSyncPreview")return undefined;return (...args)=>{calls.push([key,args]);return Promise.reject(Error("IPC inattendu"));};}});
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  const navPaths=()=>Array.from(document.querySelectorAll("nav a[data-live-route]"),a=>a.getAttribute("href").slice(2));
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const {FEATURE_FLAGS,MODULES,navigationSections,resolveShellRoute}=await server.ssrLoadModule("/src/stitch/moduleRegistry.ts");
    assert.equal(MODULES.diskforge.available,true);
    assert.equal(MODULES.fileforge.available,false);
    assert.equal(MODULES.syncforge.available,false);
    assert.equal(MODULES.homecloud.available,false);
    assert.ok(Object.entries(FEATURE_FLAGS).every(([key,v])=>key==="storage"?v===true:v===false));
    assert.ok(Object.isFrozen(FEATURE_FLAGS));
    assert.deepEqual(navigationSections("legacy")[0].entries.map(x=>x.page),paths);
    const grouped=navigationSections("grouped");
    assert.deepEqual(grouped.map(x=>x.group),["Analyse","Fichiers","Opérations","Intégrations"]);
    assert.deepEqual(grouped.flatMap(x=>x.entries.map(x=>x.page)).sort(),[...paths].sort());
    assert.equal(resolveShellRoute("#/explorateur").page,"explorateur");
    assert.equal(resolveShellRoute("#/inconnue").page,"dashboard");
    localStorage.setItem("fileforge","true");
    localStorage.setItem("syncforge","true");
    localStorage.setItem("diskforge-theme","light");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    for(const route of reserved){
      await navigate(route);
      assert.match(document.querySelector("main [role=status]").textContent,/Indisponible/);
      assert.ok(!document.body.textContent.includes("Données fictives"));
      assert.deepEqual(navPaths().sort(),[...paths].sort());
      assert.equal(document.querySelector('nav [data-live-route][aria-current=page]'),null);
      assert.deepEqual(calls,[]);
      assert.equal(document.querySelectorAll("nav a[data-future-route]").length,6);
    }
    assert.equal(localStorage.getItem("diskforge-theme"),"light");
    assert.equal(document.documentElement.classList.contains("dark"),false);
    await navigate("dashboard");
    assert.deepEqual(calls,["listVolumes"]);
    assert.equal(document.querySelector('nav [aria-current=page]').getAttribute("href"),"#/dashboard");
    await navigate("synchronisation");
    assert.deepEqual(calls,["listVolumes"]);
    await navigate("dashboard");
    assert.deepEqual(calls,["listVolumes"]); // Existing native state stays mounted.
    await act(async()=>root.unmount()); root=createRoot(document.getElementById("root"));
    await navigate("fileforge");
    await act(async()=>root.render(React.createElement(App,{adapter:null})));
    assert.match(document.querySelector("main [role=status]").textContent,/Indisponible/);
    assert.ok(!document.querySelector("main").textContent.includes("Données fictives"));
    await navigate("explorateur");
    assert.match(document.querySelector("h1").textContent,/Explorateur/);
    assert.match(document.querySelector("header").textContent,/Données fictives/);
    assert.equal(document.querySelector('[aria-label="FileForge navigation"]'),null,"FileForge OFF: la fixture ne se monte pas dans l’explorateur historique");
    assert.deepEqual(navPaths().sort(),[...paths].sort());
  } finally{
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});
