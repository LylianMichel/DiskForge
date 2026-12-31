import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("cache locale retains stale-report warning, states and explicit action identifiers",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><div id='root'></div></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  try{
    const {CachePanel,scanAge}=await server.ssrLoadModule("/src/stitch/NativeScreens.tsx");
    const {nativeCacheLabels}=await server.ssrLoadModule("/src/stitch/nativeCacheLocale.ts");
    assert.deepEqual(Object.keys(nativeCacheLabels("fr")),Object.keys(nativeCacheLabels("en")));
    assert.equal(nativeCacheLabels("invalid"),nativeCacheLabels("fr"));
    for(const [stamp,now,expected] of [
      [null,1000,"Unknown date"],[NaN,1000,"Unknown date"],
      [1000,999000,"Future date (check the clock)"],[1000,1000000,"Just now"],
      [1000,1060000,"1 min ago"],[1000,4600000,"1 h ago"],[1000,87400000,"1 d ago"]
    ])assert.equal(scanAge(stamp,now,"en"),expected);
    assert.equal(scanAge(1000,1060000),"Il y a 1 min");
    const report={scanned_at:1700000000,cached:true,complete:true,status:"completed"};
    const state={report,choosing:false,active:false,cacheBusy:false,duplicateBusy:false,fileForge:{busy:false},cacheMessage:"Diagnostic-é fictif",cacheError:"",cacheAction:async action=>{calls.push(action);}};
    root=createRoot(document.getElementById("root"));
    const render=async(locale,extra={})=>await act(async()=>root.render(React.createElement(CachePanel,{state:{...state,...extra},locale})));
    const buttons=()=>[...document.querySelectorAll("button")];
    const disabled=()=>buttons().map(b=>b.disabled);
    await render(undefined);
    assert.match(document.body.textContent,/Rapport issu du cache : le disque n’a pas été relu/);
    const before=buttons();
    assert.deepEqual(disabled(),[false,false,false]);
    await render("en");
    assert.ok(document.querySelector('[aria-label="Scan cache"][lang="en"]'));
    assert.match(document.body.textContent,/Cached report: the disk has not been read again/);
    assert.match(document.body.textContent,/Diagnostic-é fictif/);
    assert.match(document.body.textContent,/stored locally at your request/);
    assert.deepEqual(buttons().map(b=>b.textContent),["Save scan","Load cache","Clear cache"]);
    buttons().forEach((button,index)=>assert.equal(button,before[index]));
    assert.deepEqual(disabled(),[false,false,false]);
    assert.deepEqual(calls,[]);
    await render("en",{cacheBusy:true});
    assert.deepEqual(disabled(),[true,true,true]);
    assert.match(document.body.textContent,/Processing cache/);
    await render("en",{report:{...report,complete:false}});
    assert.deepEqual(disabled(),[true,false,false]);
    await render("en",{report:null,cacheError:"Erreur native fictive"});
    assert.deepEqual(disabled(),[true,false,false]);
    assert.match(document.body.textContent,/No timestamp available/);
    assert.match(document.querySelector('[role="alert"]').textContent,/Erreur native fictive/);
    await render("en");
    for(const button of buttons())await act(async()=>button.click());
    assert.deepEqual(calls,["save","load","clear"]);
    await render("fr");
    assert.deepEqual(disabled(),[false,false,false]);
    assert.equal(document.documentElement.lang,"fr");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
