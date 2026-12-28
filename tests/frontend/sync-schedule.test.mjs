import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
test("planification : opt-in, pause/reprise et annulation déléguées, aucun transfert",async()=>{
 const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost"});
 for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root,starts=0,pauses=[],cancel=0,resolve,mode="waiting";const api={
  chooseAndScheduleLocalSync:async(...a)=>{assert.deepEqual(a,[15,4]);starts++;return mode==="invalid"?{status:"observed",revision:null}:new Promise(r=>resolve=r);},
  setSyncSchedulePaused:async paused=>{pauses.push(paused);},
  cancelLocalSyncPreview:async()=>{cancel++;resolve({status:"cancelled",revision:null});}
 };
 const button=t=>[...document.querySelectorAll("button")].find(b=>b.textContent===t);
 try{
  const {NativeSyncSchedule}=await server.ssrLoadModule("/src/stitch/NativeSyncSchedule.tsx");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(NativeSyncSchedule,{api,disabled:false,onBusyChange:()=>{}})));
  assert.equal(starts,0);assert.equal(cancel,0);assert.deepEqual(pauses,[]);
  assert.equal(document.querySelectorAll("select.syncforge-select").length,2);
  assert.deepEqual([...document.querySelectorAll("select")].map(s=>s.value),["15","4"]);
  await act(async()=>button("Planifier et sélectionner").click());assert.equal(starts,1);assert.equal(button("Planifier et sélectionner").disabled,true);
  assert.ok([...document.querySelectorAll("select.syncforge-select")].every(s=>s.disabled));
  await act(async()=>button("Mettre l’attente en pause").click());assert.deepEqual(pauses,[true]);
  await act(async()=>button("Reprendre l’attente").click());assert.deepEqual(pauses,[true,false]);
  await act(async()=>resolve({status:"observed",revision:{revision:1,new_versions:2,unchanged:0,absent:0,history_count:2}}));
  assert.ok(document.body.textContent.includes("révision 1"));
  await act(async()=>button("Planifier et sélectionner").click());await act(async()=>button("Annuler l’observation planifiée").click());assert.equal(cancel,1);assert.ok(document.body.textContent.includes("Observation annulée"));
  mode="invalid";await act(async()=>button("Planifier et sélectionner").click());assert.ok(document.querySelector('[role="alert"]'));
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("Une commande de planification en vol retient le verrou partagé",async()=>{
 const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
 for(const name of ["window","document","HTMLElement","Event","MouseEvent"])
  Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 const root=createRoot(document.getElementById("root"));
 const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
 const click=async text=>{
  const control=button(text);
  assert.ok(control,text);
  assert.equal(control.disabled,false);
  await act(async()=>control.click());
 };
 try{
  const {NativeSyncSchedule}=await server.ssrLoadModule("/src/stitch/NativeSyncSchedule.tsx");
  for(const [command,rejected,jobFailed] of [
   ["Annuler l’observation planifiée",true,false],
   ["Mettre l’attente en pause",false,true],
   ["Annuler l’observation planifiée",false,false],
  ]){
   let finishJob,failJob,finishControl,starts=0;
   const busy=[];
   const pending=()=>new Promise((resolve,reject)=>{
    finishControl=()=>rejected?reject(Error("fixture refusal")):resolve();
   });
   const api={
    chooseAndScheduleLocalSync:async()=>{
     starts++;
     if(starts>1)return null;
     return new Promise((resolve,reject)=>{finishJob=resolve;failJob=reject;});
    },
    setSyncSchedulePaused:pending,
    cancelLocalSyncPreview:pending,
   };
   await act(async()=>root.render(React.createElement(NativeSyncSchedule,{
    key:command+rejected,api,disabled:false,onBusyChange:value=>busy.push(value),
   })));
   await click("Planifier et sélectionner");
   await click(command);
   assert.equal(typeof finishControl,"function");
   await act(async()=>{
    if(jobFailed)failJob(Error("fixture observation error"));
    else finishJob({status:"observed",revision:{revision:9,new_versions:1,unchanged:0,absent:0,history_count:1}});
   });
   assert.deepEqual(busy,[true],"la commande en vol doit retenir le verrou partagé");
   assert.equal(button("Planifier et sélectionner").disabled,true);
   assert.equal(button("Annuler l’observation planifiée").disabled,true);
   await act(async()=>button("Planifier et sélectionner").click());
   assert.equal(starts,1);
   await act(async()=>finishControl());
   assert.deepEqual(busy,[true,false]);
   if(jobFailed)assert.match(document.querySelector('[role="alert"]').textContent,/Observation indisponible/);
   else assert.match(document.body.textContent,/révision 9/);
   await click("Planifier et sélectionner");
   assert.equal(starts,2);
  }
 }finally{
  await act(async()=>root.unmount());
  await server.close();
  dom.window.close();
 }
});
