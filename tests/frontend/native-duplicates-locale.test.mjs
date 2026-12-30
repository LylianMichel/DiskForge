import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("NativeDuplicates presentation #673 preserves partial fixture results and identity across locale changes",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/doublons"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  const fail=(...args)=>{calls.push(["unexpectedAction",...args]);throw new Error("Unexpected native action in fixture");};
  const paths=["Q:\\fixture\\copie.txt","Q:\\fixture\\copie-2.txt"];
  const group={group_index:0,path_count:2,size:1250,sha256:"a".repeat(64),decision:null};
  const report={root:"Q:\\fixture",scan_id:7,status:"completed",complete:false,cached:true};
  const duplicate={job_id:19,scan_id:7,status:"completed",complete:false,group_count:1,candidate_count:3,hashed_count:2,issue_count:1,issues:["RAW-fixture-issue"]};
  const fixtureBefore=JSON.stringify({paths,group,report,duplicate});
  const state={duplicate,report,active:false,choosing:false,duplicateBusy:false,cacheBusy:false,duplicateError:null,
    fileForge:{api:null,busy:false,choose:fail},startDuplicates:fail,cancelDuplicates:fail,retryDuplicates:fail,reviewGroup:fail,
    duplicateGroups:async(job,page)=>{calls.push(["groups",job,page]);return {job_id:job,page,total:1,page_size:10,groups:[group]};},
    duplicatePaths:async(job,index,page)=>{calls.push(["paths",job,index,page]);return {job_id:job,group_index:index,page,total:2,page_size:10,paths};}};
  try{
    const {NativeDuplicates}=await server.ssrLoadModule("/src/stitch/NativeDuplicates.tsx");
    const {nativeDuplicateLabels}=await server.ssrLoadModule("/src/stitch/nativeDuplicateLocale.ts");
    assert.deepEqual(Object.keys(nativeDuplicateLabels("fr")),Object.keys(nativeDuplicateLabels("en")));
    assert.equal(nativeDuplicateLabels("en-US"),nativeDuplicateLabels("fr"));
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(NativeDuplicates,{locale,state})));
    const main=()=>document.querySelector("section");
    const groupButton=()=>document.querySelector('button[aria-expanded]');
    const pathRows=()=>[...document.querySelectorAll("article li")];
    const verifyButton=()=>[...document.querySelectorAll("button")].find(b=>b.textContent==="Vérifier les doublons");
    await render(undefined);
    assert.deepEqual(calls,[["groups",19,0]]);
    assert.equal(main().getAttribute("aria-label"),"Doublons natifs");
    assert.match(main().textContent,/Vérification partielle/);
    assert.match(main().textContent,/1,25 Ko par fichier/);
    assert.match(groupButton().textContent,/Groupe 1 • 2 fichiers/);
    assert.ok(verifyButton().disabled);
    const trigger=groupButton();
    const card=trigger.closest("article");
    await act(async()=>trigger.click());
    assert.deepEqual(calls,[["groups",19,0],["paths",19,0,0]]);
    assert.equal(trigger.getAttribute("aria-expanded"),"true");
    const rows=pathRows();assert.deepEqual(rows.map(r=>r.textContent),paths);
    assert.equal(card.querySelector("fieldset"),null);
    const noActionCalls=calls.length;
    await render("en");
    assert.equal(main().getAttribute("aria-label"),"Native duplicates");
    assert.match(main().textContent,/Partial verification/);
    assert.match(main().textContent,/1.25 kB per file/);
    assert.match(main().textContent,/Detected groups/);
    assert.match(main().textContent,/RAW-fixture-issue/);
    assert.ok(main().textContent.includes(group.sha256));
    assert.equal(groupButton(),trigger);
    assert.equal(trigger.closest("article"),card);
    assert.equal(trigger.getAttribute("aria-expanded"),"true");
    assert.match(trigger.textContent,/Group 1 • 2 files/);
    assert.deepEqual(pathRows(),rows);
    assert.deepEqual(pathRows().map(r=>r.textContent),paths);
    assert.equal(card.querySelector("fieldset"),null);
    assert.equal(card.querySelector('input[type="radio"]'),null);
    assert.ok(verifyButton().disabled);
    assert.deepEqual([...document.querySelectorAll('[aria-label="Pagination"] button')].map(b=>b.textContent),["Previous","Next","Previous","Next"]);
    assert.equal(calls.length,noActionCalls);
    await render("en-US");
    assert.match(trigger.textContent,/Groupe 1 • 2 fichiers/);
    assert.equal(calls.length,noActionCalls);
    assert.equal(JSON.stringify({paths,group,report,duplicate}),fixtureBefore);
    assert.equal(location.hash,"#/doublons");
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.length,0);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
