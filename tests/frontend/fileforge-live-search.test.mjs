import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("Recherche FileForge native : opt-in, même scan, exclusions révisent le scope et effacement",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot, revision=1, excluded=false, enableCalls=0, queryCalls=[], directoryCalls=0, cleared=0;
  const scan={scan_id:7,root:"X:/chosen",status:"completed",complete:true,file_count:2,entry_count:3,logical_bytes:10,allocated_bytes:null,issue_count:0,issues:[],entries:[],visualization:{folders:[],types:[]},cached:false};
  const item={path:"X:/chosen/docs/épreuve.txt",size:5,mtime:null};
  const token=()=>({root_id:"root-12",scan_id:7,revision});
  const adapter={
    listVolumes:async()=>[],
    chooseAndStart:async()=>({scan_id:7,root:scan.root}),
    snapshot:async()=>scan,
    files:async(id,sort,page)=>({scan_id:id,total:0,page,page_size:100,files:[]}),
    fileForgeApi:{
      choose:async()=>({root_id:"root-12",initial_parent:null}),
      close:async()=>{},
      list:async(request)=>({offset:request.offset,total:0,items:[]}),
      inspect:async()=>{throw Error("none");},
      breadcrumb:async()=>[{label:"Racine",entry_ref:null}],
    },
    fileForgeSearchApi:{
      async enable(rootId,scanId){enableCalls++;assert.equal(rootId,"root-12");assert.equal(scanId,7);return token();},
      async query(request){assert.deepEqual(request.scope,token());queryCalls.push(request);return {scope:token(),page:{scan_id:7,total:excluded?0:1,page:request.page,page_size:100,files:excluded?[]:[item]}};},
      async directories(scope,page){directoryCalls++;assert.deepEqual(scope,token());return {scope:token(),page,page_size:50,total:1,items:[{index:4,display_path:"X:/chosen/docs",excluded}]};},
      async setExclusion(scope,index,flag){assert.deepEqual(scope,token());assert.equal(index,4);excluded=flag;revision++;return token();},
      async clear(scope){assert.deepEqual(scope,token());cleared++;},
    }
  };
  const button=(label,within=document)=>Array.from(within.querySelectorAll("button")).find(b=>b.textContent.includes(label));
  const click=async(label,within=document)=>{const b=button(label,within);assert.ok(b,label);assert.equal(b.disabled,false);await act(async()=>b.click());};
  const panel=()=>document.querySelector('[aria-label="Recherche FileForge native"]');
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(App,{adapter})));
    await click("Choisir la racine FileForge");
    assert.ok(panel());
    assert.equal(enableCalls,0);
    assert.ok(panel().textContent.includes("scan natif complet"));
    await click("Analyser un dossier");
    assert.equal(enableCalls,0);
    await click("Activer la recherche FileForge",panel());
    assert.equal(enableCalls,1);
    assert.equal(queryCalls.length,0);
    assert.equal(directoryCalls,0);
    const form=panel().querySelector("form");
    form.elements.term.value="épreuve";
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
    assert.deepEqual(queryCalls.at(-1),{scope:token(),sort:"path-asc",page:0,filters:{path_contains:"épreuve"}});
    assert.ok(panel().textContent.includes("épreuve.txt"));
    await click("Afficher les dossiers à exclure",panel());
    assert.equal(directoryCalls,1);
    await click("Exclure",panel());
    assert.equal(revision,2);
    assert.equal(queryCalls.length,1);
    assert.ok(!panel().textContent.includes("épreuve.txt"));
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
    assert.equal(queryCalls.at(-1).scope.revision,2);
    assert.ok(panel().textContent.includes("Aucun résultat"));
    await click("Effacer et désactiver la recherche",panel());
    assert.equal(cleared,1);
    assert.ok(!panel().textContent.includes("X:/chosen/docs"));
    assert.equal(enableCalls,1);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
