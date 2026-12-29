import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("FileForge fixture pages, Unicode, empty and refused folder, stale adapter", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>", {url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const rows=()=>document.querySelectorAll("[data-fileforge-row]");
  const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el);assert.equal(el.disabled,false);await act(async()=>el.click());};
  try {
    const {FileForgePagination,FileForgePaginationDemo}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(FileForgePaginationDemo)));
    assert.ok(document.body.textContent.includes("Données fictives"));
    assert.equal(rows().length,50);assert.equal(button("Précédent").disabled,true);
    button("Suivant").focus();await click("Suivant");assert.equal(document.activeElement,document.querySelector('section[aria-label="FileForge navigation"] h2'));assert.ok(document.body.textContent.includes("51–100 / 252"));assert.equal(rows().length,50);
    for(let i=0;i<4;i++)await click("Suivant");
    assert.equal(rows().length,2);assert.equal(button("Suivant").disabled,true);
    for(let i=0;i<5;i++){button("Précédent").focus();await click("Précédent");assert.equal(document.activeElement,document.querySelector('section[aria-label="FileForge navigation"] h2'));}
    await click("Dossiers");assert.equal(rows().length,1);assert.ok(document.body.textContent.includes("épreuve.txt"));
    await click("Revenir à la racine");await click("Dossier vide");assert.equal(rows().length,0);assert.ok(document.body.textContent.includes("Aucune entrée"));
    await click("Revenir à la racine");await click("Accès simulé refusé");assert.ok(document.querySelector("[role=alert]"));
    await click("Réessayer");assert.ok(document.querySelector("[role=alert]"));
    await click("Revenir à la racine");await click("Volume simulé absent");assert.ok(document.querySelector("[role=alert]"));
    const fixture=fixtureCatalog();
    await assert.rejects(fixture.list({root_id:FIXTURE_ROOT,parent:null,offset:0,limit:201}));
    await assert.rejects(fixture.list({root_id:FIXTURE_ROOT,parent:{root_id:"other",id:"folder"},offset:0,limit:20}));
    let release; const late={list:()=>new Promise(resolve=>release=resolve)};
    await act(async()=>root.render(React.createElement(FileForgePagination,{catalog:late,rootId:FIXTURE_ROOT,mode:"fixture"})));
    assert.ok(document.body.textContent.includes("Chargement"));
    await act(async()=>root.render(React.createElement(FileForgePagination,{catalog:{list:async()=>({offset:0,total:0,items:[]})},rootId:FIXTURE_ROOT,mode:"native"})));
    await act(async()=>release({offset:0,total:1,items:[{entry_ref:{root_id:FIXTURE_ROOT,id:"leak"},display_path:"DO NOT DISPLAY",kind:"file",size_bytes:null,modified_unix_seconds:null}]}));
    assert.equal(rows().length,0);assert.ok(!document.body.textContent.includes("DO NOT DISPLAY"));assert.ok(!document.body.textContent.includes("Données fictives"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("FileForge : retrait d’un favori conserve un focus utilisable",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,lists=0;
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    const fixture=fixtureCatalog();
    const catalog={...fixture,list:async request=>{lists++;return fixture.list(request);}};
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(FileForgePagination,{catalog,rootId:FIXTURE_ROOT,mode:"fixture"})));
    const heading=document.querySelector('section[aria-label="FileForge navigation"] h2');
    const add=()=>document.querySelector('[aria-label="Favori Dossiers"]');
    const remove=()=>document.querySelector('[aria-label="Retirer le favori Dossiers"]');
    const filter=document.querySelector('input[type="search"]');
    assert.ok(heading&&add()&&filter);
    assert.equal(lists,1);
    await act(async()=>add().click());
    assert.ok(remove());
    filter.focus();
    await act(async()=>remove().click());
    assert.equal(remove(),null);
    assert.equal(document.activeElement,filter);
    assert.equal(lists,1);
    await act(async()=>add().click());
    assert.ok(remove());
    remove().focus();
    assert.equal(document.activeElement,remove());
    await act(async()=>remove().click());
    assert.equal(remove(),null);
    assert.equal(document.activeElement,heading);
    assert.equal(lists,1);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("FileForge : page filtrée vide distincte d’un dossier vide en liste et grille",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,lists=0;
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    const fixture=fixtureCatalog();
    const catalog={...fixture,list:async request=>{lists++;return fixture.list(request);}};
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(FileForgePagination,{catalog,rootId:FIXTURE_ROOT,mode:"fixture"})));
    const filter=document.querySelector('select option[value="large"]').parentElement;
    const message="Aucune entrée ne correspond aux filtres de cette page.";
    const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
    const change=async(value)=>{filter.value=value;await act(async()=>filter.dispatchEvent(new Event("change",{bubbles:true})));};
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,50);
    assert.equal(lists,1);
    await change("large");
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,0);
    assert.ok(document.body.textContent.includes(message));
    assert.match(document.body.textContent,/0 résultat\(s\) sur 50 entrées/);
    await act(async()=>button("Grille").click());
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,0);
    assert.ok(document.body.textContent.includes(message));
    assert.ok(!document.body.textContent.includes("Ce dossier fictif est vide."));
    assert.equal(lists,1);
    await change("all");
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,50);
    assert.ok(!document.body.textContent.includes(message));
    assert.equal(lists,1);
    await act(async()=>document.querySelector('[data-fileforge-enter="empty-folder"]').click());
    assert.ok(document.body.textContent.includes("Ce dossier fictif est vide."));
    assert.ok(!document.body.textContent.includes(message));
    await act(async()=>button("Liste").click());
    assert.ok(document.body.textContent.includes("Aucune entrée disponible sur cette page."));
    assert.ok(!document.body.textContent.includes(message));
    assert.equal(lists,2);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
