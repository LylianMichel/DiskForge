import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

function luminance(hex){
  return [1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255).map(v=>v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4).reduce((s,c,i)=>s+c*[0.2126,0.7152,0.0722][i],0);
}
function ratio(a,b){const x=luminance(a),y=luminance(b);return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);}
test("Forge V2 : fonds clairs plus doux, tokens synchronisés et contrastes préservés",()=>{
  const read=path=>readFileSync(new URL("../../"+path,import.meta.url),"utf8");
  const appearance=read("src/stitch/appearance.ts");
  const tailwind=read("tailwind.config.cjs");
  const tokens=Object.fromEntries([...tailwind.matchAll(/'([^']+)':\s*'(#[0-9A-Fa-f]{6})'/g)].map(([,name,value])=>[name,value]));
  const fields={background:"surface",lowest:"surface-container-lowest",sidebar:"surface-container-low",card:"surface-container",elevated:"surface-container-high",highest:"surface-container-highest",text:"on-surface",muted:"on-surface-variant"};
  const expected={light:["#E9E4DA","#F2EEE6","#E5DFD5","#EFEAE1","#E2DACF","#DDD4C8","#24211F","#514C45"],dark:["#0C0E12","#090B0E","#101318","#15191F","#1C2129","#292F38","#F1F5F9","#A0AAB8"]};
  for(const [theme,palette] of Object.entries(expected)){
    const source=appearance.match(new RegExp(theme.toUpperCase()+"_SURFACES=Object\\.freeze\\(\\{([\\s\\S]*?)\\}\\)"));
    assert.ok(source,theme);
    const values=Object.fromEntries([...source[1].matchAll(/(\w+):"(#[0-9A-Fa-f]{6})"/g)].map(([,name,value])=>[name,value]));
    assert.deepEqual(Object.keys(values),Object.keys(fields));
    assert.deepEqual(Object.values(values),palette);
    for(const [field,token] of Object.entries(fields))assert.equal(tokens[theme+"-"+token],values[field]);
  }
  assert.equal(tokens["light-secondary-container"],"#E2DACF");
  assert.equal(tokens["light-outline"],"#7D7367");
  const accents=[...appearance.matchAll(/\blight:"(#[0-9A-Fa-f]{6})"/g)].map(([,hex])=>hex);
  assert.equal(accents.length,5);
  const foregrounds=[...accents,...["on-surface","on-surface-variant","success","warning","danger","info","error"].map(name=>tokens["light-"+name])];
  for(const background of expected.light.slice(0,6)){
    for(const foreground of foregrounds)assert.ok(ratio(foreground,background)>=4.5,[foreground,background].join(" "));
    assert.ok(ratio(tokens["light-outline"],background)>=3,background);
  }
  assert.ok(appearance.includes('"light-on-primary":"#FCF9F3"'));
  assert.ok(appearance.includes('"dark-on-primary":"#0C0E12"'));
});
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
