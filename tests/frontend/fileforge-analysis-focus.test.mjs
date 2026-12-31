import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";

test("FileForge analysis result pagination, sort and retry preserve keyboard focus and exact observations",async()=>{
  const dom=new JSDOM("<!doctype html><body><button id='outside'>Autre panneau</button><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const {createRoot}=await import("react-dom/client");
  const server=await createServer({server:{middlewareMode:true,ws:false},optimizeDeps:{noDiscovery:true,include:[]},appType:"custom"});
  const pending=[],origins=[];
  const files=(...args)=>new Promise((resolve,reject)=>pending.push({args,resolve,reject}));
  const choose=async origin=>{origins.push(origin);return false;};
  const report={scan_id:7,root:"X:/fixture",status:"completed",complete:true,cached:false};
  const state={report,files,fileForge:{api:{},busy:false,choose}};
  const outside=document.getElementById("outside");
  const heading=()=>[...document.querySelectorAll("h2")].find(x=>x.textContent.startsWith("Tous les fichiers observés"));
  const button=text=>[...document.querySelectorAll("button")].find(x=>x.textContent.includes(text));
  const focusClick=async el=>{assert.ok(el);assert.equal(el.disabled,false);el.focus();await act(async()=>el.click());};
  const response=(page,path)=>({scan_id:7,page,page_size:100,total:101,files:[{path,size:7,mtime:null}]});
  let reactRoot;
  try{
    const {NativeFileTable}=await server.ssrLoadModule("/src/stitch/NativeVisualization.tsx");
    reactRoot=createRoot(document.getElementById("root"));outside.focus();
    await act(async()=>reactRoot.render(React.createElement(NativeFileTable,{state})));
    assert.deepEqual(pending[0].args,[7,"size-desc",0,false,{}]);
    await act(async()=>pending[0].resolve(response(0,"X:/fixture/first.txt")));
    assert.equal(document.activeElement,outside,"initial response must not steal focus");

    await focusClick(document.querySelector('[aria-label="Page suivante"]'));
    assert.deepEqual(pending[1].args,[7,"size-desc",1,false,{}]);
    assert.ok(document.activeElement===heading(),"focused pagination must move to stable results heading before unmount");
    assert.ok(!document.body.textContent.includes("first.txt"));
    outside.focus();
    await act(async()=>pending[1].resolve(response(1,"X:/fixture/next.txt")));
    assert.equal(document.activeElement,outside,"late successful page must not steal focus");
    await focusClick(button("Dossier dans FileForge"));
    assert.deepEqual(origins,[{kind:"file_result",scan_id:7,sort:"size-desc",page:1,large_only:false,filters:{},row_index:0}]);

    await focusClick(button("Fichier & chemin"));
    assert.deepEqual(pending[2].args,[7,"path-asc",0,false,{}]);
    assert.ok(document.activeElement===heading(),"focused sort must preserve stable focus");
    outside.focus();
    await act(async()=>pending[2].reject(Error("fixture unavailable")));
    assert.equal(document.activeElement,outside,"late failure must not steal focus");
    assert.match(document.querySelector('[role="alert"]').textContent,/fixture unavailable/);
    assert.equal(button("Dossier dans FileForge"),undefined,"refused page cannot grant stale navigation");
    await focusClick(button("Réessayer"));
    assert.deepEqual(pending[3].args,[7,"path-asc",0,false,{}]);
    assert.ok(document.activeElement===heading(),"focused retry must preserve stable focus");
    outside.focus();
    await act(async()=>pending[3].resolve(response(0,"X:/fixture/retry.txt")));
    assert.equal(document.activeElement,outside,"late retry must not steal focus");
    await act(async()=>document.querySelector('[aria-label="Page suivante"]').click());
    assert.deepEqual(pending[4].args,[7,"path-asc",1,false,{}]);
    assert.equal(document.activeElement,outside,"click from a non-focused trigger must preserve existing focus");
    await act(async()=>pending[4].resolve(response(1,"X:/fixture/final.txt")));
    assert.equal(document.activeElement,outside);
    assert.equal(pending.length,5,"focus changes cannot create extra reads");
    assert.equal(origins.length,1,"no automatic selection");
    const folderButton=button("Dossier dans FileForge");
    await act(async()=>reactRoot.render(React.createElement(NativeFileTable,{state,locale:"en"})));
    assert.equal(button("Folder in FileForge"),folderButton);
    assert.equal(button("Dossier dans FileForge"),undefined);
    assert.equal(pending.length,5,"locale does not start a new read");
    assert.equal(origins.length,1,"locale does not select a folder");
    await focusClick(folderButton);
    assert.deepEqual(origins[1],{kind:"file_result",scan_id:7,sort:"path-asc",page:1,large_only:false,filters:{},row_index:0});
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
