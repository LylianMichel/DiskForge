import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("navigation Stitch, volumes et états sans accès système", async () => {
  const dom = new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>", {url:"http://localhost/#/disques"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) {
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const errors=[];
  const oldError=console.error;
  console.error=(...args)=>{errors.push(args.join(" "));oldError(...args);};
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App)));
    const click=async selector=>{
      const element=document.querySelector(selector);
      assert.ok(element,"Élément absent : "+selector);
      await act(async()=>element.click());
    };
    const cards=()=>document.querySelectorAll('article[data-disk-type]');
    const shown=()=>document.querySelector('[data-state-panel="normal"]').hidden===false;
    assert.equal(cards().length,4);
    assert.ok(document.body.textContent.includes("327 Go libres"));
    const offline=Array.from(cards()).find(card=>card.textContent.includes("Hors ligne"));
    assert.ok(offline.textContent.includes("Données indisponibles"));
    assert.ok(!offline.textContent.includes("0 Go libres"));
    await click('[data-disk-filter="nvme"]');assert.equal(cards().length,2);
    assert.ok([...cards()].every(c=>c.dataset.diskType==="nvme"));
    await click('[data-disk-filter="hdd"]');assert.equal(cards().length,2);
    assert.ok([...cards()].every(c=>c.dataset.diskType==="hdd"));
    await click('[data-disk-filter="all"]');assert.equal(cards().length,4);
    for(const state of ["loading","error","unavailable"]){
      await click('[data-state-btn="'+state+'"]');
      assert.equal(document.querySelector('[data-state-panel="'+state+'"]').hidden,false);
      assert.equal(shown(),false);
    }
    await click('[data-state-panel="unavailable"] [data-retry-btn]');assert.equal(shown(),true);
    assert.ok(document.documentElement.classList.contains("dark"));
    await click("#theme-toggle");assert.equal(localStorage.getItem("diskforge-theme"),"light");
    assert.ok(!document.documentElement.classList.contains("dark"));
    await click("#sidebar-toggle");assert.equal(document.getElementById("sidebar-toggle").getAttribute("aria-expanded"),"false");
    assert.equal(document.querySelector('nav a[href="#/disques"]').getAttribute("aria-label"),"Disques");
    const screens={"dashboard":"Tableau de bord","treemap":"Cartographie Treemap","explorateur":"Explorateur de fichiers","fichiers-volumineux":"Fichiers volumineux","doublons":"Doublons","transfert":"Assistant de transfert","historique":"Historique",disques:"Disques"};
    for (const [route,header] of Object.entries(screens)){
      await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
      assert.ok(document.querySelector("h1").textContent.includes(header));
      assert.ok(document.querySelector("header").textContent.includes("Données fictives"));
      assert.equal(document.querySelector('nav a[aria-current="page"]').getAttribute("href"),"#/"+route);
    }
    assert.deepEqual(errors,[]);
  } finally{
    if(root) await act(async()=>root.unmount());
    console.error=oldError;await server.close();dom.window.close();
  }
});
