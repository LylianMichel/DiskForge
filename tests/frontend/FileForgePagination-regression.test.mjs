import assert from "node:assert/strict";
import {test} from "node:test";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
import {JSDOM} from "jsdom";
import {createServer} from "vite";

test("catalogue enforces exact slice length and offset",async()=>{
  const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost/"});
  for(const key of ["window","document","HTMLElement","location","localStorage","MouseEvent","Event"])
    Object.defineProperty(globalThis,key,{value:dom.window[key],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false,hmr:false,watch:null},appType:"custom",optimizeDeps:{noDiscovery:true}});
  const root=createRoot(document.getElementById("root"));
  try {
    const {FileForgePagination}=await server.ssrLoadModule("/src/stitch/FileForgePagination.tsx");
    const render=props=>act(async()=>root.render(React.createElement(FileForgePagination,props)));
    const button=text=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes(text));
    const click=async text=>{assert.equal(button(text)?.disabled,false,text);await act(async()=>button(text).click());};
    const {fixtureCatalog,FIXTURE_ROOT}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    const {items}=await fixtureCatalog().list({root_id:FIXTURE_ROOT,parent:null,offset:0,limit:50});
    assert.equal(items.length,50);
    for (const [total,count,offset,invalid] of [[51,50,50,false],[51,50,50,true],[0,0,0,false],[50,49,0,true],[1,2,0,true],[1,1,1,true]]) {
      const catalog={list:async req=>({
        offset:offset===1?1:req.offset,total,
        items:items.slice(0,req.offset===50?(invalid?0:1):count),
      })};
      await render({catalog,rootId:FIXTURE_ROOT,mode:"fixture"});
      if(offset===50)await click("Suivant");
      assert.equal(document.body.textContent.includes("Dossier inaccessible"),invalid,JSON.stringify({total,count,offset,invalid}));
    }
  } finally {
    await act(async()=>root.unmount());
    await server.close();
    dom.window.close();
  }
});
