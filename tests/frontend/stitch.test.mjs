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

test("mode natif injecté, erreur IPC, analyse partielle et annulation", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/disques"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) {
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, cancelled=false, polls=0, chooses=0, volumeCalls=0, cancelCalls=0;
  let failList=true, failSnapshot=false;
  const api={
    listVolumes:async()=>{
      volumeCalls++;
      if(failList)throw "Inventaire test inaccessible";
      return [
        {id:"test-1",root:"X:\\",name:"Volume simulé par test",filesystem:"NTFS",kind:"Fixed",total_bytes:1000,free_bytes:250,removable:false},
        {id:"test-2",root:"Y:\\",name:"Volume sans mesure",filesystem:null,kind:null,total_bytes:null,free_bytes:null,removable:null},
      ];
    },
    chooseAndStart:async()=>++chooses===1?null:{scan_id:7,root:"X:\\Test"},
    snapshot:async id=>{
      assert.equal(id,7);polls++;
      if(failSnapshot)throw "Rapport test indisponible";
      return {scan_id:7,root:"X:\\Test",status:cancelled?"cancelled":"running",complete:false,entry_count:2,file_count:1,logical_bytes:0,allocated_bytes:null,issue_count:1,entries:[{path:"X:\\Test\\épreuve.txt",kind:"file",size:0}],issues:[{path:"X:\\Test\\locked",kind:"access_denied"}]};
    },
    cancel:async id=>{assert.equal(id,7);cancelCalls++;cancelled=true;},
  };
  const button=text=>Array.from(document.querySelectorAll("button")).find(el=>el.textContent.includes(text));
  async function click(text){const el=button(text);assert.ok(el,"Bouton absent : "+text);await act(async()=>el.click());}
  async function navigate(route){await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});}
  const text=()=>document.body.textContent;
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.ok(text().includes("Inventaire test inaccessible"));
    assert.ok(!text().includes("Samsung 990"));
    assert.equal(document.querySelector("[data-state-btn]"),null);
    failList=false;await click("Actualiser");
    assert.equal(document.querySelectorAll("[data-native-volume]").length,2);
    assert.ok(text().includes("250 o libres"));
    assert.ok(text().includes("Libre : indisponible"));
    assert.ok(text().includes("SMART non disponible"));
    assert.ok(!text().includes("SMART Sain"));
    assert.equal(volumeCalls,2);
    await click("Non amovibles");assert.equal(document.querySelectorAll("[data-native-volume]").length,1);
    await navigate("dashboard");
    assert.ok(!text().includes("7,36 To"));
    await click("Choisir un dossier");
    assert.equal(chooses,1);assert.equal(polls,0);
    failSnapshot=true;await click("Choisir un dossier");
    assert.equal(chooses,2);assert.equal(polls,1);
    assert.ok(text().includes("Rapport test indisponible"));
    await navigate("explorateur");
    assert.ok(text().includes("X:\\Test"));
    failSnapshot=false;await click("Actualiser le rapport");
    assert.ok(text().includes("épreuve.txt"));
    assert.ok(text().includes("access_denied"));
    assert.ok(text().includes("Rapport partiel"));
    assert.ok(text().includes("Taille logique0 o"));
    assert.ok(text().includes("Taille sur disqueIndisponible"));
    await click("Mode clair");
    assert.ok(!document.documentElement.classList.contains("dark"));
    await navigate("dashboard");
    assert.ok(text().includes("épreuve.txt"));
    await click("Annuler l’analyse");
    await act(async()=>{await new Promise(r=>setTimeout(r,450));});
    assert.equal(cancelCalls,1);assert.ok(text().includes("Analyse annulée"));
    const stoppedAt=polls;
    await act(async()=>{await new Promise(r=>setTimeout(r,450));});
    assert.equal(polls,stoppedAt);
    await navigate("doublons");
    assert.ok(text().includes("Fonctionnalité native non disponible"));
    assert.ok(!text().includes("Données fictives"));
    await navigate("explorateur");
    assert.ok(text().includes("Analyse annulée"));
  }finally{
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});
