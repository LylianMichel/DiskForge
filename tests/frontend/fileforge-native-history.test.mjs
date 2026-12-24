import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Historique FileForge natif : relecture, refus, branchement, onglets/panneaux et révocation",async()=>{
  const dom=new JSDOM("<!doctype html><body><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,blocked=new Set(),pending=null,resolves;
  const calls=[];
  const id="root-history";
  const ref=name=>({root_id:id,id:name});
  const item=(name,kind="directory")=>({entry_ref:ref(name),kind,display_path:name,size_bytes:kind==="file"?0:null,modified_unix_seconds:null});
  const items={root:[item("alpha"),item("omega")],alpha:[item("beta")],beta:[item("gamma","file")],omega:[item("delta","file")]};
  const page=request=>({offset:request.offset,total:items[request.parent?.id??"root"].length,items:items[request.parent?.id??"root"]});
  const api={
    async list(request){
      assert.equal(request.root_id,id);
      const name=request.parent?.id??"root";
      calls.push(name);
      if(blocked.has(name))throw Error("refus");
      if(pending===name)return new Promise(resolve=>{resolves=()=>resolve(page(request));});
      return page(request);
    },
    async inspect(entry_ref){return {entry_ref,label:entry_ref.id,kind:"directory",size_bytes:null,modified_unix_seconds:null};},
    async breadcrumb(root_id,parent){assert.equal(root_id,id);return [{label:"Racine",entry_ref:null},...(parent?[{label:parent.id,entry_ref:parent}]:[])];}
  };
  const button=(within,label)=>[...within.querySelectorAll("button")].find(b=>b.textContent.trim()===label);
  const click=async(within,label)=>{const b=button(within,label);assert.ok(b,label);assert.ok(!b.disabled,label);await act(async()=>b.click());};
  const activePanel=()=>document.querySelector('[aria-label="Panneau gauche FileForge"] > div:not([hidden])');
  const previous="Dossier précédent",forward="Dossier suivant",rootLabel="Revenir à la racine";
  try{
    const {FileForgeWorkspace}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    const mount=async(catalog=api,initial_parent=null)=>await act(async()=>reactRoot.render(React.createElement(FileForgeWorkspace,{api:catalog,selection:{root_id:id,initial_parent},edits:{busy:false,execute:async()=>{throw Error("aucune opération attendue");}}})));
    await mount();
    let left=activePanel();
    assert.ok(button(left,previous).disabled);
    await click(left,"alpha");
    await click(left,"beta");
    assert.ok(left.textContent.includes("gamma"));assert.equal(calls.at(-1),"beta");
    assert.equal(document.activeElement.textContent,"Navigation FileForge");
    await click(left,previous);
    assert.equal(calls.at(-1),"alpha");
    await click(left,forward);
    assert.equal(calls.at(-1),"beta");
    blocked.add("alpha");
    await click(left,previous);
    assert.ok(left.querySelector('[role="alert"]'));
    assert.equal(left.querySelector("[data-fileforge-row]"),null);
    assert.equal(left.querySelector('[aria-label="Métadonnées et fil d’Ariane"]'),null);
    assert.ok(button(left,forward).disabled); // cursor remains beta
    await click(left,"Revenir au dernier dossier validé");
    assert.equal(calls.at(-1),"beta");
    assert.ok(left.textContent.includes("gamma"));
    blocked.clear();
    await click(left,previous);
    await click(left,previous);
    await click(left,"omega");
    assert.ok(button(left,forward).disabled); // branch truncates forward
    await click(document,"Double panneau");
    const right=document.querySelector('[aria-label="Panneau droit FileForge"]');
    assert.ok(button(right,previous).disabled);
    await click(right,"alpha");
    assert.ok(left.textContent.includes("delta"));
    await click(document,"Nouvel onglet");
    const second=activePanel();
    assert.notEqual(second,left);
    assert.ok(button(second,previous).disabled);
    await click(document,"Onglet 1");
    assert.ok(activePanel().textContent.includes("delta"));
    await click(activePanel(),rootLabel);
    pending="alpha";
    await click(activePanel(),"alpha");
    assert.equal(activePanel().querySelector("[data-fileforge-row]"),null);
    await click(activePanel(),previous); // last successful root had omega behind it
    assert.ok(activePanel().textContent.includes("delta"));
    await act(async()=>resolves());
    assert.ok(activePanel().textContent.includes("delta")); // stale alpha cannot replace omega
    pending=null;
    // Same root + same catalogue but a new origin invalidates old tabs, history,
    // copy intentions and pending requests; no stale metadata/form may survive.
    pending="alpha";
    await click(activePanel(),rootLabel);
    await click(activePanel(),"alpha");
    assert.equal(activePanel().querySelector('[aria-label="Opérations locales FileForge"]'),null);
    const resolveOld=resolves;
    await mount(api,ref("omega"));
    assert.equal(document.querySelector('[aria-label="Panneau droit FileForge"]'),null);
    assert.equal(document.querySelector('[data-fileforge-tab="2"]'),null);
    assert.ok(button(activePanel(),previous).disabled);
    assert.ok(activePanel().textContent.includes("delta"));
    await act(async()=>resolveOld());
    assert.ok(activePanel().textContent.includes("delta"));
    assert.ok(!activePanel().textContent.includes("beta"));
    assert.equal(activePanel().querySelector('[aria-label="Renommer l’entrée"] button').disabled,true);
    pending=null;
    await mount({...api}); // same root ID but replaced capability
    assert.ok(button(activePanel(),previous).disabled);
    assert.ok(activePanel().textContent.includes("alpha"));
    const reset=activePanel();
    for(let i=0;i<35;i++){
      await click(reset,"omega");await click(reset,rootLabel);
    }
    let count=0;
    while(!button(reset,previous).disabled&&count<=64){await click(reset,previous);count++;}
    assert.equal(count,63);
    assert.ok(button(reset,previous).disabled);
    await click(document,"Nouvel onglet");
    await act(async()=>document.querySelector('[aria-label="Fermer l’onglet 1"]').click());
    assert.ok(button(activePanel(),previous).disabled);
    // Exercise same-instance caller of the pagination renderer, independently
    // of the workspace wrapper: changed initial parent discards pending lists.
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const render=async initialParent=>await act(async()=>reactRoot.render(React.createElement(FileForgePagination,{
      catalog:api,detailsCatalog:api,mode:"native",rootId:id,initialParent,
      edits:{busy:false,execute:async()=>{throw Error("aucune opération attendue");}}
    })));
    await render(null);
    pending="alpha";
    await click(document,"alpha");
    const oldList=resolves;
    assert.equal(document.querySelector('[aria-label="Opérations locales FileForge"]'),null);
    await render(ref("omega"));
    await act(async()=>oldList());
    assert.match(document.body.textContent,/delta/);
    assert.ok(!document.body.textContent.includes("beta"));
    assert.ok(button(document,previous).disabled);
    assert.ok(document.querySelector('[aria-label="Renommer l’entrée"] button').disabled);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
