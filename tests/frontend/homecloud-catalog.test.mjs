import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";

// Synthetic observations only; never use an account, native call or transport.
const item=(index)=>({id:`item-${index}`,kind:index===0?"folder":"file",label:`fixture-${String(index).padStart(3,"0")}.txt`,sizeBytes:index===0?null:index-1});
const page=(offset=0,total=130,limit=64,revision=9)=>({kind:"page",offset,total,limit,revision,items:Array.from({length:Math.min(limit,total-offset)},(_,i)=>item(offset+i))});
const first={query:"",offset:0,limit:64,expectedRevision:null};

test("HomeCloud catalogue projection : native bounds, literal query, malformed and stale refusal",async()=>{
 const server=await createServer({cacheDir:".homecloud-local/catalog-vite-cache",server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {decodeCatalogResponse,normalizedCatalogQuery}=await server.ssrLoadModule("/src/features/homecloud/homeCloudCatalogState.ts");
  const {FEATURE_FLAGS,MODULES,resolveShellRoute}=await server.ssrLoadModule("/src/stitch/moduleRegistry.ts");
  assert.equal(FEATURE_FLAGS.homecloud,false);assert.equal(MODULES.homecloud.available,false);assert.equal(resolveShellRoute("#/homecloud").kind,"unavailable");
  assert.equal(normalizedCatalogQuery("  FiXtUrE-001.TXT "),"fixture-001.txt");
  for(const query of ["a/b","*","%","a\n","é","a".repeat(65)])assert.equal(normalizedCatalogQuery(query),null,query);
  assert.deepEqual(decodeCatalogResponse(page(),first),page());
  assert.equal(decodeCatalogResponse(page(64,130,64,10),{...first,offset:64,expectedRevision:9}).kind,"stale");
  const duplicate=page(); duplicate.items[1]=duplicate.items[0];
  const badFolder=page();badFolder.items[0].sizeBytes=0;
  const unsafe=page();unsafe.items[0].label="../bad";
  const id=page();id.items[1].id="a\n";
  const extra=page();extra.items[0].path="not a renderer field";
  for(const malformed of [duplicate,badFolder,unsafe,id,extra,{...page(),revision:0},{...page(),offset:64},{...page(),total:4097},{...page(),limit:65},{...page(),items:page().items.slice(1)},{...page(),items:[...page().items,item(64)]}])
    assert.deepEqual(decodeCatalogResponse(malformed,first),{kind:"unavailable"});
  assert.equal(decodeCatalogResponse(page(),{...first,query:"not-found"}).kind,"unavailable");
  assert.deepEqual(decodeCatalogResponse({kind:"refused",items:[item(0)]},first),{kind:"unavailable"});
  assert.deepEqual(decodeCatalogResponse({kind:"offline"},first),{kind:"offline"});
  assert.equal(decodeCatalogResponse(page(4095,4096,1),{...first,offset:4095,limit:1,expectedRevision:9}).kind,"page");
 }finally{await server.close();}
});

test("HomeCloud catalogue candidate : explicit search, loading, bounded pages and old responses never reappear",async()=>{
 const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
 for(const name of ["window","document","location","localStorage","HTMLElement","HTMLInputElement","Event","MouseEvent","KeyboardEvent","InputEvent"])
   Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const {createRoot}=await import("react-dom/client");
 const server=await createServer({cacheDir:".homecloud-local/catalog-dom-vite-cache",server:{middlewareMode:true,ws:false},appType:"custom"});
 const requests=[];let root;
 const makeAdapter=()=>({list:(request,signal)=>new Promise((resolve,reject)=>requests.push({request,signal,resolve,reject}))});
 const adapter=makeAdapter(),nextScope=makeAdapter();
 const button=name=>{const b=[...document.querySelectorAll("button")].find(x=>x.textContent===name);assert.ok(b,name);return b;};
 const submit=async()=>await act(async()=>document.querySelector("form").dispatchEvent(new Event("submit",{bubbles:true,cancelable:true})));
 const click=async name=>{assert.equal(button(name).disabled,false);await act(async()=>button(name).click());};
 const answer=async(index,result)=>await act(async()=>requests[index].resolve(result));
 const edit=async value=>await act(async()=>{const input=document.querySelector("input");Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(input,value);input.dispatchEvent(new InputEvent("input",{bubbles:true}));});
 const rows=()=>document.querySelectorAll("tbody tr").length;
 const notice=pattern=>assert.match(document.body.textContent,pattern);
 try{
  const {HomeCloudCatalogCandidate}=await server.ssrLoadModule("/src/features/homecloud/HomeCloudCatalogPreview.tsx");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(HomeCloudCatalogCandidate,{adapter})));
  assert.equal(requests.length,0,"no automatic catalogue request");assert.equal(rows(),0);
  await submit();assert.deepEqual(requests[0].request,first);notice(/Chargement/);assert.equal(rows(),0);
  await answer(0,page());assert.equal(rows(),64);notice(/1–64 \/ 130 résultat/);assert.equal(button("Précédent").disabled,true);notice(/0 octets/);notice(/Inconnue/);
  button("Suivant").focus();await click("Suivant");assert.deepEqual(requests[1].request,{...first,offset:64,expectedRevision:9});assert.equal(rows(),0);notice(/Chargement/);
  await answer(1,page(64));assert.equal(rows(),64);notice(/65–128 \/ 130/);assert.equal(document.activeElement,document.querySelector("h2"),"focus returns to catalogue heading after pagination");
  await click("Suivant");await answer(2,page(128));assert.equal(rows(),2);notice(/129–130 \/ 130/);assert.equal(button("Suivant").disabled,true);
  await click("Précédent");assert.equal(requests[3].request.offset,64);await answer(3,page(64,130,64,10));notice(/Catalogue modifié/);assert.equal(rows(),0);
  await submit();await submit();assert.equal(requests[4].signal.aborted,true);
  await answer(5,page(0,0));notice(/Aucun résultat/);await answer(4,page());assert.equal(rows(),0);notice(/Aucun résultat/);
  for(const kind of ["offline","refused","unavailable","stale"]){await submit();await answer(requests.length-1,{kind});assert.equal(rows(),0);assert.equal(document.querySelector("nav"),null);}
  await submit();await act(async()=>requests.at(-1).reject(new Error("synthetic refusal")));notice(/Catalogue indisponible/);assert.equal(rows(),0);
  await submit();await answer(requests.length-1,page());await click("Suivant");const oldPage=requests.length-1;await answer(oldPage,page(64,129));notice(/Catalogue indisponible/);assert.equal(rows(),0);
  await edit("fixture-000");await submit();const pendingOtherQuery=requests.length-1;
  await edit("FiXtUrE-001");await submit();assert.equal(requests.at(-1).request.query,"fixture-001");assert.equal(requests[pendingOtherQuery].signal.aborted,true);
  await answer(requests.length-1,{kind:"page",items:[item(1)],offset:0,total:1,limit:64,revision:9});notice(/fixture-001.txt/);
  await answer(pendingOtherQuery,{kind:"page",items:[item(0)],offset:0,total:1,limit:64,revision:9});notice(/fixture-001.txt/);assert.doesNotMatch(document.body.textContent,/fixture-000.txt/);
  await edit("/");assert.equal(rows(),0);const requestCount=requests.length;await submit();notice(/Recherche refusée/);assert.equal(requests.length,requestCount);
  await edit("");await submit();const old=requests.length-1;
  await act(async()=>root.render(React.createElement(HomeCloudCatalogCandidate,{adapter:nextScope})));
  assert.equal(requests[old].signal.aborted,true);await answer(old,page());assert.equal(rows(),0);notice(/Saisissez un terme/);
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
