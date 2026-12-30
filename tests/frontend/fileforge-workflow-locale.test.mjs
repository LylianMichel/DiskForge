import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("FileForge layout and search locale is display-only",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {FileForgeLayoutLoad,FileForgeLayoutSave}=await server.ssrLoadModule("/src/stitch/FileForgeSessionControls.tsx");
    const {NativeFileForgeSearch}=await server.ssrLoadModule("/src/stitch/NativeFileForgeSearch.tsx");
    const layout={version:1,tabs:["list","grid"],active:0,right_mode:null};
    const layoutCalls=[];
    const layoutApi={load:async()=>{layoutCalls.push("load");return layout;},clear:async()=>{layoutCalls.push("clear");},save:async value=>{layoutCalls.push(["save",value]);}};
    const onRestore=async value=>{layoutCalls.push(["restore",value]);return false;};
    const scope={root_id:"root-1",scan_id:7,revision:1};
    const report={complete:true,status:"completed",cached:false,scan_id:7};
    const calls=[];
    const searchApi={enable:async(...a)=>{calls.push(["enable",...a]);return scope;},
      query:async(request,id)=>{calls.push(["query",request,id]);return {scope,page:{scan_id:7,page:0,page_size:100,total:1,files:[{path:"X:\\Fixture\\résultat.txt",size:1234,mtime:null}]}};},
      clear:async(...a)=>{calls.push(["clear",...a]);},
      cancel:async()=>{throw Error("unexpected fixture call");},directories:async()=>{throw Error("unexpected fixture call");},setExclusion:async()=>{throw Error("unexpected fixture call");}};
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(React.Fragment,null,
      React.createElement(FileForgeLayoutLoad,{api:layoutApi,blocked:false,onRestore,locale}),
      React.createElement(FileForgeLayoutSave,{api:layoutApi,layout,locale}),
      React.createElement(NativeFileForgeSearch,{api:searchApi,rootId:"root-1",report,locale}))));
    const find=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
    const click=async text=>{const el=find(text);assert.ok(el,text);await act(async()=>el.click());};
    await render(undefined);
    assert.ok(find("Charger la disposition"));assert.ok(find("Activer la recherche FileForge"));
    assert.deepEqual(layoutCalls,[]);assert.deepEqual(calls,[]);
    await click("Charger la disposition");
    assert.deepEqual(layoutCalls,["load"]);assert.ok(find("Choisir une racine et appliquer la disposition"));
    await render("en");
    assert.match(document.body.textContent,/Layout ready. Disk data remains inaccessible./);
    assert.match(document.body.textContent,/2 tab\(s\), single pane/);
    assert.deepEqual(layoutCalls,["load"]);assert.deepEqual(calls,[]);
    await click("Choose a root and apply layout");
    assert.deepEqual(layoutCalls,["load",["restore",layout]]);
    assert.match(document.body.textContent,/No new root selected/);
    await click("Save layout");assert.deepEqual(layoutCalls.at(-1),["save",layout]);
    await click("Enable FileForge search");
    assert.deepEqual(calls,[["enable","root-1",7]]);
    const form=document.querySelector("form");
    form.elements.term.value="  résultat  ";
    form.elements.extension.value=" txt ";
    form.elements.sort.value="size-desc";
    await click("Search within scan");
    assert.deepEqual(calls.at(-1),["query",{scope,filters:{path_contains:"résultat",extension:"txt"},sort:"size-desc",page:0},1]);
    const table=document.querySelector("table");
    assert.match(table.textContent,/Observed pathLogical size/);
    assert.match(table.textContent,/résultat.txt/);
    assert.match(table.textContent,/1.23 kB/);
    const numberCalls=calls.length;
    await render("fr");
    assert.equal(document.querySelector("table"),table);
    assert.match(table.textContent,/Chemin observéTaille logique/);
    assert.match(table.textContent,/1,23 Ko/);
    assert.equal(form.elements.term.value,"  résultat  ");
    assert.equal(calls.length,numberCalls);
    assert.match(document.body.textContent,/Aucune nouvelle racine sélectionnée/);
    await render("__proto__");
    assert.ok(find("Effacer et désactiver la recherche"));
    assert.equal(calls.length,numberCalls);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(location.hash,"#/explorateur");
    assert.equal(localStorage.length,0);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
