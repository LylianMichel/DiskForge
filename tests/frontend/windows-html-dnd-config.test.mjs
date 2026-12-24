import assert from "node:assert/strict";
import {test} from "node:test";
import {readFileSync} from "node:fs";
import {JSDOM} from "jsdom";
import {createServer} from "vite";

const config=(name)=>JSON.parse(readFileSync(new URL("../../src-tauri/"+name,import.meta.url),"utf8"));
test("Windows WebView disables native file-drop without widening any Tauri configuration",()=>{
 const base=config("tauri.conf.json"),windows=config("tauri.windows.conf.json"),installer=config("tauri-installer.conf.json");
 // RFC 7396 arrays replace, not merge: keep every configured window attribute.
 assert.deepEqual(windows,{app:{windows:base.app.windows.map(window=>({...window,dragDropEnabled:false}))}});
 assert.equal(base.app.windows.length,1);
 assert.ok(base.app.security.csp);
 assert.equal(installer.app,undefined,"installer must not override Windows window/CSP config");
 assert.deepEqual(config("capabilities/default.json").permissions,[]);
});

test("global drop guard cancels default navigation without reading payload or stopping child handlers",async()=>{
 const dom=new JSDOM("<!doctype html><main><div id='target'></div></main>");
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {installDropNavigationGuard}=await server.ssrLoadModule("/src/stitch/dropNavigationGuard.ts");
  const document=dom.window.document,target=document.getElementById("target");
  const remove=installDropNavigationGuard(document);
  const seen=[];
  for(const name of ["dragover","drop"])target.addEventListener(name,event=>seen.push([name,event.defaultPrevented]));
  const opaque={get files(){throw Error("must not read files")},getData(){throw Error("must not read payload")}};
  for(const name of ["dragover","drop"]){
   const event=new dom.window.Event(name,{bubbles:true,cancelable:true});
   Object.defineProperty(event,"dataTransfer",{get(){throw Error("global guard must not inspect DataTransfer")}});
   assert.equal(target.dispatchEvent(event),false);
   assert.equal(event.defaultPrevented,true);
  }
  assert.deepEqual(seen,[["dragover",true],["drop",true]],"capture guard not stopPropagation");
  // Guard also applies outside any custom panel. No path or file extraction.
  const outside=new dom.window.Event("drop",{bubbles:true,cancelable:true});
  Object.defineProperty(outside,"dataTransfer",{value:opaque});
  assert.equal(document.body.dispatchEvent(outside),false);
  remove();
  const after=new dom.window.Event("drop",{bubbles:true,cancelable:true});
  assert.equal(target.dispatchEvent(after),true,"cleanup removes the capture listener");
 }finally{await server.close();dom.window.close();}
});
