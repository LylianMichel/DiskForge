import assert from "node:assert/strict";
import {test} from "node:test";
import {createServer} from "vite";
import {JSDOM} from "jsdom";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("FileForge intelligence uses only observed entries",async()=>{
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {displayedEntries,LARGE_FILE_BYTES}=await server.ssrLoadModule("/src/stitch/fileForgeIntelligence.ts");
  const e=(id,name,kind,size)=>({entry_ref:{id,root_id:"scope"},display_path:"D:\\"+name,kind,size_bytes:size,modified_unix_seconds:null});
  const entries=[e("docs","Documents","directory",null),e("game","SteamLibrary","directory",null),e("project","Cargo.toml","file",8),e("big","film.bin","file",LARGE_FILE_BYTES*2),e("unknown","unknown","file",null),e("link","Jeux","symlink",null)];
  assert.deepEqual(displayedEntries(entries,"steam","games","original").map(x=>x.entry_ref.id),["game"]);
  assert.deepEqual(displayedEntries(entries,"","projects","original").map(x=>x.entry_ref.id),["project"]);
  assert.deepEqual(displayedEntries(entries,"","documents","original").map(x=>x.entry_ref.id),["docs"]);
  assert.deepEqual(displayedEntries(entries,"","large","size").map(x=>x.entry_ref.id),["big"]);
  assert.equal(displayedEntries(entries,"missing","all","original").length,0);
  assert.deepEqual(entries.map(x=>x.entry_ref.id),["docs","game","project","big","unknown","link"]);
 }finally{await server.close();}
});

test("double-panel opens only selected root; favorites remain session-only",async()=>{
 const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
 for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root;const calls=[];
 const entry=(id,name,kind,size)=>({entry_ref:{root_id:"scope",id},display_path:"D:\\"+name,kind,size_bytes:size,modified_unix_seconds:null});
 const items=[entry("docs","Documents","directory",null),entry("big","huge.bin","file",2*1024**3)];
 const catalog={list:async req=>{calls.push(req);assert.equal(req.root_id,"scope");return {offset:req.offset,total:req.parent?0:items.length,items:req.parent?[]:items}},inspect:async ref=>({entry_ref:ref,label:"Documents",kind:"directory",size_bytes:null,modified_unix_seconds:null}),breadcrumb:async(_root,ref)=>[{entry_ref:null,label:"Racine"},...(ref?[{entry_ref:ref,label:"Documents"}]:[])]};
 try{
  const {FileForgeWorkspace}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(FileForgeWorkspace,{api:catalog,selection:{root_id:"scope",initial_parent:null}})));
  assert.equal(calls.length,1);
  const favorite=document.querySelector('button[aria-label="Favori Documents"]');assert.ok(favorite);await act(async()=>favorite.click());
  assert.equal(calls.length,1);assert.ok(document.querySelector('[aria-label="Favoris de la session"]'));assert.equal(localStorage.length,0);
  const double=[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Double panneau"));await act(async()=>double.click());
  assert.equal(calls.length,2);assert.ok(document.querySelector('[aria-label="Panneau droit FileForge"]'));
  const sort=document.querySelectorAll("select")[0];sort.value="size";await act(async()=>sort.dispatchEvent(new Event("change",{bubbles:true})));
  assert.equal(calls.length,2);
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
