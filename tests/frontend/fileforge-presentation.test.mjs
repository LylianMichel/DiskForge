import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("FileForge fixture liste/grille : métadonnées, Unicode, clavier, refus",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {FileForgePresentation}=await server.ssrLoadModule("/src/stitch/fileforge/FileForgePresentation.tsx");
    root=createRoot(document.getElementById("root"));
    const items=[
      {entry_ref:{root_id:"fixture-files",id:"empty"},display_path:"X:\\Fixture\\épreuve.txt",kind:"file",size_bytes:0,modified_unix_seconds:1700000000},
      {entry_ref:{root_id:"fixture-files",id:"unknown"},display_path:"X:\\Fixture\\inconnue.bin",kind:"file",size_bytes:null,modified_unix_seconds:null},
    ];
    let mode="list";
    const render=async state=>await act(async()=>root.render(React.createElement(FileForgePresentation,{state,mode,onModeChange:next=>{mode=next;root.render(React.createElement(FileForgePresentation,{state,mode,onModeChange:()=>{}}));}})));
    const ready={kind:"ready",items};
    await render(ready);
    assert.match(document.body.textContent,/données fictives/);
    const list=()=>document.querySelector("[data-fileforge-mode]");
    const rows=()=>Array.from(document.querySelectorAll("[data-fileforge-item]"));
    assert.equal(list().dataset.fileforgeMode,"list");
    assert.equal(rows().length,2);
    assert.match(rows()[0].textContent,/épreuve.txt.*0 octets/);
    assert.match(rows()[1].textContent,/Taille indisponible.*Date indisponible/);
    await act(async()=>rows()[0].focus());
    await act(async()=>rows()[0].dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowDown",bubbles:true})));
    assert.equal(document.activeElement,rows()[1]);
    assert.equal(rows()[1].getAttribute("aria-pressed"),"true");
    assert.equal(rows()[1].tabIndex,0);
    const grid=Array.from(document.querySelectorAll("button")).find(x=>x.textContent==="Grille");
    await act(async()=>grid.click());
    assert.equal(list().dataset.fileforgeMode,"grid");
    assert.equal(rows().length,2);
    assert.equal(rows()[1].getAttribute("aria-pressed"),"true");
    assert.match(rows()[0].textContent,/épreuve.txt.*0 octets/);
    await render({kind:"ready",items:[]});
    assert.match(document.body.textContent,/fictif est vide/);
    assert.equal(rows().length,0);
    await render({kind:"error"});
    assert.match(document.querySelector("[role=alert]").textContent,/Erreur/);
    await render({kind:"unavailable"});
    assert.match(document.querySelector("[role=status]").textContent,/indisponible/);
    assert.equal(rows().length,0);
    await render({kind:"loading"});
    assert.equal(document.querySelector("[aria-busy=true]").getAttribute("aria-busy"),"true");
  } finally{
    if(root)await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});

test("grille maquette intégrée réutilise exactement la page #97 et les détails #99",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const button=text=>Array.from(document.querySelectorAll("button")).find(b=>b.textContent===text);
  const click=async selector=>{const el=document.querySelector(selector);assert.ok(el);assert.equal(el.disabled,false);await act(async()=>el.click());};
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    const fixture=fixtureCatalog();let lists=0;
    const adapter={...fixture,list:async request=>{lists++;return fixture.list(request);}};
    root=createRoot(document.getElementById("root"));
    const render=async(mode,catalog=adapter,detailsCatalog=catalog)=>await act(async()=>root.render(React.createElement(FileForgePagination,{catalog,rootId:FIXTURE_ROOT,mode,detailsCatalog})));
    await render("fixture");
    assert.equal(lists,1);
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,50);
    await act(async()=>button("Grille").click());
    assert.equal(lists,1);
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,50);
    await click('[data-fileforge-details="empty"]');
    assert.match(document.querySelector('aside[aria-label="Détails de l’entrée"]').textContent,/vide.txt.*0 octets/);
    await click('[data-fileforge-enter="folder"]');
    assert.equal(lists,2);
    assert.equal(document.querySelector('nav[aria-label="Fil d’Ariane FileForge"] [aria-current="location"]').textContent,"Dossiers");
    assert.match(document.body.textContent,/épreuve.txt/);
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,1);
    await click('[data-fileforge-details="unicode"]');
    assert.match(document.querySelector('aside[aria-label="Détails de l’entrée"]').textContent,/épreuve.txt.*42 octets/);
    await act(async()=>button("Liste").click());
    assert.equal(lists,2);
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,1);
    assert.match(document.querySelector('aside[aria-label="Détails de l’entrée"]').textContent,/épreuve.txt/);
    await act(async()=>button("Grille").click());
    assert.equal(lists,2);
    const native={list:async()=>({offset:0,total:0,items:[]})};
    await render("native",native,null);
    assert.equal(document.querySelector("[data-fileforge-mode]"),null);
    assert.equal(button("Grille"),undefined);
    assert.ok(!document.body.textContent.includes("données fictives"));
    assert.ok(!document.body.textContent.includes("épreuve.txt"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
