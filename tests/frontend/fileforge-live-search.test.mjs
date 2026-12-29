import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

// react-dom is imported before JSDOM creates a window, so its legacy input
// event fallback may use attachEvent/detachEvent when an input gets focus.
// Bridge those legacy registrations to the fixture DOM event API only.
function installInputFocusShim(dom){
  Object.defineProperties(dom.window.HTMLElement.prototype,{
    attachEvent:{configurable:true,value(name,listener){this.addEventListener(name.slice(2),listener);}},
    detachEvent:{configurable:true,value(name,listener){this.removeEventListener(name.slice(2),listener);}},
  });
}

test("Recherche FileForge native : opt-in, même scan, exclusions révisent le scope et effacement",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  installInputFocusShim(dom);
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot, revision=1, excluded=false, enableCalls=0, queryCalls=[], jobIds=[], directoryCalls=0, cleared=0, exclusionCalls=0, finishExclusion;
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
      async query(request,jobId){assert.deepEqual(request.scope,token());queryCalls.push(request);jobIds.push(jobId);return {scope:token(),page:{scan_id:7,total:excluded?0:1,page:request.page,page_size:100,files:excluded?[]:[item]}};},
      async cancel(){throw Error("Unexpected cancel");},
      async directories(scope,page){directoryCalls++;assert.deepEqual(scope,token());return {scope:token(),page,page_size:50,total:2,items:[{index:4,display_path:"X:/chosen/docs",excluded},{index:9,display_path:"X:/chosen/archive/docs",excluded:false}]};},
      async setExclusion(scope,index,flag){assert.deepEqual(scope,token());assert.equal(index,4);assert.equal(flag,true);if(++exclusionCalls===1)return token();await new Promise(resolve=>{finishExclusion=resolve;});excluded=flag;revision++;return token();},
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
    const exclusion=button("Exclure",panel());
    const exclusionButtons=Array.from(panel().querySelectorAll("button[aria-pressed]"));
    const exclusionNames=()=>exclusionButtons.map(control=>control.getAttribute("aria-label")??control.textContent.trim());
    assert.deepEqual(exclusionNames(),["Exclure X:/chosen/docs","Exclure X:/chosen/archive/docs"]);
    const group=exclusion.closest('[role="group"]');
    assert.ok(group);
    exclusion.focus();
    await click("Exclure",panel());
    assert.ok(document.activeElement===group,"focus stays in the exclusions group on refusal");
    // An explicit toggle requires a new revision. A response with the old
    // scope cannot attest the change (the backend's idempotent no-op).
    assert.equal(revision,1);
    assert.equal(exclusionCalls,1);
    assert.equal(queryCalls.length,1);
    assert.ok(!panel().textContent.includes("épreuve.txt"));
    const refusal=panel().querySelector('[role="alert"]');
    assert.ok(refusal,"same revision must not confirm an exclusion");
    assert.match(refusal.textContent,/Exclusion refusée/);
    assert.equal(button("Exclure",panel()).getAttribute("aria-pressed"),"false");
    assert.equal(button("Exclure",panel()).disabled,false);
    exclusion.focus();
    await click("Exclure",panel());
    assert.equal(exclusion.disabled,true);
    assert.ok(document.activeElement===group,"focus remains usable while the exclusion button is disabled");
    const sort=form.elements.sort;
    sort.focus();
    await act(async()=>finishExclusion());
    assert.equal(document.activeElement,sort,"the response must not steal focus");
    assert.equal(revision,2);
    assert.equal(exclusionCalls,2);
    assert.equal(queryCalls.length,1);
    assert.ok(!panel().textContent.includes("épreuve.txt"));
    assert.equal(panel().querySelector('[role="alert"]'),null);
    assert.equal(button("Inclure",panel()).getAttribute("aria-pressed"),"true");
    assert.deepEqual(exclusionNames(),["Inclure X:/chosen/docs","Exclure X:/chosen/archive/docs"]);
    await act(async()=>form.dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
    assert.equal(queryCalls.at(-1).scope.revision,2);
    assert.deepEqual(jobIds,[1,2]);
    assert.ok(panel().textContent.includes("Aucun résultat"));
    await click("Effacer et désactiver la recherche",panel());
    assert.equal(cleared,1);
    assert.ok(!panel().textContent.includes("X:/chosen/docs"));
    assert.equal(enableCalls,1);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("Recherche native : annulation exacte, réponse tardive ignorée et nouvelle recherche",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  installInputFocusShim(dom);
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot, finishQuery, acknowledge, requests=[], cancelCalls=[];
  const scope={root_id:"root-12",scan_id:7,revision:1};
  const scan={scan_id:7,status:"completed",complete:true,cached:false};
  const response=(id,path)=>({scope,page:{scan_id:7,total:1,page:0,page_size:100,files:[{path,size:id,mtime:null}]}});
  const adapter={
    async enable(){return scope;},
    query(request,id){
      requests.push([request,id]);
      if(id===1||id===3)return new Promise(resolve=>{finishQuery=resolve;});
      return Promise.resolve(response(id,"X:/fixture/current.txt"));
    },
    cancel(s,id){
      cancelCalls.push([s,id]);
      return new Promise((resolve,reject)=>{acknowledge=id===3?reject:resolve;});
    },
    async clear(){},
  };
  const button=label=>Array.from(document.querySelectorAll("button")).find(b=>b.textContent.includes(label));
  const click=async label=>{const b=button(label);assert.ok(b,label);assert.equal(b.disabled,false);await act(async()=>b.click());};
  const submit=async()=>await act(async()=>document.querySelector("form").dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
  try{
    const {NativeFileForgeSearch}=await server.ssrLoadModule("/src/stitch/NativeFileForgeSearch.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(NativeFileForgeSearch,{api:adapter,rootId:scope.root_id,report:scan})));
    await click("Activer la recherche FileForge");
    await submit();
    assert.equal(requests[0][1],1);
    assert.ok(document.body.textContent.includes("récursives en cours"));
    assert.equal(button("Rechercher dans le scan").disabled,true);
    button("Annuler la recherche").focus();
    await click("Annuler la recherche");
    assert.deepEqual(cancelCalls,[[scope,1]]);
    assert.equal(button("Annuler la recherche").disabled,true);
    assert.ok(document.body.textContent.includes("Annulation demandée"));
    // Deliberately deliver successful metadata after cancellation. No rows
    // may appear, even if the native cancel acknowledgement is still pending.
    await act(async()=>finishQuery(response(1,"X:/fixture/stale.txt")));
    assert.ok(!document.body.textContent.includes("stale.txt"));
    assert.equal(button("Rechercher dans le scan").disabled,true);
    await act(async()=>acknowledge());
    assert.ok(document.body.textContent.includes("Recherche annulée"));
    assert.ok(document.activeElement===document.querySelector('input[name="term"]'),"cancel must leave keyboard focus inside the search");
    assert.equal(button("Rechercher dans le scan").disabled,false);
    await submit();
    assert.equal(requests[1][1],2);
    assert.ok(document.body.textContent.includes("current.txt"));
    await submit();
    assert.ok(!document.body.textContent.includes("current.txt"));
    await click("Annuler la recherche");
    await act(async()=>acknowledge(Error("cancel unavailable")));
    await act(async()=>finishQuery(response(3,"X:/fixture/refused.txt")));
    assert.ok(document.body.textContent.includes("Annulation non confirmée"));
    assert.ok(!document.body.textContent.includes("refused.txt"));
    assert.equal(button("Rechercher dans le scan").disabled,false);
    assert.deepEqual(cancelCalls,[[scope,1],[scope,3]]);
    // Switching adapters with the same root and scan has to revoke the old
    // renderer authority. Receipt of an old pending invocation cannot
    // populate the freshly mounted scope.
    let oldLate, clears=0;
    const former={...adapter,query:()=>new Promise(resolve=>{oldLate=resolve;}),clear:async s=>{assert.deepEqual(s,scope);clears++;}};
    await act(async()=>reactRoot.render(React.createElement(NativeFileForgeSearch,{api:former,rootId:scope.root_id,report:scan})));
    await click("Activer la recherche FileForge");
    await submit();
    const replacement={...adapter};
    await act(async()=>reactRoot.render(React.createElement(NativeFileForgeSearch,{api:replacement,rootId:scope.root_id,report:scan})));
    assert.equal(clears,1);
    await act(async()=>oldLate(response(99,"X:/fixture/stale-adapter.txt")));
    assert.ok(button("Activer la recherche FileForge"));
    assert.ok(!document.body.textContent.includes("stale-adapter.txt"));
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("Recherche native : focus pagination, réponse vide ou erreur, et absence de reprise automatique",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  installInputFocusShim(dom);
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,finishNext,requests=[],clearCalls=0;
  const scope={root_id:"root-12",scan_id:7,revision:1};
  const scan={scan_id:7,status:"completed",complete:true,cached:false};
  const response=(page,total,files)=>({scope,page:{scan_id:7,total,page,page_size:100,files}});
  const file=path=>({path,size:1,mtime:null});
  const first=Array.from({length:100},(_,i)=>file("X:/fixture/"+i+".txt"));
  const adapter={
    async enable(){return scope;},
    query(request,id){
      requests.push([request,id]);
      if(id===1)return Promise.resolve(response(0,101,first));
      if(id===2)return new Promise(resolve=>{finishNext=resolve;});
      if(id===3)return Promise.reject(Error("fixture scan obsolete"));
      return Promise.resolve(response(0,0,[]));
    },
    cancel:async()=>{throw Error("Unexpected cancel");},
    clear:async()=>{clearCalls++;}
  };
  const button=label=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(label));
  const click=async label=>{const b=button(label);assert.ok(b,label);assert.equal(b.disabled,false);await act(async()=>b.click());};
  const submit=async()=>await act(async()=>document.querySelector("form").dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
  try{
    const {NativeFileForgeSearch}=await server.ssrLoadModule("/src/stitch/NativeFileForgeSearch.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(NativeFileForgeSearch,{api:adapter,rootId:scope.root_id,report:scan})));
    await click("Activer la recherche FileForge");await submit();
    const term=document.querySelector('input[name="term"]'),sort=document.querySelector('select[name="sort"]');
    assert.match(document.body.textContent,/101 fichier\(s\)/);
    button("Résultats suivants").focus();
    await click("Résultats suivants");
    assert.ok(document.activeElement===term,"a pending page must not leave focus on a removed button");
    assert.equal(document.querySelector("table"),null,"old result immediately hidden");
    assert.equal(button("Rechercher dans le scan").disabled,true);
    // User moves to a different form control while native query is pending.
    sort.focus();
    await act(async()=>finishNext(response(1,101,[file("X:/fixture/page2.txt")])));
    assert.ok(document.activeElement===sort,"late result must not steal user focus");
    assert.match(document.body.textContent,/page2\.txt/);
    button("Résultats précédents").focus();
    await click("Résultats précédents");
    assert.ok(document.activeElement===term,"failed pagination retains focus in form");
    assert.match(document.querySelector('[role="alert"]').textContent,/Recherche indisponible/);
    assert.doesNotMatch(document.body.textContent,/page2\.txt/);
    assert.equal(document.querySelector("table"),null);
    assert.deepEqual(requests.map(([r,id])=>[r.page,id]),[[0,1],[1,2],[0,3]]);
    await submit();
    assert.match(document.body.textContent,/Aucun résultat sur cette page/);
    assert.equal(document.querySelector('[role="alert"]'),null);
    assert.equal(button("Résultats suivants").disabled,true);
    assert.equal(requests.length,4);
    assert.equal(clearCalls,0);
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("La pagination des exclusions garde le focus dans les dossiers",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  const scope={root_id:"root-12",scan_id:7,revision:1};
  const scan={scan_id:7,status:"completed",complete:true,cached:false};
  const row=index=>({index,display_path:"X:/fixture/dossier-"+index,excluded:false});
  const page=(number,total,items)=>({scope,page:number,page_size:50,total,items});
  const requests=[];
  let finishNext;
  const api={
    enable:async()=>scope,
    clear:async()=>{},
    directories(actual,number){
      assert.deepEqual(actual,scope);
      requests.push(number);
      if(requests.length===1)return Promise.resolve(page(0,51,Array.from({length:50},(_,i)=>row(i))));
      if(requests.length===2)return new Promise(resolve=>{finishNext=resolve;});
      if(requests.length===3)return Promise.reject(Error("fixture"));
      return Promise.resolve(page(0,0,[]));
    },
  };
  const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
  const click=async text=>{
    const control=button(text);
    assert.ok(control,text);
    assert.equal(control.disabled,false);
    await act(async()=>control.click());
  };
  try{
    const {NativeFileForgeSearch}=await server.ssrLoadModule("/src/stitch/NativeFileForgeSearch.tsx");
    await act(async()=>root.render(React.createElement(NativeFileForgeSearch,{api,rootId:scope.root_id,report:scan})));
    await click("Activer la recherche FileForge");
    await click("Afficher les dossiers à exclure");
    const initialPrevious=button("Dossiers précédents");
    assert.equal(initialPrevious.disabled,true);
    await act(async()=>initialPrevious.click());
    assert.deepEqual(requests,[0]);

    const next=button("Dossiers suivants");
    next.focus();
    assert.equal(document.activeElement,next);
    await click("Dossiers suivants");
    assert.equal(next.isConnected,false);
    const focusTarget=document.activeElement;
    assert.notEqual(focusTarget,document.body,"le focus quitte le bouton démonté sans retomber sur la page");
    assert.ok(focusTarget.contains(button("Afficher les dossiers à exclure")));
    const sort=document.querySelector('select[name="sort"]');
    sort.focus();
    await act(async()=>finishNext(page(1,51,[row(50)])));
    assert.equal(document.activeElement,sort,"la réponse tardive ne reprend pas le focus");
    assert.match(document.body.textContent,/dossier-50/);
    assert.equal(button("Dossiers suivants").disabled,true);
    await act(async()=>button("Dossiers suivants").click());
    assert.deepEqual(requests,[0,1]);

    button("Dossiers précédents").focus();
    await click("Dossiers précédents");
    assert.equal(document.activeElement,focusTarget);
    assert.match(document.querySelector('[role="alert"]').textContent,/Dossiers indisponibles/);
    button("Afficher les dossiers à exclure").focus();
    await click("Afficher les dossiers à exclure");
    assert.equal(document.activeElement,focusTarget);
    assert.match(document.body.textContent,/Aucun dossier observé/);
    assert.equal(button("Dossiers précédents").disabled,true);
    assert.equal(button("Dossiers suivants").disabled,true);
    assert.deepEqual(requests,[0,1,0,0]);
  }finally{
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});

test("Recherche native : focus stable lors de l’activation et de l’effacement",async()=>{
  const dom=new JSDOM("<div id='root'></div><button id='outside'>Autre action</button>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name], configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  const scope={root_id:"root-12",scan_id:7,revision:1};
  const scan={scan_id:7,status:"completed",complete:true,cached:false};
  let enableCount=0,clearCount=0,finishEnable,finishClear;
  const api={
    enable(){
      if(++enableCount===2)return Promise.reject(Error("fixture"));
      return new Promise(resolve=>{finishEnable=resolve;});
    },
    clear(){
      if(++clearCount===1)return Promise.reject(Error("fixture"));
      return new Promise(resolve=>{finishClear=resolve;});
    }
  };
  const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent===text);
  const activate="Activer la recherche FileForge",erase="Effacer et désactiver la recherche";
  const clickFocused=async text=>{
    const control=button(text);
    assert.ok(control,text);
    control.focus();
    await act(async()=>control.click());
  };
  try{
    const {NativeFileForgeSearch}=await server.ssrLoadModule("/src/stitch/NativeFileForgeSearch.tsx");
    await act(async()=>root.render(React.createElement(NativeFileForgeSearch,{api,rootId:scope.root_id,report:scan})));
    const group=document.querySelector('[aria-label="Activation de la recherche FileForge"]');
    const outside=document.getElementById("outside");
    await clickFocused(activate);
    const pendingFocus=document.activeElement;
    assert.equal(button(activate).disabled,true);
    await act(async()=>finishEnable(scope));
    assert.notEqual(document.activeElement,document.body,"activation réussie: focus ne retombe pas sur la page");
    assert.equal(pendingFocus,group,"activation en cours: focus sur le groupe stable");
    assert.equal(document.activeElement,group,"activation réussie: le groupe garde le focus");
    assert.ok(button(erase));

    await clickFocused(erase);
    assert.equal(document.activeElement,group,"effacement refusé: focus maintenu");
    assert.match(document.querySelector('[role="alert"]').textContent,/Effacement non confirmé/);
    await clickFocused(erase);
    assert.equal(document.activeElement,group,"effacement en cours: focus sur le groupe stable");
    assert.equal(button(erase).disabled,true);
    outside.focus();
    await act(async()=>finishClear());
    assert.equal(document.activeElement,outside,"réponse tardive: aucun vol de focus");
    assert.ok(button(activate));
    assert.equal(document.querySelector("form"),null);
    await clickFocused(activate);
    assert.equal(document.activeElement,group,"activation refusée: focus maintenu");
    assert.match(document.querySelector('[role="alert"]').textContent,/Recherche refusée/);
    assert.equal(enableCount,2);
    assert.equal(clearCount,2);
  }finally{await act(async()=>root.unmount());await server.close();dom.window.close();}
});
