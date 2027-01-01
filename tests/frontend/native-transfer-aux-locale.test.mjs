import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Native transfer auxiliary display follows FR/EN without invoking actions",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {NativeTransferCopyPanel}=await server.ssrLoadModule("/src/stitch/NativeTransfer.tsx");
    const {nativeQueueLabels,nativePauseLabels}=await server.ssrLoadModule("/src/stitch/nativeTransferAuxLocale.ts");
    assert.deepEqual(Object.keys(nativePauseLabels("fr")),Object.keys(nativePauseLabels("en")));
    assert.deepEqual(Object.keys(nativeQueueLabels("fr").text),Object.keys(nativeQueueLabels("en").text));
    assert.deepEqual(Object.keys(nativeQueueLabels("fr").phase),Object.keys(nativeQueueLabels("en").phase));
    assert.deepEqual(nativeQueueLabels("invalid"),nativeQueueLabels("fr"));
    assert.equal(nativePauseLabels("invalid"),nativePauseLabels("fr"));
    let observed=0,queueObserved=0;
    const forbidden=()=>assert.fail("Unexpected native action");
    const rows=[
      {id:1,phase:"uncertain",total_bytes:2500,copied_bytes:null},
      {id:2,phase:"waiting_for_confirmation",total_bytes:2500,copied_bytes:0}
    ];
    const queue={available:true,busy:false,active:false,view:{epoch:1,revision:1,rows},
      error:"RAW-queue-fixture",observe:()=>{queueObserved++;},pick:forbidden,dispatch:forbidden,cancel:forbidden,refresh:forbidden};
    const job={id:3,source:"Q:\\fixture\\source.txt",destination:"R:\\fixture\\target.txt",
      total_bytes:2500,copied_bytes:1250,status:"copying",phase:"paused",partial_name:null,sha256:null,error:null,updated_at:1700000000};
    const transfer={available:true,distinctAvailable:false,active:true,busy:false,cancelling:false,canCancel:false,
      directoryBusy:false,syncBusy:false,pauseAvailable:true,pauseBusy:false,job,unconfirmedAttempt:false,
      error:"",notice:"",observe:()=>{observed++;},choose:forbidden,cancel:forbidden,refresh:forbidden,requestPause:forbidden,queue};
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(NativeTransferCopyPanel,{transfer,origin:"transfer",locale})));
    const main=()=>document.querySelector("section");
    const section=(label)=>main().querySelector('[aria-label="'+label+'"]');
    await render("fr");
    let pause=section("Pause de copie native"),copyQueue=section("File native de copies");
    assert.ok(pause&&copyQueue);
    const resume=pause.querySelector("button");
    const queueButtons=[...copyQueue.querySelectorAll("button")];
    const before=JSON.stringify({rows,job});
    const counts=[observed,queueObserved];
    assert.match(pause.textContent,/2 minutes de pause cumulées maximum/);
    assert.match(copyQueue.textContent,/Aucun démarrage automatique ni réessai/);
    assert.equal(queueButtons[1].disabled,true);
    assert.ok(copyQueue.querySelector('[aria-label="Retirer la sélection #2"]'));
    await render("en");
    assert.ok(section("Native copy pause")===pause);
    assert.ok(section("Native copy queue")===copyQueue);
    assert.ok(pause.querySelector("button")===resume);
    assert.equal(resume.textContent,"Resume copy");
    assert.match(pause.textContent,/in this session only; at most 2 minutes/);
    assert.match(copyQueue.textContent,/No automatic start or retry/);
    assert.match(copyQueue.textContent,/catalogue grants no authority/);
    assert.match(copyQueue.textContent,/Result not confirmed • Unknown progress/);
    assert.match(copyQueue.textContent,/0 B \/ 2.5 kB/);
    assert.match(copyQueue.textContent,/RAW-queue-fixture/);
    assert.ok(copyQueue.querySelector('[aria-label="Remove selection #2"]'));
    assert.ok(queueButtons.every((node,i)=>node===copyQueue.querySelectorAll("button")[i]));
    assert.equal(queueButtons[1].disabled,true);
    await render("invalid");
    assert.equal(resume.textContent,"Reprendre la copie");
    assert.equal(copyQueue.getAttribute("aria-label"),"File native de copies");
    assert.deepEqual([observed,queueObserved],counts);
    assert.equal(JSON.stringify({rows,job}),before);
    for(const [phase,key] of [["pause_requested","requested"],["resume_requested","resuming"],["finalizing","finalizing"],["publishing","publishing"],["pause_expired","expired"]]){
      job.phase=phase;
      await render("en");
      assert.equal(pause.querySelector('[role="status"]').textContent,nativePauseLabels("en")[key]);
      if(phase==="publishing")assert.equal(pause.querySelector("button"),null);
    }
    transfer.pauseAvailable=false;
    queue.available=false;
    await render("en");
    assert.equal(section("Native copy pause"),null);
    assert.equal(section("Native copy queue"),null);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.length,0);
    assert.deepEqual([observed,queueObserved],counts);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
