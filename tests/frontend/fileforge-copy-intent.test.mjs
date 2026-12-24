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
 const fakeTransfer=(data={})=>{
  const values=new Map(Object.entries(data));
  return {
   get types(){return [...values.keys()];},
   get files(){throw Error("OS files must not be read");},
   getData(){throw Error("OS payload must not be read");},
   setData(type,value){values.set(type,value);},
   clearData(){values.clear();},effectAllowed:"all",dropEffect:"none",values,
  };
 };
 const send=async(type,target,data)=>{
  const event=new Event(type,{bubbles:true,cancelable:true});
  Object.defineProperty(event,"dataTransfer",{value:data});
  await act(async()=>target.dispatchEvent(event));
  return event;
 };
 try{
  const {default:App}=await server.ssrLoadModule("/src/App.tsx");
  const {installDropNavigationGuard}=await server.ssrLoadModule("/src/stitch/dropNavigationGuard.ts");
  removeDropGuard=installDropNavigationGuard(document);
  const {COPY_INTENT_TYPE,COPY_INTENT_VALUE}=await server.ssrLoadModule("/src/stitch/fileForgeCopyIntent.ts");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(App,{adapter:api})));
  // Even outside FileForge, browser navigation on a drop is refused
  // without reading any data from an external transfer.
  const opaque=new Proxy({}, {get(){throw Error("external payload must not be read");}});
  assert.equal((await send("dragover",document.body,opaque)).defaultPrevented,true);
  assert.equal((await send("drop",document.body,opaque)).defaultPrevented,true);
  assert.equal(requests,0);
  await click("Choisir la racine FileForge");
  assert.equal(intent(),null,"single pane cannot accept drag intent");
  await click("Double panneau");
  const left=pane("gauche"),right=pane("droit");
  assert.equal(left.querySelectorAll("[draggable=true]").length,1,"only the ordinary file can signal intent");
  assert.equal(right.querySelectorAll("[draggable=true]").length,1);
  const knownReads=listCalls;const storageCount=localStorage.length;
  // No external paths or forged markers may mutate state.
  const external=fakeTransfer({"text/uri-list":"file:///C:/sensitive",Files:"ignored"});
  await send("dragover",right,external);assert.equal(external.dropEffect,"none");
  assert.equal((await send("drop",right,external)).defaultPrevented,true);
  const forged=fakeTransfer({[COPY_INTENT_TYPE]:COPY_INTENT_VALUE});
  await send("drop",right,forged);assert.doesNotMatch(intent().textContent,/Intention marquée/);
  const data=fakeTransfer({"text/plain":"potential path"});
  const source=left.querySelector("[draggable=true]");
  await send("dragstart",source,data);
  assert.deepEqual([...data.values],[[COPY_INTENT_TYPE,COPY_INTENT_VALUE]],"no source name, path or EntryRef");
  await send("dragover",left,data);assert.equal(data.dropEffect,"none");
  await send("drop",left,data);assert.doesNotMatch(intent().textContent,/Intention marquée/);
  await send("dragover",right,data);assert.equal(data.dropEffect,"copy");
  await send("drop",right,data);await send("dragend",source,data);
  assert.match(intent().textContent,/Intention marquée. Ce geste n’a lancé aucune copie/);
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
