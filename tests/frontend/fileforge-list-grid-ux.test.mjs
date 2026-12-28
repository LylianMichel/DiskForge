import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

// Exact display paths identify observations, not paths to reopen or edit.
// A generic adapter supplies safe, already observed entries and tracks reads.
test("list and grid prioritize basenames, retain exact identity, then reveal tools",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","HTMLElement","Event","MouseEvent","KeyboardEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,reads=0,edits=0;
  const rootId="scope-103",ref=id=>({root_id:rootId,id});
  const longName="é".repeat(130)+".txt";
  const fixtures=[
    ["empty","D:\\QA générique\\Un dossier très long\\épreuve.txt","épreuve.txt","file",0],
    ["unknown","D:/QA générique/autre/épreuve.txt","épreuve.txt","file",null],
    ["long","D:\\QA générique/"+longName,longName,"file",9],
    ["folder","\\\\serveur-fictif\\partage\\Archives","Archives","directory",null],
    ["bare","document.md","document.md","file",1]
  ];
  const entries=fixtures.map(([id,path,,kind,size])=>({entry_ref:ref(id),display_path:path,kind,size_bytes:size,modified_unix_seconds:null}));
  const api={async list({offset,parent}){reads++;const items=parent?[]:entries;return {offset,total:items.length,items};},async inspect(entry_ref){const [id,,label,kind,size_bytes]=fixtures.find(x=>x[0]===entry_ref.id);return {entry_ref:ref(id),label,kind,size_bytes,modified_unix_seconds:null};},async breadcrumb(_,parent){return [{label:"Racine",entry_ref:null},...(parent?[{label:"Archives",entry_ref:parent}]:[])];}};
  const byText=(label)=>[...document.querySelectorAll("button")].find(b=>b.textContent===label);
  const before=(a,b)=>assert.ok(a.compareDocumentPosition(b)&dom.window.Node.DOCUMENT_POSITION_FOLLOWING,"reading/tab order follows visual order");
  const details=()=>document.querySelector('aside[aria-label="Détails de l’entrée"]');
  const ops=()=>document.querySelector('[aria-label="Opérations locales FileForge"]');
  const choices=()=>[...document.querySelectorAll('[data-fileforge-name]')];
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(FileForgePagination,{catalog:api,detailsCatalog:api,rootId,mode:"native",edits:{busy:false,execute:async()=>{edits++;}}})));
    for(const mode of ["Liste","Grille"]){
      await act(async()=>byText(mode).click());
      assert.equal(reads,1,"switching mode doesn't read a second page");
      assert.equal(choices().length,fixtures.length);
      for(const [index,[id,path,basename]] of fixtures.entries()){
        const name=choices()[index];assert.equal(name.textContent,basename);
        assert.equal(name.closest("[title]").title,path);
        assert.ok(name.closest("button").getAttribute("aria-label").includes(path));
        const detailsButton=document.querySelector(`[data-fileforge-details="${id}"]`);
        assert.equal(detailsButton?.textContent,"Détails");
        assert.equal(detailsButton.getAttribute("aria-label"),"Détails de l’entrée "+path);
        if(mode==="Grille"&&id==="folder"){
          const enterButton=document.querySelector(`[data-fileforge-enter="${id}"]`);
          assert.equal(enterButton?.textContent,"Ouvrir le dossier");
          assert.equal(enterButton.getAttribute("aria-label"),enterButton.textContent+" "+path);
        }
      }
      const entriesContainer=mode==="Liste"?document.querySelector("table"):document.querySelector('[data-fileforge-mode="grid"]');
      before(document.querySelector('nav[aria-label="Fil d’Ariane FileForge"]'),entriesContainer);
      before(entriesContainer,details());before(details(),ops());
      assert.match(entriesContainer.textContent,/0 octets/);assert.match(entriesContainer.textContent,/Indisponible|indisponible/);
      // Same short label in two observations still selects the correct scoped ID.
      await act(async()=>document.querySelector('[data-fileforge-details="unknown"]').click());
      assert.match(details().textContent,/épreuve.txt.*Indisponible/);
      assert.equal(details().querySelector('[data-fileforge-observed-path]').textContent,fixtures[1][1]);
      assert.equal(edits,0,"presentation cannot execute an edit");
    }
    const nameButtons=()=>choices().map(x=>x.closest("button"));
    const key=async(node,k)=>await act(async()=>node.dispatchEvent(new KeyboardEvent("keydown",{key:k,bubbles:true,cancelable:true})));
    for(const mode of ["Liste","Grille"]){
      await act(async()=>byText(mode).click());
      const names=nameButtons();names[0].focus();
      await key(names[0],"ArrowRight");assert.equal(document.activeElement,names[1]);
      await key(names[1],"End");assert.equal(document.activeElement,names.at(-1));
      await key(names.at(-1),"Home");assert.equal(document.activeElement,names[0]);
      assert.equal(names[0].tabIndex,0);assert.equal(names[1].tabIndex,-1);
      assert.equal(reads,1);assert.equal(edits,0);
    }
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("dual pane independent list/grid projections keep tools after catalogues",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,reads=0,edits=0;
  const rootId="scope-dual",ref=id=>({root_id:rootId,id});
  const items=["alpha.txt","Cargo.toml"].map((name,index)=>({entry_ref:ref(String(index)),display_path:"X:/generic/"+name,kind:"file",size_bytes:index,modified_unix_seconds:null}));
  const catalog={list:async req=>{reads++;return {offset:req.offset,total:items.length,items};},inspect:async entry_ref=>({entry_ref,label:items[Number(entry_ref.id)].display_path.split("/").at(-1),kind:"file",size_bytes:Number(entry_ref.id),modified_unix_seconds:null}),breadcrumb:async()=>[{entry_ref:null,label:"Racine"}]};
  const button=(pane,label)=>[...pane.querySelectorAll("button")].find(b=>b.textContent===label);
  try{
    const {FileForgeWorkspace}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(FileForgeWorkspace,{api:catalog,selection:{root_id:rootId,initial_parent:null},edits:{busy:false,execute:async()=>{edits++;}}})));
    await act(async()=>button(document,"Double panneau").click());
    const left=document.querySelector('[aria-label="Panneau gauche FileForge"]'),right=document.querySelector('[aria-label="Panneau droit FileForge"]');
    await act(async()=>button(left,"Grille").click());
    assert.equal(button(right,"Liste").getAttribute("aria-pressed"),"true");
    for(const [pane,projection] of [[left,'[data-fileforge-mode="grid"]'],[right,'table']]){
      const body=pane.querySelector(projection),ops=pane.querySelector('[aria-label="Opérations locales FileForge"]');
      assert.ok(body.compareDocumentPosition(ops)&dom.window.Node.DOCUMENT_POSITION_FOLLOWING);
      assert.equal(body.querySelectorAll('[data-fileforge-name]').length,2);
    }
    const inspector=left.querySelector('aside[aria-label="Détails de l’entrée"]');
    await act(async()=>left.querySelector('[data-fileforge-details="0"]').click());
    assert.match(inspector.textContent,/alpha.txt/);
    const category=[...left.querySelectorAll("select")].find(s=>[...s.options].some(o=>o.value==="projects"));
    await act(async()=>{category.value="projects";category.dispatchEvent(new Event("change",{bubbles:true}));});
    assert.equal(left.querySelectorAll('[data-fileforge-name]').length,1);
    assert.doesNotMatch(inspector.textContent,/alpha.txt/,"hidden selection cannot display stale metadata");
    assert.equal(inspector.querySelector('[data-fileforge-observed-path]'),null);
    assert.match(inspector.textContent,/Sélectionnez une entrée/);
    assert.equal(left.querySelector('form[aria-label="Renommer l’entrée"] input').disabled,true);
    await act(async()=>{category.value="all";category.dispatchEvent(new Event("change",{bubbles:true}));});
    assert.equal(left.querySelectorAll('[data-fileforge-name]').length,2);
    assert.match(inspector.textContent,/alpha.txt/);
    assert.equal(right.querySelectorAll('[data-fileforge-name]').length,2);
    assert.equal(reads,2);assert.equal(edits,0);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
