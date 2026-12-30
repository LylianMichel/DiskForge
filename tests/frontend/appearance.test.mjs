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
test("Forge V3 : palette minérale, tokens synchronisés et contrastes dans les deux thèmes",()=>{
  const read=path=>readFileSync(new URL("../../"+path,import.meta.url),"utf8");
  const appearance=read("src/stitch/appearance.ts");
  const tailwind=read("tailwind.config.cjs");
  const tokens=Object.fromEntries([...tailwind.matchAll(/'([^']+)':\s*'(#[0-9A-Fa-f]{6})'/g)].map(([,name,value])=>[name,value]));
  const fields={background:"surface",lowest:"surface-container-lowest",sidebar:"surface-container-low",card:"surface-container",elevated:"surface-container-high",highest:"surface-container-highest",text:"on-surface",muted:"on-surface-variant"};
  const expected={"light":["#EAE6EE","#F3F0F5","#E4DFEA","#EEEBF1","#DED8E7","#D8D1E2","#282538","#514A63"],"dark":["#1A1927","#151420","#1E1C2C","#252335","#2C2A3D","#353249","#F3F0F7","#BFB6CD"]};
  for(const [theme,palette] of Object.entries(expected)){
    const source=appearance.match(new RegExp(theme.toUpperCase()+"_SURFACES=Object\\.freeze\\(\\{([\\s\\S]*?)\\}\\)"));
    assert.ok(source,theme);
    const values=Object.fromEntries([...source[1].matchAll(/(\w+):"(#[0-9A-Fa-f]{6})"/g)].map(([,name,value])=>[name,value]));
    assert.deepEqual(Object.keys(values),Object.keys(fields));
    assert.deepEqual(Object.values(values),palette);
    for(const [field,token] of Object.entries(fields))assert.equal(tokens[theme+"-"+token],values[field]);
  }
  assert.equal(tokens["light-secondary-container"],"#DED8E7");
  assert.equal(tokens["light-outline"],"#786D86");
  const moduleTones=["overview","disk","file","sync"];
  for(const theme of ["light","dark"]){
    const accents=[...appearance.matchAll(new RegExp("\\b"+theme+':"(#[0-9A-Fa-f]{6})"',"g"))].map(([,hex])=>hex);
    assert.equal(accents.length,5);
    const foregrounds=[...accents,...["on-surface","on-surface-variant","success","warning","danger","info","error",...moduleTones.map(t=>"module-"+t)].map(name=>tokens[theme+"-"+name])];
    for(const background of expected[theme].slice(0,6)){
      for(const foreground of foregrounds)assert.ok(ratio(foreground,background)>=4.5,[theme,foreground,background].join(" "));
      assert.ok(ratio(tokens[theme+"-outline"],background)>=3,[theme,background].join(" "));
    }
  }
  assert.ok(appearance.includes('"light-on-primary":"#F9F6FB"'));
  assert.ok(appearance.includes('"dark-on-primary":"#1A1927"'));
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
      assert.ok(ratio(p.light,"#F9F6FB")>=4.5,p.label);
      assert.ok(ratio(p.dark,"#1A1927")>=4.5,p.label);
      assert.ok(ratio(p.lightOnContainer,p.lightContainer)>=4.5,p.label);
      assert.ok(ratio(p.darkOnContainer,p.darkContainer)>=4.5,p.label);
      assert.ok(ratio(p.lightHover,"#F9F6FB")>=4.5,p.label);
      assert.ok(ratio(p.darkHover,"#1A1927")>=4.5,p.label);
    }
    assert.ok(ratio(LIGHT_SURFACES.muted,LIGHT_SURFACES.highest)>=4.5);
    assert.ok(ratio(DARK_SURFACES.muted,DARK_SURFACES.highest)>=4.5);
    assert.equal(safeAccent("__proto__"),"forge");
    assert.equal(safeAccent("url(https://example.com)"),"forge");
    localStorage.setItem("diskforge-accent","__proto__");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(document.documentElement.dataset.accent,"forge");
    assert.equal(document.documentElement.style.getPropertyValue("--forge-accent"),"203 180 245");
    assert.equal(document.documentElement.classList.contains("dark"),true);
    assert.deepEqual(calls,[]);
    const skip=document.querySelector(".app-skip-control");
    assert.ok(skip);
    assert.equal(skip.textContent,"Aller au contenu principal");
    assert.equal(document.querySelector("a[href],button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),summary,[tabindex='0']"),skip);
    const workspace=document.querySelector(".app-workspace");
    assert.equal(workspace.getAttribute("tabindex"),"-1");
    assert.equal(workspace.getAttribute("aria-label"),"Contenu principal");
    const routeBefore=location.hash;
    skip.focus();
    assert.equal(document.activeElement,skip);
    await act(async()=>skip.click());
    assert.equal(document.activeElement,workspace);
    assert.equal(location.hash,routeBefore);
    assert.deepEqual(calls,[]);
    const nav=document.getElementById("app-navigation");
    assert.ok(nav);
    for(const [section,tone] of [["Aperçu","overview"],["DiskForge","disk"],["FileForge","file"],["SyncForge","sync"]]){
      const group=nav.querySelector('[data-navigation-section="'+section+'"]');
      const icons=[...group.querySelectorAll("a svg")];
      assert.ok(icons.length,section);
      for(const icon of icons){
        assert.ok(icon.classList.contains("text-light-module-"+tone));
        assert.ok(icon.classList.contains("dark:text-dark-module-"+tone));
        assert.equal(icon.getAttribute("aria-hidden"),"true");
      }
    }
    const routeNames=[...nav.querySelectorAll("a")].map(link=>link.getAttribute("aria-label"));
    assert.equal(routeNames.length,16);
    assert.ok(routeNames.every(Boolean));
    const cloud=nav.querySelector('[data-future-route="homecloud"]');
    assert.match(cloud.title,/opérations indisponibles/);
    const toggle=document.getElementById("sidebar-toggle");
    assert.equal(toggle.getAttribute("aria-controls"),nav.id);
    await act(async()=>toggle.click());
    assert.equal(toggle.getAttribute("aria-expanded"),"false");
    skip.focus();
    await act(async()=>skip.click());
    assert.equal(document.activeElement,workspace);
    assert.equal(location.hash,routeBefore);
    assert.deepEqual(calls,[]);
    assert.deepEqual([...nav.querySelectorAll("a")].map(link=>link.getAttribute("aria-label")),routeNames);
    assert.ok([...nav.querySelectorAll("[data-sidebar-label]")].every(label=>label.hidden));
    await act(async()=>toggle.click());
    assert.equal(toggle.getAttribute("aria-expanded"),"true");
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
    assert.equal(button("Iris Forge").getAttribute("aria-pressed"),"false");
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
