import assert from "node:assert/strict";
import {test} from "node:test";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
import {JSDOM} from "jsdom";
import {createServer} from "vite";

test("restore rejection consumes visual confirmation",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
  for(const key of ["window","document","HTMLElement","location","localStorage","MouseEvent","Event"])
    Object.defineProperty(globalThis,key,{value:dom.window[key],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false,hmr:false,watch:null},appType:"custom",optimizeDeps:{noDiscovery:true}});
  const root=createRoot(document.getElementById("root"));
  try {
    const {NativeReports}=await server.ssrLoadModule("/src/stitch/NativeReports.tsx");
    const render=props=>act(async()=>root.render(React.createElement(NativeReports,props)));
    const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(text));
    const click=async text=>{assert.equal(button(text)?.disabled,false,text);await act(async()=>button(text).click());};
    let calls=0;
    const api={
      listReports:async()=>[{id:8,total_bytes:65,copied_bytes:65,updated_at:1700000000,status:"published",restore_candidate:true}],
      restoreReport:async()=>{calls++;throw Error("mock refusal");},
    };
    await render({api});
    await click("RPT-0008");
    const check=document.querySelector('input[type="checkbox"]');
    await act(async()=>check.click());
    await click("Vérifier et restaurer");
    assert.equal(calls,1);
    assert.equal(check.checked,false);
    assert.equal(button("Vérifier et restaurer").disabled,true);
    await act(async()=>check.click());
    assert.equal(button("Vérifier et restaurer").disabled,false);
  } finally {
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});
