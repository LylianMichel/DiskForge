import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act,useState} from "react";
import {createRoot} from "react-dom/client";

test("Demo #673: five local previews preserve fixture identities and simulated controls",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  try{
    const {ViewContext,defaultSelection}=await server.ssrLoadModule("/src/stitch/viewState.ts");
    const {volumes}=await server.ssrLoadModule("/src/stitch/volumes.ts");
    const beforeVolumes=JSON.stringify(volumes),beforeSelection=JSON.stringify(defaultSelection);
    const screens={};
    for(const n of ["Dashboard","Disques","Treemap","Fichiers","Doublons"])screens[n]=(await server.ssrLoadModule("/src/stitch/"+n+".tsx"))[n];
    function Fixture({name,locale}){
      const [state,setState]=useState("normal"),[theme,setTheme]=useState("dark"),[filter,setFilter]=useState("all"),[query,setQuery]=useState(""),[selection,setSelection]=useState(defaultSelection);
      return React.createElement(ViewContext.Provider,{value:{state,setState,theme,toggleTheme:()=>setTheme(v=>v==="dark"?"light":"dark"),notify:m=>calls.push(m),simulateRefresh:()=>calls.push("simulated"),filter,setFilter,query,setQuery,selection,setSelection}},React.createElement(screens[name],{locale}));
    }
    root=createRoot(document.getElementById("root"));
    const render=async(name,locale)=>await act(async()=>root.render(React.createElement(Fixture,{key:name,name,locale})));
    const select=async el=>await act(async()=>el.click());
    const stateBtn=k=>document.querySelector('[data-state-btn="'+k+'"]');
    const panel=k=>document.querySelector('[data-state-panel="'+k+'"]');
    const links=()=>[...document.querySelectorAll("a[href]")].map(e=>e.getAttribute("href"));
    const titles=[["Dashboard","Tableau de bord","Dashboard"],["Disques","Disques & Volumes SMART","Drives & SMART volumes"],["Treemap","Cartographie Treemap","Treemap"],["Fichiers","Fichiers volumineux (> 1 Go)","Large files (> 1 GB)"],["Doublons","Doublons (SHA-256)","Duplicates (SHA-256)"]];
    for(const [name,fr,en] of titles){
      await render(name,undefined);
      assert.equal(document.querySelector("h1").textContent,fr);
      assert.match(document.body.textContent,/Données fictives/);
      const oldLinks=links();
      const error=stateBtn("error");
      await select(error);
      assert.equal(panel("error").hidden,false);
      await render(name,"en");
      assert.equal(document.querySelector("h1").textContent,en);
      assert.match(document.body.textContent,/Fictitious data/);
      assert.equal(stateBtn("error"),error);
      assert.equal(error.getAttribute("aria-pressed"),"true");
      assert.equal(panel("error").hidden,false);
      assert.equal(stateBtn("loading").textContent,"Loading");
      assert.deepEqual(links(),oldLinks);
      await select(stateBtn("normal"));
      assert.equal(panel("normal").hidden,false);
      await render(name,"en-US");
      assert.equal(document.querySelector("h1").textContent,fr);
      assert.equal(document.documentElement.lang,"fr");
    }
    await render("Treemap","en");
    const block=document.querySelector('[data-treemap-block="UnrealEngine"]');
    const blockData={...block.dataset};
    await select(block);
    assert.equal(document.getElementById("insp-title").textContent,"UnrealEngine");
    assert.equal(document.getElementById("insp-size").textContent,"296.0 GB");
    assert.equal(document.getElementById("insp-files").textContent,"41,820 files");
    // JSX literal data-path retains two separators; the selection object contains one.
    assert.equal(blockData.path,"C:\\\\Builds\\\\UnrealEngine");
    const expectedPath="C:\\Builds\\UnrealEngine";
    assert.equal(document.getElementById("insp-path").textContent,expectedPath);
    await render("Treemap","fr");
    assert.equal(block.getAttribute("aria-pressed"),"true");
    assert.deepEqual({...block.dataset},blockData);
    assert.equal(document.getElementById("insp-path").textContent,expectedPath);
    assert.equal(document.getElementById("insp-size").textContent,"296,0 Go");
    await render("Fichiers","fr");
    const archive=document.querySelector('[data-ext-filter="archive"]');
    await select(archive);
    const before=[...document.querySelectorAll("tr[data-ext]")].map(row=>[row.dataset.ext,row.hidden]);
    await render("Fichiers","en");
    assert.equal(archive.getAttribute("aria-pressed"),"true");
    assert.deepEqual([...document.querySelectorAll("tr[data-ext]")].map(row=>[row.dataset.ext,row.hidden]),before);
    await render("Disques","en");
    const hdd=document.querySelector('[data-disk-filter="hdd"]');
    await select(hdd);
    assert.deepEqual([...document.querySelectorAll("[data-disk-type]")].map(el=>el.dataset.diskType),["hdd","hdd"]);
    assert.match(document.body.textContent,/Offline/);
    await render("Disques","fr");
    assert.equal(hdd.getAttribute("aria-pressed"),"true");
    assert.match(document.body.textContent,/Hors ligne/);
    assert.deepEqual(calls,[]);
    assert.equal(JSON.stringify(volumes),beforeVolumes);
    assert.equal(JSON.stringify(defaultSelection),beforeSelection);
    assert.equal(location.hash,"#/dashboard");
    assert.equal(localStorage.length,0);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
