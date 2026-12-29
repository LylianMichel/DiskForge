import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("FileForge natif: choix explicite, deux panneaux et révocation, aucun secours fixture", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, chooseCount=0, closeCount=0, listCount=0;
  let nextSelection={root_id:"root-99",initial_parent:null};
  const folder={root_id:"root-99",id:"folder"};
  const item=(id,kind,display,size)=>({entry_ref:{id,root_id:"root-99"},display_path:display,kind,size_bytes:size,modified_unix_seconds:null});
  const fileForgeApi={
    async choose(origin){chooseCount++;assert.equal(origin,null);return nextSelection;},
    async close(id){assert.equal(id,"root-99");closeCount++;},
    async list(request){
      listCount++;
      assert.equal(request.root_id,"root-99");
      const items=request.parent===null?[item("folder","directory","X:/chosen/épreuve",null)]:[item("file","file","X:/chosen/épreuve/vide.txt",0)];
      return {offset:request.offset,total:items.length,items};
    },
    async inspect(ref){return {entry_ref:ref,label:"épreuve",kind:"directory",size_bytes:null,modified_unix_seconds:null};},
    async breadcrumb(id,parent){assert.equal(id,"root-99");return [{label:"Racine sélectionnée",entry_ref:null},...(parent?[{label:"épreuve",entry_ref:folder}]:[])];}
  };
  const button=(text,within=document)=>Array.from(within.querySelectorAll("button")).find(b=>b.textContent.includes(text));
  const click=async(text,within=document)=>{const el=button(text,within);assert.ok(el,text);assert.equal(el.disabled,false);await act(async()=>el.click());};
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:{listVolumes:async()=>[],fileForgeApi}})));
    assert.ok(document.body.textContent.includes("FileForge — navigation locale"));
    assert.equal(chooseCount,0);
    assert.equal(listCount,0);
    await click("Choisir la racine FileForge");
    assert.equal(chooseCount,1);
    assert.ok(document.body.textContent.includes("épreuve"));
    assert.ok(!document.body.textContent.includes("Données fictives"));
    await click("Double panneau");
    const dual=document.querySelector('[aria-label="Panneau droit FileForge"]');
    assert.ok(dual);
    const left=document.querySelector('[aria-label="Panneau gauche FileForge"]');
    assert.ok(left);
    await click("épreuve",left);
    assert.ok(left.textContent.includes("vide.txt"));
    assert.ok(!dual.textContent.includes("vide.txt"));
    nextSelection=null;
    await click("Choisir la racine FileForge");
    assert.ok(left.textContent.includes("vide.txt"));
    await click("Fermer la racine FileForge");
    assert.equal(closeCount,1);
    assert.ok(!document.body.textContent.includes("X:/chosen"));
    assert.ok(!document.body.textContent.includes("Données fictives"));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("Saut réel de vue: cartographie, résultats et doublons transmettent uniquement des coordonnées d'observation", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/treemap"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  const observed={path:"X:/chosen/docs/a.txt",size:5,mtime:null};
  const scan={scan_id:7,root:"X:/chosen",status:"completed",complete:true,file_count:2,entry_count:3,logical_bytes:10,allocated_bytes:null,issue_count:0,issues:[],entries:[],visualization:{folders:[{label:"docs",path:"X:/chosen/docs",logical_bytes:10,file_count:2}],types:[{label:".txt",path:null,logical_bytes:10,file_count:2}]},cached:false};
  const job={job_id:3,scan_id:7,status:"completed",complete:true,candidate_count:2,hashed_count:2,group_count:1,issues:[],issue_count:0};
  const api={
    listVolumes:async()=>[],
    chooseAndStart:async()=>({scan_id:7,root:scan.root}),
    snapshot:async()=>scan,
    files:async(id,sort,page)=>({scan_id:id,total:1,page,page_size:100,files:[observed]}),
    startDuplicates:async()=>job,
    duplicateSummary:async()=>job,
    duplicateGroups:async()=>({job_id:3,total:1,page:0,page_size:20,groups:[{group_index:0,size:5,sha256:"fiction",path_count:2,decision:null}]}),
    duplicatePaths:async()=>({job_id:3,group_index:0,total:2,page:0,page_size:50,paths:[observed.path,"X:/chosen/docs/b.txt"]}),
    fileForgeApi:{
      async choose(origin){calls.push(origin);const id="root-"+calls.length;return {root_id:id,initial_parent:{root_id:id,id:"observed-parent"}};},
      async close(){},
      async list(request){return {offset:request.offset,total:0,items:[]};},
      async inspect(){throw Error("aucune entrée");},
      async breadcrumb(id,parent){return [{label:"Racine sélectionnée",entry_ref:null},...(parent?[{label:"docs",entry_ref:parent}]:[])];},
    }
  };
  const button=text=>Array.from(document.querySelectorAll("button")).find(b=>b.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el,text);assert.equal(el.disabled,false);await act(async()=>el.click());};
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  const updateHash=async()=>await act(async()=>window.dispatchEvent(new Event("hashchange")));
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    await click("Analyser un dossier");
    await act(async()=>document.querySelector("[data-native-block='0']").click());
    await click("Ouvrir dans FileForge (lecture seule)");
    await updateHash();
    assert.equal(location.hash,"#/explorateur");
    assert.deepEqual(calls.at(-1),{kind:"treemap",scan_id:7,block_index:0});
    assert.ok(document.querySelector('[aria-label="Panneau gauche FileForge"]').textContent.includes("docs"));
    await click("Dossier dans FileForge");
    assert.deepEqual(calls.at(-1),{kind:"file_result",scan_id:7,sort:"size-desc",page:0,large_only:false,filters:{},row_index:0});
    await navigate("doublons");
    await click("Vérifier les doublons");
    await click("Groupe 1");
    await click("Dossier dans FileForge");
    await updateHash();
    assert.deepEqual(calls.at(-1),{kind:"duplicate",scan_id:7,job_id:3,group_index:0,member_index:0});
    assert.equal(location.hash,"#/explorateur");
    assert.equal(calls.length,3);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});

test("Selection received after FileForge unmount closes only its root",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  let finishSelection,finishClose;
  const closes=[],reads=[];
  const adapter=(name,choose,close)=>({
    listVolumes:async()=>[],
    fileForgeApi:{
      choose,close,
      list:async request=>{reads.push([name,request.root_id]);return {offset:request.offset,total:0,items:[]};},
      breadcrumb:async()=>[{label:"Racine",entry_ref:null}],
    },
  });
  const former=adapter("former",()=>new Promise(resolve=>{finishSelection=resolve;}),id=>{
    closes.push(["former",id]);
    return new Promise(resolve=>{finishClose=resolve;});
  });
  const current=adapter("current",async()=>({root_id:"root-202",initial_parent:null}),async id=>{
    closes.push(["current",id]);
  });
  const picker=()=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Choisir la racine FileForge"));
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const render=value=>act(async()=>root.render(React.createElement(App,{adapter:value,key:value===former?"former":"current"})));
    await render(former);
    await act(async()=>picker().click());
    assert.equal(typeof finishSelection,"function");
    await render(current);
    await act(async()=>finishSelection({root_id:"root-201",initial_parent:null}));
    assert.deepEqual(closes,[["former","root-201"]]);
    assert.deepEqual(reads,[]);
    assert.equal(picker().disabled,false);
    await act(async()=>picker().click());
    await act(async()=>finishClose());
    assert.deepEqual(reads,[["current","root-202"]]);
    assert.deepEqual(closes,[["former","root-201"]]);
  }finally{
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});

test("Treemap requires a fresh block selection after scan replacement",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/#/treemap"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  const report=(scan_id,label)=>({
    scan_id,root:"X:/fixture",status:"completed",complete:true,cached:false,
    visualization:{folders:[{label,path:"X:/fixture/"+label,logical_bytes:1,file_count:1}],types:[]},
  });
  const first=report(7,"first"),second=report(8,"replacement");
  const chosen=[];
  const fileForge={api:{},busy:false,choose:async origin=>{chosen.push(origin);return false;}};
  const action=()=>[...document.querySelectorAll("button")].find(button=>button.textContent.includes("Ouvrir dans FileForge"));
  const select=()=>act(async()=>document.querySelector("[data-native-block='0']").click());
  try{
    const {NativeTreemap}=await server.ssrLoadModule("/src/stitch/NativeVisualization.tsx");
    const render=report=>act(async()=>root.render(React.createElement(NativeTreemap,{report,fileForge})));
    await render(first);
    await select();
    assert.ok(action());
    await render(second);
    assert.ok(!action(),"a replacement report must not inherit the old block index");
    assert.equal(document.querySelector("[data-native-block='0']").getAttribute("aria-pressed"),"false");
    assert.deepEqual(chosen,[]);
    await select();
    await act(async()=>action().click());
    assert.deepEqual(chosen,[{kind:"treemap",scan_id:8,block_index:0}]);
    await render(first);
    assert.ok(!action(),"returning to the first report does not restore a stale selection");
    await select();
    await render(report(7,"refresh-same-id"));
    assert.ok(!action(),"a new observation with a reused ID must also require a new selection");
  }finally{await act(async()=>root.unmount());await server.close();dom.window.close();}
});
