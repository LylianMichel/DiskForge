import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
test("journal SyncForge: aucun appel spontané, données validées, export explicite et annulation",async()=>{
 const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost"});
 for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root,reads=0,exports=0,mode="valid";const api={
  listSyncJournal:async(...a)=>{assert.deepEqual(a,[]);reads++;return [{id:2,total_bytes:8,copied_bytes:mode==="bad"?9:8,status:"published",updated_at:10,restore_candidate:true,source:"LEAK"}]},
  exportSyncJournal:async(...a)=>{assert.deepEqual(a,["csv"]);exports++;return exports===1?null:"syncforge-journal-2.csv";}
 };
 const button=t=>[...document.querySelectorAll("button")].find(b=>b.textContent===t);
 try{
  const {NativeSyncJournal}=await server.ssrLoadModule("/src/stitch/NativeSyncJournal.tsx");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(NativeSyncJournal,{api,disabled:false,onBusyChange:()=>{}})));
  assert.equal(reads,0);assert.equal(exports,0);assert.equal(button("Exporter le journal CSV").disabled,true);
  await act(async()=>button("Consulter le journal SyncForge").click());
  assert.equal(reads,1);assert.equal(exports,0);assert.ok(document.body.textContent.includes("#2"));assert.ok(!document.body.textContent.includes("LEAK"));assert.match(document.querySelector("tbody").textContent,/Publiée/);assert.doesNotMatch(document.querySelector("tbody").textContent,/published/);
  await act(async()=>button("Exporter le journal CSV").click());assert.equal(exports,1);assert.ok(document.body.textContent.includes("Export annulé"));
  await act(async()=>button("Exporter le journal CSV").click());assert.equal(exports,2);assert.ok(document.body.textContent.includes("Export vérifié"));
  mode="bad";await act(async()=>button("Consulter le journal SyncForge").click());assert.equal(button("Exporter le journal CSV").disabled,true);assert.ok(document.querySelector('[role="alert"]'));
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
