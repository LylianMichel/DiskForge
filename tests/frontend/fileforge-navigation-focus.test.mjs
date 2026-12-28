import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";

test("FileForge : navigation et nouvelle tentative ne reprennent pas le focus après une réponse différée",async()=>{
  const dom=new JSDOM("<!doctype html><body><button id='outside'>Autre panneau</button><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const {createRoot}=await import("react-dom/client");
  const server=await createServer({server:{middlewareMode:true,ws:false},optimizeDeps:{noDiscovery:true,include:[]},appType:"custom"});
  let reactRoot;
  const rootId="scope-focus",folder={root_id:rootId,id:"opaque-folder"};
  const entries=[{entry_ref:folder,display_path:"X:/fictif/Été",kind:"directory",size_bytes:null,modified_unix_seconds:null}];
  const pending=[];
  const catalog={list:request=>new Promise((resolve,reject)=>pending.push({request,resolve,reject}))};
  const page=items=>({offset:0,total:items.length,items});
  const heading=()=>document.querySelector('section[aria-label="FileForge navigation"] h2');
  const search=()=>document.querySelector('input[type="search"]');
  const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
  const click=async node=>{assert.ok(node);assert.equal(node.disabled,false);node.focus();await act(async()=>node.click());};
  try{
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    const outside=document.getElementById("outside");
    outside.focus();
    await act(async()=>reactRoot.render(React.createElement(FileForgePagination,{catalog,rootId,mode:"native"})));
    assert.equal(pending.length,1);
    await act(async()=>pending[0].resolve(page(entries)));
    assert.ok(document.activeElement===outside,"initial read must not move focus");

    await click(document.querySelector('[data-fileforge-list-item]'));
    assert.equal(pending.length,2);
    assert.deepEqual(pending[1].request.parent,folder);
    const focusDuringNavigation=document.activeElement;
    assert.ok(document.querySelector('[aria-busy="true"]'));
    search().focus();
    await act(async()=>pending[1].resolve(page([])));
    assert.match(document.body.textContent,/Aucune entrée disponible/);
    assert.ok(document.activeElement===search(),"navigation reply must not steal newly chosen focus in same pane");
    assert.ok(focusDuringNavigation===heading(),"explicit navigation preserves focus while row unmounts");

    await click(button("Revenir à la racine"));
    assert.equal(pending.length,3);
    assert.equal(pending[2].request.parent,null);
    assert.ok(document.activeElement===heading());
    outside.focus();
    await act(async()=>pending[2].reject(Error("refused")));
    assert.match(document.querySelector('[role="alert"]').textContent,/Dossier inaccessible/);
    assert.ok(document.activeElement===outside,"refused reply must not steal focus from another pane");

    await click(button("Réessayer"));
    assert.equal(pending.length,4);
    assert.equal(pending[3].request.parent,null);
    assert.ok(document.activeElement===heading(),"explicit retry preserves focus while error control unmounts");
    search().focus();
    await act(async()=>pending[3].resolve(page(entries)));
    assert.equal(document.querySelector('[role="alert"]'),null);
    assert.ok(document.activeElement===search(),"retry reply must not steal focus");
    assert.equal(pending.length,4,"focus changes must not request additional data");
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
