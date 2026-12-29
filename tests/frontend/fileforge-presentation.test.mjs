import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

function metadata(button,name,expected){
  assert.equal(button.getAttribute("aria-label"),"Sélectionner "+name);
  const id=button.getAttribute("aria-describedby");
  assert.ok(id);
  const span=document.getElementById(id);
  assert.ok(span);
  assert.ok(button.contains(span));
  assert.equal(span.tagName,"SPAN");
  assert.equal(span.textContent,expected);
  assert.equal([...document.querySelectorAll("[id]")].filter(el=>el.id===id).length,1);
  return id;
}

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
    const known="Fichier • 0 octets • "+new Date(1700000000*1000).toLocaleString("fr-FR",{timeZone:"UTC"})+" UTC";
    const absent="Fichier • Taille indisponible • Date indisponible";
    const checkFixture=()=>{
      metadata(rows()[0],items[0].display_path,known);
      metadata(rows()[1],items[1].display_path,absent);
    };
    checkFixture();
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
    checkFixture();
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
    const parallel=async(first)=>await act(async()=>root.render(React.createElement(React.Fragment,null,
      React.createElement(FileForgePresentation,{key:"a",state:first,mode:"list",onModeChange:()=>{}}),
      React.createElement(FileForgePresentation,{key:"b",state:ready,mode:"grid",onModeChange:()=>{}})
    )));
    await parallel(ready);
    assert.equal(rows().length,4);
    const ids=rows().map((row,i)=>metadata(row,items[i%2].display_path,i%2===0?known:absent));
    assert.equal(new Set(ids).size,4);
    await parallel({kind:"ready",items:[{...items[0],size_bytes:42,modified_unix_seconds:null}]});
    assert.equal(rows().length,3);
    metadata(rows()[0],items[0].display_path,"Fichier • 42 octets • Date indisponible");
    metadata(rows()[1],items[0].display_path,known);
    metadata(rows()[2],items[1].display_path,absent);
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
    assert.ok(button("Grille"));
    await act(async()=>button("Grille").click());
    assert.match(document.body.textContent,/Catalogue local • métadonnées observées/);
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,0);
    assert.ok(!document.body.textContent.includes("données fictives"));
    assert.ok(!document.body.textContent.includes("épreuve.txt"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("grille native partage page, sélection, actions sûres et refus avec la liste",async()=>{
  const dom=new JSDOM("<!doctype html><body><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,lists=0,inspects=0,intents=0,fail=false;
  const id="real-namespace";
  const ref=id2=>({root_id:id,id:id2});
  const item=(id2,kind,name,size=null)=>({entry_ref:ref(id2),display_path:name,kind,size_bytes:size,modified_unix_seconds:null});
  const entries=[item("folder","directory","X:/fixture/dossier"),item("file","file","X:/fixture/épreuve.txt",0),item("link","symlink","X:/fixture/lien"),...Array.from({length:48},(_,i)=>item("later-"+i,"file","X:/fixture/later-"+i))];
  const catalog={
    async list(req){
      lists++;
      if(fail)throw Error("refus");
      const items=req.parent===null?entries:[];
      return {offset:req.offset,total:items.length,items:items.slice(req.offset,req.offset+req.limit)};
    },
    async inspect(entry_ref){inspects++;return {entry_ref,label:"épreuve.txt",kind:"file",size_bytes:0,modified_unix_seconds:null};},
    async breadcrumb(_,parent){return [{label:"Racine",entry_ref:null},...(parent?[{label:"dossier",entry_ref:parent}]:[])];}
  };
  const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
  const click=async selector=>{const el=document.querySelector(selector);assert.ok(el,selector);assert.ok(!el.disabled);await act(async()=>el.click());};
  const mode=async label=>{assert.ok(button(label));await act(async()=>button(label).click());};
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(FileForgePagination,{
      catalog,detailsCatalog:catalog,mode:"native",rootId:id,copyIntent:{start:()=>{},choose:()=>{intents++;}}
    })));
    assert.equal(lists,1);
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,50);
    await click('[data-fileforge-details="file"]');
    assert.equal(inspects,1);
    await mode("Grille");
    assert.equal(lists,1);
    assert.ok(!document.body.textContent.includes("données fictives"));
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,50);
    const card=file=>[...document.querySelectorAll("[data-fileforge-item]")].find(b=>b.getAttribute("title")?.endsWith(file));
    const selected=card("épreuve.txt");
    assert.equal(selected.getAttribute("aria-pressed"),"true");
    assert.match(selected.textContent,/0 octets/);
    metadata(selected,entries[1].display_path,"Fichier • 0 octets • Date indisponible");
    metadata(card("/dossier"),entries[0].display_path,"Dossier • Taille indisponible • Date indisponible");
    metadata(card("/lien"),entries[2].display_path,"Lien non suivi • Taille indisponible • Date indisponible");
    const link=card("/lien").closest("li");
    assert.equal(link.querySelector("[data-copy-intent-source]"),null);
    assert.equal(link.querySelector("[data-fileforge-enter]"),null);
    await click('[aria-label="Favori dossier"]'); // same session favorite
    assert.ok(document.querySelector('[aria-label="Favoris de la session"]'));
    const file=selected.closest("li");
    await act(async()=>file.querySelector("[data-copy-intent-source]").click());
    assert.equal(intents,1);
    assert.equal(lists,1);
    selected.focus();
    await act(async()=>selected.dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowDown",bubbles:true})));
    assert.equal(document.activeElement,card("/lien"));
    // No directory navigation/intent by selection alone.
    assert.equal(lists,1);
    assert.equal(intents,1);
    await mode("Liste");
    assert.equal(lists,1);
    assert.equal(document.querySelector('[data-fileforge-details="link"]').getAttribute("aria-pressed"),"true");
    await mode("Grille");
    await mode("Suivant");
    assert.equal(lists,2);assert.equal(document.querySelectorAll("[data-fileforge-item]").length,1);
    metadata(card("/later-47"),entries[50].display_path,"Fichier • Taille indisponible • Date indisponible");
    fail=true;
    await mode("Précédent");
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,0);
    assert.equal(document.querySelectorAll("[data-fileforge-row]").length,0);
    assert.ok(document.querySelector('[role="alert"]'));
    assert.equal(document.querySelector("[data-copy-intent-source]"),null);
    fail=false;
    await mode("Réessayer");
    await click('[data-fileforge-enter="folder"]');
    assert.match(document.body.textContent,/Aucune entrée disponible sur cette page/);
    assert.equal(document.querySelectorAll("[data-fileforge-item]").length,0);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
