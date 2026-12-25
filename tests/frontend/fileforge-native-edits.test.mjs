import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";
test("FileForge: formulaire de nom, sélection explicite, confirmation native déléguée et révocation",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot, calls=[];
  const file={entry_ref:{root_id:"root-12",id:"entry-1"},display_path:"X:/chosen/original.txt",kind:"file",size_bytes:7,modified_unix_seconds:null};
  const api={
    listVolumes:async()=>[],
    fileForgeApi:{
      choose:async()=>({root_id:"root-12",initial_parent:null}),
      close:async()=>{},
      list:async(request)=>({offset:request.offset,total:1,items:[file]}),
      inspect:async()=>({entry_ref:file.entry_ref,label:"original.txt",kind:"file",size_bytes:7,modified_unix_seconds:null}),
      breadcrumb:async()=>[{label:"Racine",entry_ref:null}],
    },
    fileForgeEditApi:{
      async edit(request){calls.push(request);return calls.length===1?
        {root_id:"root-12",status:"cancelled",selection_revoked:false,invalidated_analysis:{scan_id:null,duplicate_job_id:null},message:"Action annulée avant toute écriture."}:
        {root_id:"root-12",status:"applied",selection_revoked:true,invalidated_analysis:{scan_id:null,duplicate_job_id:null},message:"Action vérifiée. Sélectionnez de nouveau la racine."};}
    }
  };
  const button=(label)=>Array.from(document.querySelectorAll("button")).find(b=>b.textContent.includes(label));
  const click=async(label)=>{const b=button(label);assert.ok(b,label);assert.equal(b.disabled,false);await act(async()=>b.click());};
  const editPanel=()=>document.querySelector('[aria-label="Opérations locales FileForge"]');
  const submit=async(name,value)=>{
    const form=editPanel().querySelector('form[aria-label="'+name+'"]');
    assert.ok(form,name);form.elements.name.value=value;
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
  };
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(App,{adapter:api})));
    assert.equal(editPanel(),null);assert.equal(calls.length,0);
    await click("Choisir la racine FileForge");
    assert.ok(editPanel());assert.equal(calls.length,0);
    assert.ok(button("Renommer").disabled);
    await submit("Créer un dossier","nouveau");
    assert.deepEqual(calls[0],{kind:"create_directory",root_id:"root-12",parent:null,name:"nouveau"});
    assert.ok(document.body.textContent.includes("Action annulée"));
    const details=document.querySelector('[data-fileforge-details="entry-1"]');
    await act(async()=>details.click());
    await submit("Renommer l’entrée","renommé.txt");
    assert.deepEqual(calls[1],{kind:"rename",root_id:"root-12",entry:file.entry_ref,name:"renommé.txt"});
    assert.equal(calls.length,2);
    assert.ok(document.body.textContent.includes("Action vérifiée"));
    assert.equal(editPanel(),null);
    assert.ok(!document.body.textContent.includes("X:/chosen/original.txt"));
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
