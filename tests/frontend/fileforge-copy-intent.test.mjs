import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("FileForge copy intent does not send source/destination paths or launch copy",async()=>{
 const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/explorateur"});
 for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root,removeDropGuard,requests=0,listCalls=0,publish=false,current=null;
 const rootId="root-1";
 const entry=(id,path,kind,size)=>({entry_ref:{root_id:rootId,id},display_path:path,kind,size_bytes:size,modified_unix_seconds:null});
 const items=[entry("observed-only","D:\\fixture\\source.txt","file",8),entry("directory-only","D:\\fixture\\target","directory",null),entry("link-only","D:\\fixture\\link","symlink",null)];
 const api={
  listVolumes:async()=>[],
  fileForgeApi:{
   choose:async()=>({root_id:rootId,initial_parent:null}),close:async()=>{},
   list:async req=>{listCalls++;assert.equal(req.root_id,rootId);return {offset:req.offset,total:items.length,items}},
   inspect:async ref=>({entry_ref:ref,label:"source.txt",kind:"file",size_bytes:8,modified_unix_seconds:null}),
   breadcrumb:async()=>[{label:"Racine",entry_ref:null}],
  },
  chooseTransfer:async(...args)=>{assert.deepEqual(args,[]);requests++;if(!publish)return null;current={id:117,source:"X:/fixture/native-source.txt",destination:"Y:/fixture/native-target.txt",total_bytes:8,copied_bytes:8,status:"published",sha256:"8".repeat(64),partial_name:null,error:null,updated_at:1700000000};return current;},
  transferStatus:async()=>current,
 };
 const button=(label,inside=document)=>{const b=[...inside.querySelectorAll("button")].find(x=>x.textContent.includes(label));assert.ok(b,label);return b;};
 const click=async(label,inside=document)=>{const b=button(label,inside);assert.equal(b.disabled,false);await act(async()=>b.click());};
 const pane=side=>document.querySelector('[aria-label="Panneau '+side+' FileForge"]');
 const intent=()=>document.querySelector('[aria-label="Intention de copie FileForge"]');
 const transfer=()=>document.getElementById("fileforge-native-copy");
 const sendDrop=async(type,target)=>{
  const event=new Event(type,{bubbles:true,cancelable:true});
  Object.defineProperty(event,"dataTransfer",{get(){throw Error("DataTransfer not needed");}});
  await act(async()=>target.dispatchEvent(event));
  return event;
 };
 const pointer=async(type,target,x,y,options={})=>{
  const event=new MouseEvent(type,{bubbles:true,cancelable:true,clientX:x,clientY:y,button:0,buttons:type==="pointerup"?0:1,...options});
  Object.defineProperties(event,{pointerId:{value:options.pointerId??1},isPrimary:{value:options.isPrimary??true}});
  await act(async()=>target.dispatchEvent(event));
  return event;
 };
 const physicalClick=async target=>{await act(async()=>target.dispatchEvent(new MouseEvent("click",{bubbles:true,cancelable:true,detail:1})));};
 try{
  const {default:App}=await server.ssrLoadModule("/src/App.tsx");
  const {installDropNavigationGuard}=await server.ssrLoadModule("/src/stitch/dropNavigationGuard.ts");
  removeDropGuard=installDropNavigationGuard(document);
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(App,{adapter:api})));
  // Even outside FileForge, browser navigation on a drop is refused
  // without reading any data from an external transfer.
  assert.equal((await sendDrop("dragover",document.body)).defaultPrevented,true);
  assert.equal((await sendDrop("drop",document.body)).defaultPrevented,true);
  assert.equal(requests,0);
  await click("Choisir la racine FileForge");
  assert.equal(intent(),null,"single pane cannot accept drag intent");
  await click("Double panneau");
  const left=pane("gauche"),right=pane("droit");
  assert.equal(left.querySelectorAll("[data-copy-intent-source]").length,1,"only the ordinary file can signal intent");
  assert.equal(right.querySelectorAll("[data-copy-intent-source]").length,1);
  assert.equal(left.querySelectorAll("[draggable=true]").length,0,"native HTML drag disabled");
  const source=left.querySelector("[data-copy-intent-source]");
  let captured=null,releaseCount=0;
  source.setPointerCapture=id=>{captured=id;};
  source.hasPointerCapture=id=>captured===id;
  source.releasePointerCapture=id=>{assert.equal(id,captured);captured=null;releaseCount++;};
  Object.defineProperty(document,"elementFromPoint",{configurable:true,value:(x,y)=>x>=100?right.querySelector("h2"):x>=0?source:document.body});
  const knownReads=listCalls;const storageCount=localStorage.length;
  // Drop data, forged or external, cannot mark an intention.
  assert.equal((await sendDrop("dragover",right)).defaultPrevented,true);
  assert.equal((await sendDrop("drop",right)).defaultPrevented,true);
  assert.doesNotMatch(intent().textContent,/Intention marquée/);
  // Normal short pointer click remains the accessible alternative.
  await pointer("pointerdown",source,10,10);
  assert.equal(captured,1);
  await pointer("pointerup",source,11,11);
  await physicalClick(source);
  assert.match(intent().textContent,/Choisissez l’autre panneau/);
  // Long movement in same pane cannot create an intention and cannot become click.
  await pointer("pointerdown",source,10,10);
  await pointer("pointermove",source,30,10);
  await pointer("pointerup",source,30,10);
  await physicalClick(source);
  assert.doesNotMatch(intent().textContent,/Choisissez l’autre panneau|Intention marquée/);
  // Cancelled pointer and stale marker cannot complete.
  await pointer("pointerdown",source,10,10);
  await pointer("pointermove",source,120,10);
  assert.equal(right.dataset.copyIntentTarget,"true");
  await pointer("pointercancel",source,120,10);
  await pointer("pointerup",source,120,10);
  await physicalClick(source);
  assert.equal(right.dataset.copyIntentTarget,undefined);
  assert.doesNotMatch(intent().textContent,/Intention marquée|Choisissez l’autre panneau/);
  // Wrong pointer ID and pointer outside are not a destination.
  await pointer("pointerdown",source,10,10);
  await pointer("pointerup",source,120,10,{pointerId:2});
  assert.doesNotMatch(intent().textContent,/Intention marquée/);
  await pointer("pointermove",source,-20,10);
  await pointer("pointerup",source,-20,10);
  await physicalClick(source);
  assert.doesNotMatch(intent().textContent,/Intention marquée|Choisissez l’autre panneau/);
  // Escape cancels a held gesture.
  await pointer("pointerdown",source,10,10);
  await pointer("pointermove",source,120,10);
  const escape=new dom.window.KeyboardEvent("keydown",{key:"Escape",bubbles:true});
  await act(async()=>document.dispatchEvent(escape));
  await pointer("pointerup",source,120,10);
  await physicalClick(source);
  assert.doesNotMatch(intent().textContent,/Intention marquée|Choisissez l’autre panneau/);
  // Lost capture, blur and hidden source all refuse a completion.
  for(const cancel of ["lostpointercapture","blur","hidden"]){
   await pointer("pointerdown",source,10,10);
   await pointer("pointermove",source,120,10);
   if(cancel==="lostpointercapture")await pointer(cancel,source,120,10);
   if(cancel==="blur")await act(async()=>window.dispatchEvent(new Event("blur")));
   if(cancel==="hidden")source.hidden=true;
   await pointer("pointerup",source,120,10);
   source.hidden=false;
   await physicalClick(source);
   assert.doesNotMatch(intent().textContent,/Intention marquée|Choisissez l’autre panneau/);
  }
  // A new physical down for the same pointer replaces a stale gesture.
  await pointer("pointerdown",source,10,10);
  await pointer("pointermove",source,120,10);
  await pointer("pointerdown",source,10,10);
  await pointer("pointerup",source,10,10);
  await physicalClick(source);
  assert.match(intent().textContent,/Choisissez l’autre panneau/);
  // Successful gesture hits the opposite pane through coordinates even when
  // capture sends the event to the original button. No DataTransfer.
  await pointer("pointerdown",source,10,10);
  const move=await pointer("pointermove",source,120,10);
  assert.equal(move.defaultPrevented,true);
  assert.equal(right.dataset.copyIntentTarget,"true");
  await pointer("pointerup",source,120,10);
  await physicalClick(source);
  assert.match(intent().textContent,/Intention marquée. Ce geste n’a lancé aucune copie/);
  assert.equal(right.dataset.copyIntentTarget,undefined);assert.equal(captured,null);assert.ok(releaseCount>=5);
  await click("Effacer l’intention",intent());
  // Capture unavailable: document listeners still see the pointer released over the pane.
  source.setPointerCapture=()=>{throw Error("capture unavailable");};
  await pointer("pointerdown",source,10,10);
  await pointer("pointermove",right,120,10);
  await pointer("pointerup",right,120,10);
  assert.match(intent().textContent,/Intention marquée/);
  assert.equal(listCalls,knownReads);assert.equal(requests,0);
  assert.equal(localStorage.length,storageCount);
  // Focus the existing independent picker; do not activate it automatically.
  await click("Aller à la copie native",intent());assert.equal(document.activeElement,transfer());assert.equal(requests,0);
  await click("Copier un fichier",transfer());assert.equal(requests,1);
  assert.match(transfer().textContent,/Aucune nouvelle copie/);
  // Accessible click/keyboard equivalent is the same non-authoritative intention.
  await click("Effacer l’intention",intent());await click("Intention de copie",left);
  assert.match(intent().textContent,/Choisissez l’autre panneau/);
  await click("Marquer ce panneau comme destination",right);
  assert.equal(document.activeElement,button("Aller à la copie native",intent()),"focus follows the disappearing keyboard target without IPC");
  assert.match(intent().textContent,/Intention marquée/);assert.equal(requests,1);
  // A later explicit native operation is independent of historical intent.
  publish=true;await click("Copier un fichier",transfer());
  assert.equal(requests,2);assert.match(transfer().textContent,/Copie vérifiée et publiée/);
  assert.match(intent().textContent,/Ce geste n’a lancé aucune copie/);
  assert.doesNotMatch(intent().textContent,/Aucune copie démarrée/);
  await click("Double panneau");assert.equal(intent(),null);
  await click("Double panneau");assert.doesNotMatch(intent().textContent,/Intention marquée/);
 }finally{removeDropGuard?.();if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
