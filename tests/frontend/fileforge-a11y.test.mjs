import assert from "node:assert/strict";
import {test} from "node:test";
import {readFile} from "node:fs/promises";
import postcss from "postcss";
import tailwindcss from "tailwindcss";

const rgb=value=>{
  const match=/^rgb\((\d+) (\d+) (\d+)(?:\s*\/.*)?\)$/.exec(value);
  assert.ok(match,`Expected a compiled Tailwind RGB color, got ${value}`);
  return match.slice(1).map(Number);
};
const luminance=color=>color.map(n=>n/255).map(n=>n<=0.04045?n/12.92:((n+0.055)/1.055)**2.4)
  .reduce((sum,n,i)=>sum+n*[0.2126,0.7152,0.0722][i],0);
const ratio=(a,b)=>{
  const [hi,lo]=[luminance(a),luminance(b)].sort((x,y)=>y-x);
  return (hi+0.05)/(lo+0.05);
};


test("FileForge : contraste compilé des filtres, options et bordures",async()=>{
  const {root}=await postcss([tailwindcss]).process(await readFile("src/App.css","utf8"),{from:"src/App.css"});
  const decl=(selector,property)=>{
    let value;
    root.walkRules(rule=>{if(rule.selectors.includes(selector))rule.walkDecls(property,d=>{value=d.value;});});
    assert.ok(value,selector+": "+property);return value;
  };
  for(const [prefix,mode,panel] of [["","light",[248,245,239]],[":root.dark ","dark",[21,25,31]]]){
    for(const control of [".fileforge-select",".fileforge-search"]){
      const selector=prefix+control,background=rgb(decl(selector,"background-color")),foreground=rgb(decl(selector,"color")),border=rgb(decl(selector,"border-color"));
      assert.ok(ratio(background,foreground)>=4.5,mode+" text contrast");
      assert.ok(ratio(background,border)>=3,mode+" internal border contrast");
      assert.ok(ratio(panel,border)>=3,mode+" external border contrast");
      assert.equal(decl(selector,"color-scheme"),mode);
      if(control===".fileforge-select"){
        assert.deepEqual(rgb(decl(selector+" option","background-color")),background);
        assert.deepEqual(rgb(decl(selector+" option","color")),foreground);
      }else{
        assert.ok(ratio(background,rgb(decl(selector+"::placeholder","color")))>=4.5,mode+" placeholder contrast");
      }
    }
  }
});

import { createServer } from "vite";
import { JSDOM } from "jsdom";
import React,{ act } from "react";
import { createRoot } from "react-dom/client";

test("FileForge : filtres accessibles et focus après fermeture d'onglet actif ou inactif",async()=>{
 const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/"});
 for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root;
 const calls=[];
 const items=[{entry_ref:{id:"file",root_id:"scope"},display_path:"fixture.txt",kind:"file",size_bytes:8,modified_unix_seconds:null}];
 const catalog={list:async req=>{calls.push(req);return {offset:req.offset,total:items.length,items};},inspect:async()=>null,breadcrumb:async()=>[{entry_ref:null,label:"Racine"}]};
 try{
  const {FileForgeWorkspace}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(FileForgeWorkspace,{api:catalog,selection:{root_id:"scope",initial_parent:null},copyIntentAvailable:true})));
  const search=document.querySelector("label input[type=search]");
  assert.ok(search.classList.contains("fileforge-search"));
  for (const select of document.querySelectorAll("label select")){
    assert.ok(select.classList.contains("fileforge-select"));
    assert.ok(!select.classList.contains("bg-transparent"));
    select.focus();assert.equal(document.activeElement,select);
  }
  const add=()=>[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Nouvel onglet"));
  const close=async(id)=>{
    const button=document.querySelector('button[aria-label="Fermer l’onglet '+id+'"]');
    assert.ok(button);button.focus();await act(async()=>button.click());assert.equal(button.isConnected,false);
  };
  const tab=id=>document.querySelector('[data-fileforge-tab="'+id+'"]');
  await act(async()=>add().click());await act(async()=>add().click());
  assert.equal(tab(3).getAttribute("aria-pressed"),"true");
  const double=[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Double panneau"));
  await act(async()=>double.click());
  const left=document.querySelector('[aria-label="Panneau gauche FileForge"]');
  const right=document.querySelector('[aria-label="Panneau droit FileForge"]');
  const source=left.querySelector('div:not([hidden]) > section[aria-label="FileForge navigation"] button[data-copy-intent-source]');
  assert.ok(source);
  await act(async()=>source.click());
  const destination=[...right.querySelectorAll("button")].find(b=>b.textContent.includes("Marquer ce panneau comme destination"));
  assert.ok(destination);
  destination.focus();
  const escape=new dom.window.KeyboardEvent("keydown",{key:"Escape",bubbles:true,cancelable:true});
  await act(async()=>destination.dispatchEvent(escape));
  assert.equal(escape.defaultPrevented,true);
  assert.equal(destination.isConnected,false);
  assert.equal(document.activeElement,source);
  assert.doesNotMatch(document.querySelector('[aria-label="Intention de copie FileForge"]').textContent,/Intention marquée|Choisissez l’autre panneau/);
  await act(async()=>source.click());
  const newDestination=[...right.querySelectorAll("button")].find(b=>b.textContent.includes("Marquer ce panneau comme destination"));
  await act(async()=>newDestination.click());
  assert.equal(document.activeElement.textContent,"Aller à la copie native");
  await close(2);
  assert.doesNotMatch(document.querySelector('[aria-label="Intention de copie FileForge"]').textContent,/Intention marquée/);
  assert.equal(document.activeElement,tab(3));assert.equal(tab(3).getAttribute("aria-pressed"),"true");
  await close(3);
  assert.equal(document.activeElement,tab(1));assert.equal(tab(1).getAttribute("aria-pressed"),"true");
  assert.equal(document.querySelector('button[aria-label="Fermer l’onglet 1"]'),null);
  assert.equal(calls.length,4);
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
