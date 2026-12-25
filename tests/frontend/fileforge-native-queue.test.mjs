import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

// Renderer/IPC intent tests only. Native Windows fixtures separately exercise
// the shared copy worker and owner revocation. No actual user files.
test("FileForge file candidate : explicit add/dispatch/cancel, exact observation, no automatic copy",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,revision=1,requests=[],rows=[],refuse=false,duplicate=false,actions=0;
  const view=()=>({epoch:3,revision,rows:[...rows]});
  const waiting=id=>({id,phase:"waiting_for_confirmation",total_bytes:3,copied_bytes:0});
  const expectFence=(e,r)=>{assert.equal(e,3);assert.equal(r,revision);revision++;};
  const api={
    snapshot:async(...a)=>{assert.deepEqual(a,[]);requests.push(["snapshot"]);if(duplicate)return {epoch:3,revision:++revision,rows:[waiting(6),waiting(6)]};return view();},
    pick:async(e,r,...a)=>{assert.deepEqual(a,[]);expectFence(e,r);requests.push(["pick",e,r]);rows.push(waiting(rows.length?9:7));return view();},
    dispatch:async(e,r,id,...a)=>{assert.deepEqual(a,[]);expectFence(e,r);requests.push(["dispatch",e,r,id]);assert.equal(id,7);if(refuse)throw "Sélection native refusée";rows=[{...rows[0],phase:"copy_published",copied_bytes:3},...rows.slice(1)];return view();},
    cancel:async(e,r,id,...a)=>{assert.deepEqual(a,[]);expectFence(e,r);requests.push(["cancel",e,r,id]);assert.equal(id,9);rows=[rows[0],{...rows[1],phase:"cancelled_before_start"}];return view();},
  };
  const find=name=>{const b=[...document.querySelectorAll("button")].find(x=>x.textContent.includes(name));assert.ok(b,name);return b;};
  const click=async name=>{const b=find(name);assert.equal(b.disabled,false,name);await act(async()=>b.click());};
  try{
    const {useCopyQueue}=await server.ssrLoadModule("/src/stitch/useCopyQueue.ts");
    const {NativeCopyQueue}=await server.ssrLoadModule("/src/stitch/NativeCopyQueue.tsx");
    const {nativeApi}=await server.ssrLoadModule("/src/stitch/nativeApi.ts");
    assert.equal(nativeApi.fileForgeQueueApi,undefined,"candidate OFF by default");
    const changed=()=>actions++;
    function Harness({enabled=true}){const q=useCopyQueue(enabled?api:undefined,changed);return React.createElement(NativeCopyQueue,{queue:q,blocked:false,sharedActive:false});}
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(Harness,{enabled:false})));
    assert.deepEqual(requests,[]);assert.equal(document.querySelector('[aria-label="File native de copies"]'),null);
    await act(async()=>root.render(React.createElement(Harness,{enabled:true})));
    assert.deepEqual(requests,[["snapshot"]]);
    assert.equal(find("Confirmer et démarrer").disabled,true);
    await click("Ajouter une copie");await click("Ajouter une copie");
    assert.equal(requests.filter(r=>r[0]==="dispatch").length,0,"no auto-dispatch on selection");
    assert.match(document.body.textContent,/#7.*En attente de confirmation native/);
    await click("Confirmer et démarrer");
    assert.equal(requests.filter(r=>r[0]==="dispatch").length,1);
    assert.match(document.body.textContent,/#7.*Copie vérifiée et publiée/);
    await click("Retirer");
    assert.equal(requests.filter(r=>r[0]==="cancel").length,1);
    assert.match(document.body.textContent,/#9.*Retirée avant copie/);
    assert.equal(find("Confirmer et démarrer").disabled,true);
    assert.equal(actions,4);
    rows=[waiting(7)];revision++;
    await click("Actualiser la file");refuse=true;
    await click("Confirmer et démarrer");
    assert.match(document.body.textContent,/Sélection native refusée/);
    assert.equal(find("Confirmer et démarrer").disabled,true);
    assert.ok(!document.body.textContent.includes("#7"),"stale actionable view removed");
    duplicate=true;await click("Actualiser la file");
    assert.match(document.body.textContent,/incohérente/);
    assert.equal(find("Ajouter une copie").disabled,true);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
