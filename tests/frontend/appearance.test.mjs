import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

function luminance(hex){
  return [1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255).map(v=>v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4).reduce((s,c,i)=>s+c*[0.2126,0.7152,0.0722][i],0);
}
function ratio(a,b){const x=luminance(a),y=luminance(b);return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);}
test("Forge V2 : accents allowlistés, contrastes 4,5:1 et apparence seule sans IPC",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/homecloud"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, calls=[];
  const api=new Proxy({listVolumes:async()=>{calls.push("volumes");return [];}},{get(t,key){return key in t?t[key]:undefined;}});
  const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{await act(async()=>button(text).click());};
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const {ACCENTS,LIGHT_SURFACES,DARK_SURFACES,safeAccent}=await server.ssrLoadModule("/src/stitch/appearance.ts");
    for(const p of Object.values(ACCENTS)){
      for(const field of ["background","sidebar","card","elevated","highest"]){
        assert.ok(ratio(p.light,LIGHT_SURFACES[field])>=4.5,[p.label,"light",field,ratio(p.light,LIGHT_SURFACES[field])].join(" "));
        assert.ok(ratio(p.dark,DARK_SURFACES[field])>=4.5,[p.label,"dark",field,ratio(p.dark,DARK_SURFACES[field])].join(" "));
      }
      assert.ok(ratio(p.light,"#FCF9F3")>=4.5,p.label);
      assert.ok(ratio(p.dark,"#0C0E12")>=4.5,p.label);
      assert.ok(ratio(p.lightOnContainer,p.lightContainer)>=4.5,p.label);
      assert.ok(ratio(p.darkOnContainer,p.darkContainer)>=4.5,p.label);
      assert.ok(ratio(p.lightHover,"#FCF9F3")>=4.5,p.label);
      assert.ok(ratio(p.darkHover,"#0C0E12")>=4.5,p.label);
    }
    assert.ok(ratio(LIGHT_SURFACES.muted,LIGHT_SURFACES.highest)>=4.5);
    assert.ok(ratio(DARK_SURFACES.muted,DARK_SURFACES.highest)>=4.5);
    assert.equal(safeAccent("__proto__"),"forge");
    assert.equal(safeAccent("url(https://example.com)"),"forge");
    localStorage.setItem("diskforge-accent","__proto__");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(document.documentElement.dataset.accent,"forge");
    assert.equal(document.documentElement.classList.contains("dark"),true);
    assert.deepEqual(calls,[]);
    const details=document.querySelector(".appearance-panel");
    assert.ok(details);
    details.open=true;
    await click("Clair doux");
    assert.equal(document.documentElement.classList.contains("dark"),false);
    assert.equal(localStorage.getItem("diskforge-theme"),"light");
    await click("Saphir");
    assert.equal(document.documentElement.dataset.accent,"blue");
    assert.equal(localStorage.getItem("diskforge-accent"),"blue");
    assert.equal(button("Saphir").getAttribute("aria-pressed"),"true");
    assert.equal(button("Cuivre Forge").getAttribute("aria-pressed"),"false");
    assert.equal(document.documentElement.style.getPropertyValue("--forge-accent"),"32 85 160");
    await act(async()=>root.unmount());root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(document.documentElement.dataset.accent,"blue");
    assert.equal(document.documentElement.classList.contains("dark"),false);
    await click("Rétablir Forge");
    assert.equal(document.documentElement.dataset.accent,"forge");
    assert.equal(document.documentElement.classList.contains("dark"),true);
    assert.deepEqual(calls,[]);
    assert.match(document.querySelector("main [role=status]").textContent,/Indisponible/);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
