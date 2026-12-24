import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
test("Pause native : ID exact, demande ≠ pause, reprise après revalidation et annulation",async()=>{
 const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/#/transfert"});
 for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root,job=null,requests=[],cancels=[],nextId=8,delayPause=false,releasePause;
 const api={
   transferStatus:async()=>job,
   chooseTransfer:async(...a)=>{assert.deepEqual(a,[]);job={id:nextId++,source:"C:\\fixture\\a.txt",destination:"D:\\fixture\\a.txt",total_bytes:8,copied_bytes:2,status:"copying",phase:"copying",partial_name:null,error:null,sha256:null,updated_at:3};return job;},
   setTransferPaused:async(id,paused)=>{assert.equal(id,job.id);requests.push([id,paused]);job={...job,phase:paused?"pause_requested":"resume_requested"};if(delayPause)await new Promise(r=>releasePause=r);},
   cancelTransfer:async(id)=>{assert.equal(id,job.id);cancels.push(id);job={...job,status:"interrupted",phase:undefined,partial_name:".diskforge-part"};},
 };
 const button=t=>[...document.querySelectorAll("button")].find(b=>b.textContent===t);
 const click=async t=>{const el=button(t);assert.ok(el,t);assert.equal(el.disabled,false);await act(async()=>el.click());};
 try{
  const {NativeTransferCopyPanel}=await server.ssrLoadModule("/src/stitch/NativeTransfer.tsx");
  const {useTransfer}=await server.ssrLoadModule("/src/stitch/useTransfer.ts");
  function Harness(){return React.createElement(NativeTransferCopyPanel,{transfer:useTransfer(api),origin:"transfer"});}
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(Harness)));
  assert.equal(button("Mettre la copie en pause"),undefined);assert.deepEqual(requests,[]);
  await click("Choisir un fichier et sa destination");
  await click("Mettre la copie en pause");
  assert.deepEqual(requests,[[8,true]]);
  assert.ok(document.body.textContent.includes("pas encore confirmée"));assert.ok(!document.body.textContent.includes("Copie réellement en pause"));
  job={...job,phase:"paused"};await click("Actualiser le transfert");assert.ok(document.body.textContent.includes("Copie réellement en pause"));
  await click("Reprendre la copie");assert.deepEqual(requests,[[8,true],[8,false]]);
  assert.ok(document.body.textContent.includes("revalidation")||document.body.textContent.includes("identités"));
  assert.equal(button("Mettre la copie en pause"),undefined);
  job={...job,phase:"copying",copied_bytes:4};await click("Actualiser le transfert");assert.ok(button("Mettre la copie en pause"));
  job={...job,phase:"finalizing"};await click("Actualiser le transfert");assert.ok(!button("Mettre la copie en pause"));assert.ok(document.body.textContent.includes("pause indisponible"));
  job={...job,phase:"publishing"};await click("Actualiser le transfert");assert.equal(button("Annuler la copie").disabled,true);assert.ok(document.body.textContent.includes("Publication engagée"));assert.deepEqual(cancels,[]);
  job={...job,phase:"paused"};await click("Actualiser le transfert");await click("Annuler la copie");assert.deepEqual(cancels,[8]);
  assert.equal(button("Reprendre la copie"),undefined);assert.ok(document.body.textContent.includes("Interrompu"));
  await click("Choisir un fichier et sa destination");delayPause=true;
  await click("Mettre la copie en pause");assert.deepEqual(requests.at(-1),[9,true]);assert.ok(releasePause);
  await click("Annuler la copie");assert.deepEqual(cancels,[8,9]);
  await act(async()=>releasePause());
  assert.equal(button("Reprendre la copie"),undefined);
  assert.ok(document.body.textContent.includes("Interrompu"));
  assert.ok(!document.body.textContent.includes("Pause demandée ; attente de l’arrêt effectif"),"late pause response cannot overrule newer cancellation");
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
