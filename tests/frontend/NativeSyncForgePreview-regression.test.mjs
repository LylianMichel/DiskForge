import assert from "node:assert/strict";
import {test} from "node:test";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
import {JSDOM} from "jsdom";
import {createServer} from "vite";

test("SyncForge keeps a valid result on cancellation refusal in either order",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
  for(const key of ["window","document","HTMLElement","location","localStorage","MouseEvent","Event"])
    Object.defineProperty(globalThis,key,{value:dom.window[key],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false,hmr:false,watch:null},appType:"custom",optimizeDeps:{noDiscovery:true}});
  const root=createRoot(document.getElementById("root"));
  try {
    const {NativeSyncForgePreview}=await server.ssrLoadModule("/src/stitch/NativeSyncForgePreview.tsx");
    const render=props=>act(async()=>root.render(React.createElement(NativeSyncForgePreview,props)));
    const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(text));
    const click=async text=>{assert.equal(button(text)?.disabled,false,text);await act(async()=>button(text).click());};
    const report = {source_entries:0,destination_entries:0,equal:0,history_revision:null,
      source_changed:0,destination_changed:0,concurrent_change:0,source_absent:0,
      destination_absent:0,structural_conflict:0,indeterminate:0,preview:[],preview_truncated:false};
    for (const order of ["refusal-first","result-first","accepted"]) {
      let finish, ack, refuse;
      const api = {
        chooseAndInspectSyncConflicts:()=>new Promise(resolve=>{finish=resolve;}),
        cancelLocalSyncPreview:()=>new Promise((resolve,reject)=>{ack=resolve;refuse=reject;}),
      };
      await render({api,disabled:false,onBusyChange:()=>{}});
      await click("Analyser les conflits");
      await click("Annuler l’analyse");
      if(order==="result-first") await act(async()=>finish(report));
      await act(async()=>order==="accepted"?ack():refuse(Error("refused")));
      if(order!=="result-first") await act(async()=>finish(report));
      assert.equal(!!document.querySelector('[aria-label="Analyse des conflits SyncForge"]'),order!=="accepted",order);
      assert.equal(button("Analyser les conflits").disabled,false);
    }
    for(const accepted of [false,true]){
      let fail, settle, starts=0, cancels=0;
      const api={
        chooseAndInspectSyncConflicts:()=>++starts===1
          ?new Promise((_,reject)=>{fail=reject;}):Promise.resolve(null),
        cancelLocalSyncPreview:()=>new Promise((resolve,reject)=>{
          cancels++;
          settle=()=>accepted?resolve():reject(Error("mock refusal"));
        }),
      };
      await render({api,disabled:false,onBusyChange:()=>{}});
      await click("Analyser les conflits");
      const cancel=button("Annuler l’analyse");
      await act(async()=>{cancel.click();cancel.click();});
      assert.equal(cancels,1);
      await act(async()=>fail(Error("mock analysis failure")));
      await act(async()=>button("Analyser les conflits").click());
      assert.equal(starts,1,"retry started before cancellation settled");
      assert.equal(button("Analyser les conflits").disabled,true);
      await act(async()=>settle());
      assert.equal(document.body.textContent.includes("Annulation non confirmée."),!accepted);
      await click("Analyser les conflits");
      assert.equal(starts,2);
      assert.equal(document.querySelector('[aria-label="Analyse des conflits SyncForge"]'),null);
      assert.equal(document.body.textContent.includes("Annulation non confirmée."),false);
    }
  } finally {
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});
