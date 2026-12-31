import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act,useState} from "react";
import {createRoot} from "react-dom/client";

test("Demo workflow locale #673 preserves fixture identity and simulated controls",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  try{
    const {ViewContext,defaultSelection}=await server.ssrLoadModule("/src/stitch/viewState.ts");
    const {demoWorkflowMessage}=await server.ssrLoadModule("/src/stitch/demoWorkflowLocale.ts");
    const screens={};
    for(const n of ["Explorateur","Transfert","Historique"]) screens[n]=(await server.ssrLoadModule("/src/stitch/"+n+".tsx"))[n];
    function Fixture({name,locale}){
      const [state,setState]=useState("normal"),[theme,setTheme]=useState("dark"),[filter,setFilter]=useState("all"),[query,setQuery]=useState(""),[selection,setSelection]=useState(defaultSelection);
      return React.createElement(ViewContext.Provider,{value:{state,setState,theme,toggleTheme:()=>setTheme(v=>v==="dark"?"light":"dark"),notify:m=>calls.push(m),simulateRefresh:()=>calls.push("simulated"),filter,setFilter,query,setQuery,selection,setSelection}},React.createElement(screens[name],{locale}));
    }
    root=createRoot(document.getElementById("root"));
    const render=async(name,locale)=>await act(async()=>root.render(React.createElement(Fixture,{key:name,name,locale})));
    const select=async el=>{assert.ok(el);await act(async()=>el.click());};
    const stateBtn=k=>document.querySelector('[data-state-btn="'+k+'"]');
    const panel=k=>document.querySelector('[data-state-panel="'+k+'"]');
    const attrs=()=>[...document.querySelectorAll("a[href], [data-name], [data-status], [data-hist-filter]")].map(e=>[...e.attributes].filter(a=>/^(href|data-)/.test(a.name)).map(a=>[a.name,a.value]));
    for(const [name,fr,en] of [["Explorateur","Explorateur de fichiers","File explorer"],["Transfert","Assistant de transfert sécurisé","Secure transfer assistant"],["Historique","Historique des opérations","Operation history"]]){
      await render(name,undefined);
      assert.equal(document.querySelector("h1").textContent,fr);
      assert.match(document.body.textContent,/Données fictives/);
      const before=attrs(),error=stateBtn("error");
      await select(error);
      assert.equal(panel("error").hidden,false);
      await render(name,"en");
      assert.equal(document.querySelector("h1").textContent,en);
      assert.match(document.body.textContent,/Fictitious data/);
      assert.equal(error,stateBtn("error"));
      assert.equal(error.getAttribute("aria-pressed"),"true");
      assert.equal(panel("error").hidden,false);
      assert.equal(stateBtn("loading").textContent,"Loading");
      assert.deepEqual(attrs(),before);
      await select(stateBtn("normal"));
      assert.equal(panel("normal").hidden,false);
      await render(name,"__proto__");
      assert.equal(document.querySelector("h1").textContent,fr);
    }
    await render("Explorateur","en");
    assert.equal(document.querySelector("#explorer-search").placeholder,"Filter by name…");
    assert.match(document.body.textContent,/VirtualBox VMs/);
    const rows=[...document.querySelectorAll("tr[data-name]")].map(row=>[row.dataset.name,row.hidden]);
    await render("Explorateur","fr");
    assert.deepEqual([...document.querySelectorAll("tr[data-name]")].map(row=>[row.dataset.name,row.hidden]),rows);
    await render("Transfert","en");
    assert.match(document.body.textContent,/Simulation only: no files are written, even after confirmation\./);
    const checkbox=document.querySelector("#verify-checksum");
    assert.equal(checkbox.disabled,true);assert.equal(checkbox.checked,true);
    await select(document.querySelector("#open-confirm-btn"));
    assert.deepEqual(calls,["Preview only: no action on your files."]);
    await render("Transfert","fr");
    assert.match(document.body.textContent,/Simulation uniquement : aucune écriture, même après confirmation\./);
    assert.equal(checkbox,document.querySelector("#verify-checksum"));
    assert.equal(checkbox.disabled,true);assert.equal(checkbox.checked,true);
    assert.deepEqual(calls,["Preview only: no action on your files."]);
    await render("Historique","en");
    const filter=document.querySelector('[data-hist-filter="error"]');
    await select(filter);
    const visibleBefore=[...document.querySelectorAll("tr")].map(row=>row.hidden);
    await render("Historique","fr");
    assert.equal(filter.getAttribute("aria-pressed"),"true");
    assert.deepEqual([...document.querySelectorAll("tr")].map(row=>row.hidden),visibleBefore);
    assert.equal(demoWorkflowMessage("invalid","Nom"),"Nom");
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(location.hash,"#/dashboard");
    assert.equal(localStorage.length,0);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
