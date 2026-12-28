import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

const ID="root-9001";
const A={root_id:ID,id:"entry-1"};
const B={root_id:ID,id:"entry-2"};
const layout={version:1,tabs:["list","grid"],active:0,right_mode:"list"};
const workspace={
  root_id:ID,layout,tabs:[A,null],right:null,
  tab_sessions:[{history:[null,A,B],cursor:1,favorites:[B]},{history:[null],cursor:0,favorites:[]}],
  right_session:{history:[B,null],cursor:1,favorites:[A]},
};
const copy=value=>structuredClone(value);

test("reprise : adaptateur natif OFF et résultat strictement lié aux nouvelles références",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try {
    const {NATIVE_RESUME_CANDIDATE,checkResumeResult,checkResumeInput}=await server.ssrLoadModule("/src/stitch/fileForgeResumeApi.ts");
    const {fileForgeNativeApi}=await server.ssrLoadModule("/src/stitch/fileForgeNativeApi.ts");
    assert.equal(NATIVE_RESUME_CANDIDATE,false);
    assert.equal(fileForgeNativeApi.resume,undefined);
    assert.deepEqual(checkResumeResult(workspace),workspace);
    assert.deepEqual(checkResumeInput({root_id:ID,layout,tabs:workspace.tab_sessions,right:workspace.right_session}),
      {root_id:ID,layout,tabs:workspace.tab_sessions,right:workspace.right_session});
    for(const poison of [
      value=>{value.root_id="root-111";},
      value=>{value.tabs[0]=B;},
      value=>{value.tab_sessions[0].cursor=99;},
      value=>{value.tab_sessions[0].favorites=[B,B];},
      value=>{value.tab_sessions[0].history[1]={root_id:"root-111",id:"entry-1"};},
      value=>{value.tab_sessions[0].path="C:/fixture";},
      value=>{value.right_session=null;},
      value=>{delete value.right_session;},
      value=>{value.layout.extra=true;},
    ]) {
      const bad=copy(workspace);poison(bad);assert.throws(()=>checkResumeResult(bad));
    }
  }finally{await server.close();}
});

test("reprise candidate : annulation, disque absent, deux onglets et panneau indépendant, sauvegarde explicite",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent","Element","Node"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot;
  try {
    const {NativeFileForge}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
    const {useFileForge}=await server.ssrLoadModule("/src/stitch/useFileForge.ts");
    const requests=[],saves=[],closed=[];
    let attempts=0,selectionCalls=0,releaseB=null,failInitial=true,failNext=false;
    const directory=(ref,label)=>({entry_ref:ref,display_path:label,kind:"directory",size_bytes:null,modified_unix_seconds:null});
    const api={
      resume:{
        choose:async()=>{
          attempts++;
          if(attempts===1)return null;
          if(attempts===2)throw new Error("fixture disk absent");
          return copy(workspace);
        },
        save:async value=>{saves.push(copy(value));return true;},
      },
      choose:async()=>{selectionCalls++;throw new Error("ordinary picker must not be used by resume");},
      close:async root=>closed.push(root),
      list:async request=>{
        requests.push(copy(request));
        assert.equal(request.root_id,ID);
        if(request.parent?.id===A.id&&failInitial){
          failInitial=false;
          throw new Error("fixture : première page restaurée indisponible");
        }
        if(request.parent?.id===B.id){
          if(failNext){failNext=false;throw new Error("fixture : dossier suivant indisponible");}
          await new Promise(resolve=>{releaseB=resolve;});
          return {items:[],offset:0,total:0};
        }
        const items=request.parent?.id===A.id?[directory(B,"nested")]:[directory(A,"alpha")];
        return {items,offset:0,total:items.length};
      },
      inspect:async ref=>({entry_ref:ref,label:ref.id===A.id?"alpha":"nested",kind:"directory",size_bytes:null,modified_unix_seconds:null}),
      breadcrumb:async(root,parent)=>{
        assert.equal(root,ID);
        return parent===null?[{label:"Racine sélectionnée",entry_ref:null}]:
          [{label:"Racine sélectionnée",entry_ref:null},{label:parent.id===A.id?"alpha":"nested",entry_ref:parent}];
      },
    };
    function Harness(){return React.createElement(NativeFileForge,{session:useFileForge(api)});}
    reactRoot=createRoot(document.getElementById("root"));
    const button=(text,scope=document)=>Array.from(scope.querySelectorAll("button")).find(el=>el.textContent===text);
    const click=async(text,scope=document)=>{const el=button(text,scope);assert.ok(el,text);assert.equal(el.disabled,false);await act(async()=>el.click());};
    await act(async()=>reactRoot.render(React.createElement(Harness)));
    assert.equal(attempts,0);assert.equal(requests.length,0);assert.equal(saves.length,0);
    await click("Reprendre la session");
    assert.equal(attempts,1);assert.equal(requests.length,0);
    assert.match(document.body.textContent,/reprise annulée/);
    await click("Reprendre la session");
    assert.equal(attempts,2);assert.equal(requests.length,0);
    assert.match(document.querySelector("[role=alert]").textContent,/disque absent/);
    await click("Reprendre la session");
    assert.equal(selectionCalls,0);assert.equal(attempts,3);
    const left=document.querySelector('[aria-label="Panneau gauche FileForge"]');
    const active=()=>Array.from(left.children).find(el=>!el.hidden&&el.querySelector('[aria-label="FileForge navigation"]'));
    const right=document.querySelector('[aria-label="Panneau droit FileForge"]');
    assert.ok(left&&right);
    assert.ok(active());
    const alert=()=>active().querySelector("[role=alert]");
    assert.match(alert().textContent,/Dossier inaccessible/);
    assert.ok(!button("Revenir au dernier dossier validé",active()),"Aucune visite validée dans ce panneau");
    await click("Réessayer",active());
    assert.ok(!alert());
    assert.match(active().textContent,/nested/);
    assert.match(right.textContent,/alpha/);
    assert.equal(button("Dossier précédent",active()).disabled,false);
    assert.equal(button("Dossier suivant",active()).disabled,false);
    assert.equal(requests.length,4);
    assert.ok(requests.every(request=>request.root_id===ID));
    assert.equal(requests.filter(request=>request.parent?.id===A.id).length,2);
    assert.equal(requests.filter(request=>request.parent===null).length,2);
    assert.equal(saves.length,0);

    // After a successful listing, a failed navigation can recover that exact visit.
    failNext=true;
    await click("Dossier suivant",active());
    assert.match(alert().textContent,/Dossier inaccessible/);
    await click("Revenir au dernier dossier validé",active());
    assert.ok(!alert());
    assert.equal(requests.at(-1).parent.id,A.id);
    assert.match(active().textContent,/nested/);

    // Candidate save must not infer last valid state while a page is pending.
    await click("Dossier suivant",active());
    assert.equal(typeof releaseB,"function");
    await click("Enregistrer la session");
    assert.equal(saves.length,0);
    assert.match(document.querySelector('[aria-label="Enregistrer la session FileForge"] [role=alert]').textContent,/validation/);
    await act(async()=>releaseB());
    await click("Enregistrer la session");
    assert.equal(saves.length,1);
    assert.deepEqual(saves[0],{root_id:ID,layout,tabs:[
      {history:[null,A,B],cursor:2,favorites:[B]},
      {history:[null],cursor:0,favorites:[]},
    ],right:{history:[B,null],cursor:1,favorites:[A]}});
    assert.doesNotMatch(JSON.stringify(saves[0]),/alpha|nested|path|token/);
    await click("Fermer la racine FileForge");
    assert.deepEqual(closed,[ID]);
    assert.match(document.body.textContent,/Aucun accès FileForge/);
    assert.equal(saves.length,1);
  }finally{
    if(reactRoot)await act(async()=>reactRoot.unmount());
    await server.close();dom.window.close();
  }
});

test("Une reprise tardive ferme uniquement sa racine après démontage",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent","Element","Node"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  let finishResume;
  const closes=[],reads=[];
  const adapter=(name,choose)=>({
    choose,
    close:async id=>{closes.push([name,id]);},
    list:async request=>{reads.push([name,request.root_id]);return {offset:request.offset,total:0,items:[]};},
    breadcrumb:async()=>[{label:"Racine",entry_ref:null}],
  });
  const former={
    ...adapter("ancien",async()=>{throw Error("Le sélecteur ordinaire ne doit pas être appelé");}),
    resume:{choose:()=>new Promise(resolve=>{finishResume=resolve;}),save:async()=>false},
  };
  const current=adapter("nouveau",async()=>({root_id:"root-9002",initial_parent:null}));
  try{
    const {NativeFileForge}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
    const {useFileForge}=await server.ssrLoadModule("/src/stitch/useFileForge.ts");
    function Harness({api}){return React.createElement(NativeFileForge,{session:useFileForge(api)});}
    const render=(api,key)=>act(async()=>root.render(React.createElement(Harness,{api,key})));
    const click=async label=>{
      const button=[...document.querySelectorAll("button")].find(b=>b.textContent===label);
      assert.ok(button,label);
      assert.equal(button.disabled,false);
      await act(async()=>button.click());
    };
    await render(former,"ancien");
    await click("Reprendre la session");
    assert.equal(typeof finishResume,"function");
    await render(current,"nouveau");
    await click("Choisir la racine FileForge");
    assert.deepEqual(reads,[["nouveau","root-9002"]]);
    await act(async()=>finishResume(copy(workspace)));
    assert.deepEqual(closes,[["ancien",ID]]);
    assert.deepEqual(reads,[["nouveau","root-9002"]]);
    assert.doesNotMatch(document.body.textContent,/Session reprise/);
    await click("Fermer la racine FileForge");
    assert.deepEqual(closes,[["ancien",ID],["nouveau","root-9002"]]);
  }finally{
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});
