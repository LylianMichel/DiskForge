import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Scan panel FR/EN #673 preserves fixture values, states and actions",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,actions=0;
  const report={status:"completed",complete:true,entry_count:1234,file_count:1234,logical_bytes:2500,allocated_bytes:3000,entries:[{path:"fixture.txt",kind:"file",size:2500}],issue_count:0,issues:[]};
  const state={scan:{root:"fixture-root"},report,choosing:false,cancelling:false,active:false,scanError:null,pollError:null,cacheBusy:false,duplicateBusy:false,fileForge:{busy:false},choose:()=>{actions++},cancel:()=>{actions++},retryScan:()=>{actions++}};
  const before=JSON.stringify(state);
  try{
    const {ScanPanel}=await server.ssrLoadModule("/src/stitch/NativeScreens.tsx");
    const {nativeScanLabels}=await server.ssrLoadModule("/src/stitch/nativeScanLocale.ts");
    assert.deepEqual(Object.keys(nativeScanLabels("en")),Object.keys(nativeScanLabels("fr")));
    assert.equal(nativeScanLabels("invalid"),nativeScanLabels("fr"));
    root=createRoot(document.getElementById("root"));
    const render=async(locale,s=state)=>await act(async()=>root.render(React.createElement(ScanPanel,{state:s,explorer:true,locale})));
    const body=()=>document.body.textContent;
    await render(undefined);
    assert.equal(document.querySelector("section").getAttribute("aria-label"),"Analyse native");
    assert.match(body(),/Analyse terminée/);
    assert.match(body(),/2,5 Ko/);
    const button=document.querySelector("button");
    const cards=[...document.querySelectorAll("article")];
    await render("en");
    assert.equal(document.querySelector("section").getAttribute("aria-label"),"Native analysis");
    assert.match(body(),/Analysis complete/);
    assert.match(body(),/2\.5 kB/);
    assert.match(body(),/fixture\.txt/);
    assert.equal(document.querySelector("button"),button);
    assert.deepEqual([...document.querySelectorAll("article")],cards);
    assert.equal(document.querySelector("section").lang,"en");
    assert.match(button.textContent,/Choose a folder/);
    await render("en",{...state,active:true,report:{...report,status:"running",complete:false}});
    assert.match(body(),/Partial report/);
    assert.equal(button.disabled,true);
    await render("en",{...state,scanError:"RAW-fixture-error"});
    assert.match(document.querySelector('[role="alert"]').textContent,/Native error.*RAW-fixture-error/);
    await render("en",{...state,scan:null,report:null});
    assert.match(body(),/No folder analysed in this session/);
    await render("invalid");
    assert.match(body(),/Analyse terminée/);
    assert.equal(actions,0);
    assert.equal(JSON.stringify(state),before);
    assert.equal(localStorage.length,0);
    assert.equal(location.hash,"#/dashboard");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
