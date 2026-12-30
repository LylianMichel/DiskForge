import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("FileForge display locale keeps fixture references, reads and state unchanged",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const {fileForgeDisplay,fileForgeOctets}=await server.ssrLoadModule("/src/stitch/fileForgeDisplayLocale.ts");
    const {FileForgePresentation}=await server.ssrLoadModule("/src/stitch/fileforge/FileForgePresentation.tsx");
    assert.deepEqual(Object.keys(fileForgeDisplay("fr")),Object.keys(fileForgeDisplay("en")));
    for(const n of [0,42,1000,1234567,Number.MAX_SAFE_INTEGER]){
      assert.equal(fileForgeOctets("fr",n),n.toLocaleString("fr-FR")+" octets");
      assert.equal(fileForgeOctets("en",n),n.toLocaleString("en-GB")+" bytes");
      assert.equal(fileForgeOctets("en-US",n),fileForgeOctets("fr",n));
    }
    const original=fixtureCatalog(),calls={list:[],inspect:[],breadcrumb:[]};
    const catalog=Object.fromEntries(["list","inspect","breadcrumb"].map(k=>[k,(...args)=>{calls[k].push(args);return original[k](...args);}]));
    const rowRefs=()=>[...document.querySelectorAll("[data-fileforge-details]")].map(e=>e.dataset.fileforgeDetails);
    const visibleNames=()=>[...document.querySelectorAll("[data-fileforge-name]")].map(e=>e.textContent);
    const click=async(el)=>{assert.ok(el);await act(async()=>el.click());};
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(FileForgePagination,{catalog,rootId:FIXTURE_ROOT,mode:"fixture",detailsCatalog:catalog,locale})));
    await render(undefined);
    assert.equal(document.querySelector("h2").textContent,"Navigation FileForge");
    assert.equal(document.querySelector("input[type=search]").placeholder,"Nom ou chemin observé");
    const beforeRefs=rowRefs(),beforeNames=visibleNames();
    assert.equal(beforeRefs.length,50);
    const listCount=calls.list.length,bcCount=calls.breadcrumb.length;
    await render("en");
    assert.equal(document.querySelector("h2").textContent,"FileForge navigation");
    assert.equal(document.querySelector("input[type=search]").placeholder,"Observed name or path");
    assert.equal(document.querySelector("thead").textContent,"Display nameTypeLogical sizeMetadata");
    assert.deepEqual(rowRefs(),beforeRefs);assert.deepEqual(visibleNames(),beforeNames);
    assert.equal(calls.list.length,listCount);assert.equal(calls.breadcrumb.length,bcCount);
    await click(document.querySelector('[data-fileforge-details="empty"]'));
    const aside=document.querySelector("aside");
    assert.match(aside.textContent,/Metadata/);assert.match(aside.textContent,/0 bytes/);
    assert.match(aside.textContent,/vide\.txt/);
    assert.equal(aside.querySelector("time").dateTime,new Date(1700000000*1000).toISOString());
    const readCount=calls.inspect.length;
    await render("fr");
    assert.match(aside.textContent,/Métadonnées/);assert.match(aside.textContent,/0 octets/);
    assert.equal(calls.inspect.length,readCount);
    await render("en");
    await click([...document.querySelectorAll("button")].find(b=>b.textContent==="Grid"));
    assert.deepEqual(rowRefs(),beforeRefs);assert.deepEqual(visibleNames(),beforeNames);
    assert.equal(calls.list.length,listCount);
    assert.match(document.querySelector('[data-fileforge-mode="grid"]').textContent,/0 bytes/);
    await click([...document.querySelectorAll("button")].find(b=>b.textContent==="Next"));
    assert.equal(calls.list.at(-1)[0].offset,50);
    assert.equal(calls.list.at(-1)[0].root_id,FIXTURE_ROOT);
    assert.equal(calls.list.at(-1)[0].parent,null);
    assert.equal(location.hash,"#/explorateur");assert.equal(document.documentElement.lang,"fr");
    const denied={kind:"unavailable"};
    await act(async()=>root.render(React.createElement(FileForgePresentation,{state:denied,mode:"grid",onModeChange:()=>{},locale:"en"})));
    assert.match(document.querySelector("[role=status]").textContent,/No other data replaces it/);
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,0);
    await act(async()=>root.render(React.createElement(FileForgePresentation,{state:denied,mode:"grid",onModeChange:()=>{},locale:"__proto__"})));
    assert.match(document.querySelector("[role=status]").textContent,/Aucune autre donnée ne le remplace/);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
