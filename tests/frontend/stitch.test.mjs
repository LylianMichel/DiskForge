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
      if (["dashboard","disques","doublons","treemap"].includes(route)){
        const responsiveHeader=document.querySelector("h1").closest("header");
        const stateControls=responsiveHeader.querySelector('[role="group"]');
        assert.ok(responsiveHeader.classList.contains("min-h-14")&&responsiveHeader.classList.contains("flex-wrap"));
        assert.ok(stateControls.classList.contains("flex-wrap")&&stateControls.parentElement.classList.contains("flex-wrap"));
        assert.equal(responsiveHeader.querySelectorAll("[data-state-btn]").length,4);
        assert.ok(responsiveHeader.querySelector("#theme-toggle"));
      }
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
  const fileRows=[{path:"X:\\Test\\épreuve.txt",size:0,mtime:null}];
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
    files:async(id,sort,page,largeOnly)=>({scan_id:id,total:largeOnly?0:1,page,page_size:100,files:largeOnly?[]:fileRows}),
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
    assert.ok(text().includes("Vérification des doublons"));
    assert.equal(button("Vérifier les doublons").disabled,true);
    assert.ok(!text().includes("Données fictives"));
    await navigate("explorateur");
    assert.ok(text().includes("Analyse annulée"));
  }finally{
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});

test("cartographie native proportionnelle et tableau des fichiers paginé et triable", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/treemap"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) {
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,error=false,lastFilters={};
  const queries=[];
  const big={path:"X:\\Test\\big.bin",size:2_000_000_000,mtime:1700000000};
  const small={path:"X:\\Test\\small.txt",size:5,mtime:null};
  const folders=[{label:"Documents",path:"X:\\Test\\Documents",file_count:1,logical_bytes:75},{label:"Fichiers à la racine",path:"X:\\Test",file_count:1,logical_bytes:25}];
  const api={
    listVolumes:async()=>[],
    chooseAndStart:async()=>({scan_id:8,root:"X:\\Test"}),
    snapshot:async()=>({scan_id:8,root:"X:\\Test",status:"completed",complete:true,file_count:2,entry_count:2,logical_bytes:100,allocated_bytes:null,issue_count:0,issues:[],entries:[],visualization:{folders,types:[{label:".bin",path:null,file_count:2,logical_bytes:100}]}}),
    cancel:async()=>{},
    files:async(id,sort,page,largeOnly,filters)=>{
      lastFilters=filters??{};
      queries.push({id,sort,page,largeOnly});
      if(error)throw "Erreur test du tableau";
      if(filters?.extension)return {scan_id:id,total:filters.extension===".bin"?1:0,page,page_size:100,files:filters.extension===".bin"?[big]:[]};
      return {scan_id:id,total:largeOnly?1:101,page,page_size:100,files:largeOnly?[big]:page===1?[small]:[big,small]};
    }
  };
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el,text);await act(async()=>el.click());};
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const {layoutTreemap}=await server.ssrLoadModule("/src/stitch/NativeVisualization.tsx");
    const tiles=layoutTreemap(folders);
    assert.equal(tiles.length,2);
    assert.equal(tiles[0].w*tiles[0].h,7500);
    assert.equal(tiles[1].w*tiles[1].h,2500);
    assert.deepEqual(layoutTreemap([{label:"unknown",logical_bytes:null,file_count:1,path:null}]),[]);
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.ok(document.body.textContent.includes("Aucun dossier analysé"));
    await click("Analyser un dossier");
    assert.equal(document.querySelectorAll("[data-native-block]").length,2);
    await act(async()=>document.querySelector("[data-native-block='0']").click());
    assert.ok(document.body.textContent.includes("75 %"));
    await click("Types");
    assert.equal(document.querySelectorAll("[data-native-block]").length,1);
    await navigate("fichiers-volumineux");
    assert.ok(document.body.textContent.includes("big.bin"));
    assert.deepEqual(queries.at(-1),{id:8,sort:"size-desc",page:0,largeOnly:true});
    await click("Taille");
    assert.equal(queries.at(-1).sort,"size-asc");
    await navigate("explorateur");
    assert.equal(queries.at(-1).largeOnly,false);
    await act(async()=>document.querySelector("[aria-label='Page suivante']").click());
    assert.equal(queries.at(-1).page,1);
    assert.ok(document.body.textContent.includes("small.txt"));
    const form=document.querySelector('form[aria-label="Filtres de recherche native"]');
    form.elements.extension.value=".bin";
    form.elements.path.value="Test";
    form.elements.modified_from.value="2023-11-14";
    form.elements.modified_until.value="2023-11-14";
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
    assert.equal(queries.at(-1).page,0);
    assert.equal(lastFilters.extension,".bin");
    assert.equal(lastFilters.path_contains,"Test");
    assert.equal(lastFilters.modified_from,1699920000);
    assert.equal(lastFilters.modified_before,1700006400);
    assert.ok(document.body.textContent.includes("big.bin"));
    assert.ok(!document.body.textContent.includes("small.txt"));
    await click("Modifié (UTC)");
    assert.equal(queries.at(-1).sort,"date-desc");
    const count=queries.length;
    form.elements.modified_until.value="2023-11-13";
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
    assert.equal(queries.length,count);
    assert.ok(document.body.textContent.includes("Vérifiez l’extension et la période"));
    await act(async()=>form.reset());
    assert.deepEqual(lastFilters,{});
    await act(async()=>document.querySelector("[aria-label='Page suivante']").click());
    error=true;
    await act(async()=>document.querySelector("[aria-label='Page précédente']").click());
    assert.ok(document.body.textContent.includes("Erreur test du tableau"));
    error=false;await click("Réessayer");
    assert.ok(document.body.textContent.includes("big.bin"));
  }finally{
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});

test("cache local, ancienneté et rafraîchissement du scan", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) {
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,hasCache=false,saves=0,clears=0;
  const cached={scan_id:5,root:"X:\\Test",status:"completed",complete:true,file_count:1,entry_count:1,logical_bytes:3,allocated_bytes:null,issue_count:0,issues:[],entries:[],visualization:{folders:[],types:[]},cached:true,scanned_at:1700000000};
  const originalNow=Date.now;
  let clock=originalNow();
  const fresh={...cached,scan_id:6,cached:false,logical_bytes:6,scanned_at:Math.floor(clock/1000)};
  const api={
    listVolumes:async()=>[],
    chooseAndStart:async()=>({scan_id:6,root:fresh.root}),
    snapshot:async id=>id===5?cached:fresh,
    cancel:async()=>{},
    files:async(id,sort,page)=>({scan_id:id,total:0,page,page_size:100,files:[]}),
    saveCache:async id=>{assert.equal(id,5);saves++;hasCache=true;},
    loadCache:async()=>hasCache?cached:null,
    clearCache:async()=>{clears++;hasCache=false;},
  };
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el,text);await act(async()=>el.click());};
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const {scanAge}=await server.ssrLoadModule("/src/stitch/NativeScreens.tsx");
    assert.equal(scanAge(1000,1000*1000),"À l’instant");
    assert.equal(scanAge(1000,1060*1000),"Il y a 1 min");
    assert.equal(scanAge(1000,100,),"Date future (vérifiez l’horloge)");
    Date.now=()=>clock;
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.ok(button("Enregistrer le scan").disabled);
    await click("Charger le cache");
    assert.ok(document.body.textContent.includes("Aucun scan enregistré"));
    hasCache=true;
    await click("Charger le cache");
    assert.ok(document.body.textContent.includes("Rapport issu du cache"));
    assert.ok(document.body.textContent.includes("Taille logique3 o"));
    await click("Enregistrer le scan");
    assert.equal(saves,1);
    await click("Effacer le cache");
    assert.equal(clears,1);
    assert.ok(document.body.textContent.includes("rapport affiché reste en mémoire"));
    clock+=5000;
    fresh.scanned_at=Math.floor(clock/1000);
    await click("Actualiser le scan");
    assert.ok(document.body.textContent.includes("Dernière analyse : À l’instant"));
    assert.ok(!document.body.textContent.includes("Date future (vérifiez l’horloge)"));
    assert.ok(!document.body.textContent.includes("Rapport issu du cache"));
    assert.ok(document.body.textContent.includes("Taille logique6 o"));
  }finally{
    Date.now=originalNow;
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});


test("doublons natifs : aucun résultat fictif, chemins et erreurs", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/doublons"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,job=0,mode="groups",pathCalls=0,reviewCalls=0;
  const summary=()=>({job_id:job,scan_id:9,status:"completed",complete:mode!=="partial",candidate_count:3,hashed_count:mode==="partial"?1:3,group_count:mode==="groups"?1:0,issue_count:mode==="partial"?1:0,issues:mode==="partial"?["Changed : test"]:[]});
  const api={listVolumes:async()=>[],chooseAndStart:async()=>({scan_id:9,root:"X:\\Test"}),snapshot:async()=>({scan_id:9,root:"X:\\Test",status:"completed",complete:true,entry_count:3,file_count:3,logical_bytes:9,allocated_bytes:null,issue_count:0,entries:[],issues:[]}),startDuplicates:async id=>{assert.equal(id,9);job++;if(mode==="error")throw "Lecture refusée";return {...summary(),status:"running"};},duplicateSummary:async id=>{assert.equal(id,job);return summary();},duplicateGroups:async(id,page)=>({job_id:id,total:mode==="groups"?1:0,page,page_size:20,groups:mode==="groups"?[{group_index:0,size:3,sha256:"abc123",path_count:2}]:[]}),reviewGroup:async(id,group,index,confirmed)=>{assert.equal(id,job);assert.equal(group,0);assert.equal(index,1);assert.equal(confirmed,true);reviewCalls++;return {group_index:group,keep_index:index};},duplicatePaths:async(id,group,page)=>{pathCalls++;return {job_id:id,group_index:group,total:2,page,page_size:50,paths:["X:\\Test\\a.txt","X:\\Test\\b.txt"]};}};
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el,text);await act(async()=>el.click());};
  const text=()=>document.body.textContent;
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");root=createRoot(document.getElementById("root"));await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(button("Vérifier les doublons").disabled,true);
    await click("Analyser un dossier");await click("Vérifier les doublons");
    assert.ok(text().includes("Groupe 1 • 2 fichiers"));assert.ok(!text().includes("Purger (118"));assert.equal(pathCalls,0);
    await click("Groupe 1");assert.ok(text().includes("a.txt"));assert.ok(text().includes("b.txt"));assert.equal(pathCalls,1);
    assert.equal(button("Valider le groupe").disabled,true);
    await act(async()=>document.querySelectorAll('input[type="radio"]')[1].click());
    assert.equal(button("Valider le groupe").disabled,true);
    await act(async()=>document.querySelector('input[type="checkbox"]').click());
    await click("Valider le groupe");assert.equal(reviewCalls,1);assert.ok(text().includes("Groupe validé"));
    mode="partial";await click("Vérifier les doublons");assert.ok(text().includes("Vérification partielle"));assert.ok(text().includes("Aucun groupe confirmé"));
    mode="empty";await click("Vérifier les doublons");assert.ok(text().includes("Aucun doublon détecté"));
    mode="error";await click("Vérifier les doublons");assert.ok(text().includes("Lecture refusée"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("transfert natif: confirmation déléguée au dialogue système et journal réel", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,chosen=0,cancels=0,job=null;
  const fixture={id:1,source:"C:\\Test\\test.txt",destination:"D:\\Test\\test.txt",copied_bytes:3,total_bytes:3,status:"published",partial_name:null,sha256:"abc",error:null,updated_at:1};
  const api={listVolumes:async()=>[],transferStatus:async()=>job,chooseTransfer:async()=>{chosen++;if(chosen===1)return null;job={...fixture,status:"copying",copied_bytes:0,sha256:null};return job;},cancelTransfer:async id=>{assert.equal(id,1);cancels++;job={...fixture,status:"interrupted",copied_bytes:0,sha256:null};},transferHistory:async()=>[fixture]};
  const click=async text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);await act(async()=>el.click());};
  try{const {default:App}=await server.ssrLoadModule("/src/App.tsx");root=createRoot(document.getElementById("root"));await act(async()=>root.render(React.createElement(App,{adapter:api})));assert.ok(document.body.textContent.includes("Copie sécurisée V0.4"));assert.equal(chosen,0);
    await click("Choisir un fichier");assert.equal(chosen,1);assert.ok(!document.body.textContent.includes("test.txt"));
    await click("Choisir un fichier");assert.equal(chosen,2);assert.ok(document.body.textContent.includes("Copie en cours"));
    await click("Annuler la copie");assert.equal(cancels,1);assert.ok(document.body.textContent.includes("Interrompu"));
    await act(async()=>{location.hash="/historique";window.dispatchEvent(new Event("hashchange"));});assert.ok(document.body.textContent.includes("Journal local"));assert.ok(document.body.textContent.includes("Copie vérifiée et publiée"));assert.ok(document.body.textContent.includes("n’a pas été supprimé"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});


test("bibliothèques de jeux : lecture réelle injectée, erreurs et démo distincte", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/jeux"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,mode="native",calls=[];
  const steamAddress="https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327";
  const game={id:"steam:42",title:"Jeu de test validé",client:"steam",installation_path:"D:\\Test\\common\\Jeu",size_bytes:6500,provenance:"fixture appmanifest_42.acf",installed:true,directory_classification:{code:"installed_application",explanation:"Manifeste client corroboré : déplacement arbitraire refusé."},migration_plan:{decision:"source_unverified",explanation:"Le dossier local n’a pas été vérifié : déplacement refusé.",support_url:steamAddress,steps:[]}};
  const api={listVolumes:async()=>[],chooseGameLibrary:async client=>{
    calls.push(client);
    if(mode==="error")throw "Manifestes inaccessibles";
    if(mode==="cancel")return null;
    let selected=game;
    if(mode==="guide")selected={...game,migration_plan:{decision:"official_client_guide",explanation:"Guide de test injecté (lecture seule).",support_url:steamAddress,steps:["Ouvrir Steam manuellement."]}};
    if(mode==="invalid-url")selected={...game,migration_plan:{decision:"official_client_guide",explanation:"Guide invalide",support_url:"https://other.invalid",steps:["Ne pas afficher"]}};
    if(mode==="missing-policy")selected={...game,migration_plan:undefined};
    return {games:[selected],clients:["steam"],diagnostics:[],source:"D:\\Test\\steamapps",complete:true};
  }};
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el,text);await act(async()=>el.click());};
  try {
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.ok(document.querySelector("h1").textContent.includes("Bibliothèques de jeux"));assert.ok(!document.body.textContent.includes("Cyberpunk"));assert.ok(!document.body.textContent.includes("Données fictives"));
    await click("Steam : steamapps");assert.deepEqual(calls,["steam"]);assert.ok(document.body.textContent.includes("Jeu de test validé"));assert.equal(document.querySelectorAll("[data-game-id]").length,1);
    assert.ok(document.body.textContent.includes("Géré par un client"));assert.equal(button("Migration assistée indisponible").disabled,true);
    assert.equal(document.querySelector("[data-game-classification]").dataset.gameClassification,"installed_application");assert.ok(document.querySelector("[data-game-classification-explanation]").textContent.includes("Manifeste client corroboré"));assert.equal(document.querySelector("[data-game-migration-decision]").dataset.gameMigrationDecision,"source_unverified");assert.ok(document.body.textContent.includes("Le dossier local n’a pas été vérifié"));
    assert.equal(document.querySelector("[data-official-support-address]").textContent,steamAddress);assert.equal(document.querySelector('a[href^="https:"]'),null);
    // A guide can be rendered only as information; no invocation or action.
    mode="guide";await click("Steam : steamapps");assert.ok(document.body.textContent.includes("Guide officiel (lecture seule)"));assert.ok(document.body.textContent.includes("Ouvrir Steam manuellement."));assert.equal(button("Migration assistée indisponible").disabled,true);
    mode="invalid-url";await click("Steam : steamapps");assert.ok(document.body.textContent.includes("Politique native indisponible"));assert.ok(!document.body.textContent.includes("other.invalid"));assert.ok(!document.body.textContent.includes("Ne pas afficher"));
    mode="missing-policy";await click("Steam : steamapps");assert.ok(document.body.textContent.includes("Politique native indisponible"));assert.equal(document.querySelector("[data-official-support-address]"),null);assert.equal(button("Migration assistée indisponible").disabled,true);
    mode="error";await click("Epic : Manifests");assert.ok(document.body.textContent.includes("Manifestes inaccessibles"));assert.equal(document.querySelectorAll("[data-game-id]").length,1);
    mode="cancel";await click("Steam : steamapps");assert.equal(document.querySelectorAll("[data-game-id]").length,1);
    await act(async()=>root.unmount());root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:null})));
    assert.ok(document.body.textContent.includes("Données fictives"));assert.ok(document.body.textContent.includes("Cyberpunk"));assert.equal(button("Migration assistée indisponible").disabled,true);
    assert.ok(document.body.textContent.includes("Données fictives : aucune décision native"));assert.equal(document.querySelector("[data-official-support-address]"),null);assert.ok([...document.querySelectorAll("[data-game-classification]")].every(el=>el.dataset.gameClassification==="unknown"));
    await click("Erreur IPC");assert.ok(document.body.textContent.includes("Erreur IPC simulée"));assert.deepEqual(calls,["steam","steam","steam","steam","epic_games","steam"]);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});


test("classification des jeux : les états absents ou incohérents restent refusés", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/jeux"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,classification,selectedClient="steam",calls=0;
  const game={id:"steam:fixture",title:"Classification fixture",client:"steam",installation_path:"D:\\Test\\fixture",size_bytes:6500,provenance:"fixture",installed:true,migration_plan:{decision:"official_client_guide",explanation:"Guide de test injecté.",support_url:"https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327",steps:["Instruction de test à masquer"]}};
  const api={listVolumes:async()=>[],chooseGameLibrary:async()=>{calls++;return {games:[{...game,client:selectedClient,directory_classification:classification}],clients:[selectedClient],diagnostics:[],source:"D:\\Test\\steamapps",complete:true};}};
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    const cases=[
      [undefined,"unknown"],
      ["installed_application","unknown"],
      [{code:"unrecognized",explanation:"Invalide"},"unknown"],
      [{code:"installed_application",explanation:""},"unknown"],
      [{code:"ordinary_folder_candidate",explanation:"Candidat injecté"},"unknown"],
      [{code:"protected",explanation:"Protégé : refus"},"protected"],
      [{code:"inaccessible_or_unsupported",explanation:"Droits refusés"},"inaccessible_or_unsupported"],
      [{code:"unknown",explanation:"Preuves manquantes"},"unknown"],
      [{code:"installed_application",explanation:"Client non corroboré"},"unknown","riot"],
    ];
    for(const [value,expected,client] of cases){
      classification=value;
      selectedClient=client??"steam";
      await act(async()=>button("Steam : steamapps").click());
      assert.equal(document.querySelector("[data-game-classification]").dataset.gameClassification,expected);
      assert.ok(document.querySelector("[data-game-classification-explanation]").textContent.trim());
      assert.ok(document.body.textContent.includes("Politique native indisponible"));
      assert.ok(!document.body.textContent.includes("Instruction de test à masquer"));
      assert.equal(document.querySelector("[data-official-support-address]"),null);
      assert.equal(button("Migration assistée indisponible").disabled,true);
    }
    assert.equal(calls,cases.length);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
