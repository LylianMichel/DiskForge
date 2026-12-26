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

// An adapter can change while a read or a native confirmation is outstanding.
// The replacement gets its own observation; older promises are not authority.
test("FileForge queue : replacement adapter isolates pending observations and controls",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,actions=0;
  const defer=()=>{let resolve;const promise=new Promise(r=>resolve=r);return {promise,resolve};};
  const oldSnapshot=defer(),newPick=defer(),newerSnapshot=defer();
  const waiting=id=>({id,phase:"waiting_for_confirmation",total_bytes:3,copied_bytes:0});
  const requests=[];
  const oldApi={snapshot:()=>{requests.push("old-read");return oldSnapshot.promise;},pick:async()=>{throw Error("old pick");},dispatch:async()=>{throw Error("old dispatch");},cancel:async()=>{throw Error("old cancel");}};
  const newApi={snapshot:async()=>{requests.push("new-read");return {epoch:2,revision:1,rows:[waiting(22)]};},pick:(e,r)=>{requests.push(["new-pick",e,r]);return newPick.promise;},dispatch:async()=>{throw Error("not dispatched");},cancel:async()=>{throw Error("not cancelled");}};
  const newerApi={snapshot:()=>{requests.push("newer-read");return newerSnapshot.promise;},pick:async()=>{throw Error("not picked");},dispatch:async()=>{throw Error("not dispatched");},cancel:async()=>{throw Error("not cancelled");}};
  const find=name=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(name));
  const changed=()=>actions++;
  try{
    const {useCopyQueue}=await server.ssrLoadModule("/src/stitch/useCopyQueue.ts");
    const {NativeCopyQueue}=await server.ssrLoadModule("/src/stitch/NativeCopyQueue.tsx");
    function Harness({api}){const q=useCopyQueue(api,changed);return React.createElement(NativeCopyQueue,{queue:q,blocked:false,sharedActive:false});}
    root=createRoot(document.getElementById("root"));
    const render=api=>act(async()=>root.render(React.createElement(Harness,{api})));
    await render(oldApi);
    assert.deepEqual(requests,["old-read"]);
    await render(newApi);
    assert.deepEqual(requests,["old-read","new-read"],"old pending read must not starve fresh observation");
    assert.match(document.body.textContent,/#22.*En attente/);
    await act(async()=>find("Ajouter une copie").click());
    assert.deepEqual(requests.at(-1),["new-pick",2,1]);
    await act(async()=>oldSnapshot.resolve({epoch:1,revision:9,rows:[waiting(11)]}));
    assert.doesNotMatch(document.body.textContent,/#11/);
    assert.equal(find("Actualiser la file").disabled,true,"old completion must not release newer operation lock");
    await render(newerApi);
    assert.equal(requests.at(-1),"newer-read");
    assert.doesNotMatch(document.body.textContent,/#22/,"previous adapter projection disappears");
    await act(async()=>newPick.resolve({epoch:2,revision:2,rows:[waiting(22),waiting(23)]}));
    assert.doesNotMatch(document.body.textContent,/#22|#23/);
    assert.equal(actions,0,"obsolete mutation completion cannot notify another adapter");
    assert.equal(find("Actualiser la file").disabled,true);
    await act(async()=>newerSnapshot.resolve({epoch:3,revision:1,rows:[waiting(33)]}));
    assert.match(document.body.textContent,/#33.*En attente/);
    assert.equal(find("Actualiser la file").disabled,false);
    assert.deepEqual(requests,["old-read","new-read",["new-pick",2,1],"newer-read"]);
    await render(undefined);
    assert.equal(document.querySelector('[aria-label="File native de copies"]'),null);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("FileForge queue capability : refuse missing, callable, malformed and accessor adapters without reading them",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {fileForgeQueueApiFor}=await server.ssrLoadModule("/src/stitch/fileForgeQueueApi.ts");
    let reads=0,calls=0;
    const method=()=>{calls++;throw Error("No operation expected");};
    const valid={snapshot:method,pick:method,dispatch:method,cancel:method};
    const replacement={...valid};
    const host={fileForgeQueueApi:valid};
    assert.equal(fileForgeQueueApiFor(host),valid);
    assert.equal(fileForgeQueueApiFor(host),valid,"stable candidate identity");
    host.fileForgeQueueApi=replacement;
    assert.equal(fileForgeQueueApiFor(host),replacement,"replacement identity");
    assert.equal(fileForgeQueueApiFor(null),undefined);
    assert.equal(fileForgeQueueApiFor({}),undefined);
    assert.equal(fileForgeQueueApiFor({fileForgeQueueApi:method}),undefined);
    assert.equal(fileForgeQueueApiFor({fileForgeQueueApi:{...valid,cancel:null}}),undefined);
    assert.equal(fileForgeQueueApiFor({fileForgeQueueApi:{snapshot:method}}),undefined);
    assert.equal(fileForgeQueueApiFor({fileForgeQueueApi:[]}),undefined);
    const proxy=new Proxy({}, {get(){reads++;return ()=>{};}});
    assert.equal(fileForgeQueueApiFor(proxy),undefined);
    const accessor=Object.defineProperty({},"fileForgeQueueApi",{get(){reads++;return valid;}});
    assert.equal(fileForgeQueueApiFor(accessor),undefined);
    const unsafe={...valid};
    Object.defineProperty(unsafe,"snapshot",{get(){reads++;return method;}});
    assert.equal(fileForgeQueueApiFor({fileForgeQueueApi:unsafe}),undefined);
    const refusing=new Proxy({}, {getOwnPropertyDescriptor(){throw Error("Unavailable");}});
    assert.equal(fileForgeQueueApiFor(refusing),undefined);
    assert.equal(reads,0,"no accessor or fallback get invoked");assert.equal(calls,0,"no IPC invoked");
  }finally{await server.close();}
});
