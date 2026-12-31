import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("NativeScreen #673 passes explicit locale to read-only children without starting native actions",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/treemap"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  const fail=(...args)=>{calls.push(args);throw new Error("Unexpected native action in fixture");};
  const state={active:false,choosing:false,cancelling:false,cacheBusy:false,duplicateBusy:false,
    scanError:null,pollError:null,report:null,fileForge:{api:null,busy:false,error:null},
    transferApi:null,reportsApi:null,files:fail,choose:fail,cancel:fail,retryScan:fail,cacheAction:fail,refresh:fail};
  try{
    const {NativeScreen}=await server.ssrLoadModule("/src/stitch/NativeScreens.tsx");
    const {nativeScreenLabels}=await server.ssrLoadModule("/src/stitch/nativeScreenLocale.ts");
    assert.deepEqual(Object.keys(nativeScreenLabels("fr").titles),Object.keys(nativeScreenLabels("en").titles));
    assert.equal(nativeScreenLabels("fr").titles.disques,"Disques et volumes");
    assert.equal(nativeScreenLabels("en").titles.disques,"Drives & volumes");
    assert.deepEqual(Object.keys(nativeScreenLabels("fr").text),Object.keys(nativeScreenLabels("en").text));
    assert.deepEqual(nativeScreenLabels("en-US"),nativeScreenLabels("fr"));
    root=createRoot(document.getElementById("root"));
    const render=async(page,locale)=>await act(async()=>root.render(React.createElement(NativeScreen,{page,locale,theme:"dark",toggleTheme:fail,state})));
    const main=()=>document.querySelector("main");
    const header=()=>document.querySelector("header");
    const footer=()=>document.querySelector('footer[aria-label]');
    await render("treemap",undefined);
    assert.equal(header().querySelector("h1").textContent,"Cartographie Treemap");
    assert.match(main().textContent,/Aucun dossier analysé/);
    const theme=document.querySelector("#theme-toggle");
    const analyze=[...header().querySelectorAll("button")].find(b=>b.textContent.includes("Analyser un dossier"));
    assert.ok(analyze);
    const cache=main().querySelector('[aria-label="Cache de scan"]');
    await render("treemap","en");
    assert.equal(header().querySelector("h1").textContent,"Treemap");
    assert.match(header().textContent,/Native data/);
    assert.equal(document.querySelector("#theme-toggle"),theme);
    assert.equal(theme.textContent,"Light mode");
    assert.ok([...header().querySelectorAll("button")].includes(analyze));
    assert.equal(analyze.textContent,"Analyze folder");
    assert.match(main().textContent,/No folder scanned/);
    assert.equal(main().querySelector('[aria-label="Cache de scan"]'),cache);
    assert.equal(footer().getAttribute("aria-label"),"Local Storage Suite status");
    assert.match(footer().textContent,/No scan selected/);
    await render("treemap","en-US");
    assert.match(main().textContent,/Aucun dossier analysé/);
    assert.match(footer().textContent,/Aucune analyse sélectionnée/);
    assert.equal(analyze.textContent,"Analyser un dossier");
    await render("fichiers-volumineux","en");
    assert.equal(header().querySelector("h1").textContent,"Large files (> 1 GB)");
    assert.match(main().textContent,/No results available/);
    await render("jeux","en");
    assert.equal(header().querySelector("h1").textContent,"Game libraries");
    assert.match(main().textContent,/Local library inventory/);
    assert.ok([...main().querySelectorAll("button")].find(b=>b.textContent==="Détecter mes bibliothèques").disabled);
    await render("rapports","en");
    assert.equal(header().querySelector("h1").textContent,"Reports and recovery");
    assert.ok(main().querySelector('[role="group"][aria-label="Filter reports"]'));
    await render("rapports","fr");
    assert.ok(main().querySelector('[role="group"][aria-label="Filtrer les rapports"]'));
    assert.deepEqual(calls,[]);
    assert.equal(location.hash,"#/treemap");
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.length,0);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
