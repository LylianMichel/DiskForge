import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act,useState} from "react";
import {createRoot} from "react-dom/client";

test("FileForge #120 : menu fictif monté, navigation, refus et fermeture sans effet automatique",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost"});
  for(const name of ["window","document","HTMLElement","HTMLButtonElement","Node","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  const root=createRoot(document.getElementById("root"));
  const base="/tests/fixtures/ultimate/s13-s14-conception/P11-030-120/";
  const selected=[];
  let dismissals=0, policy, ContextMenu;
  const fixture={entry:{root_id:"fixture",id:"a"},kind:"file",origin:"fixture",revision:1,currentRevision:1};
  function App(){
    const [opened,setOpen]=useState(false);
    const [origin,setOrigin]=useState("fixture");
    const trigger=React.useRef(null);
    return React.createElement(React.Fragment,null,
      React.createElement("button",{id:"trigger",ref:trigger,onClick:()=>setOpen(true)},"Actions"),
      React.createElement("button",{id:"outside",onClick:()=>setOrigin("cached")},"Autre contrôle"),
      opened&&React.createElement(ContextMenu,{actions:policy({...fixture,origin}),returnFocus:trigger.current,
        onSelect:id=>selected.push(id),onDismiss:()=>{dismissals++;setOpen(false);}}));
  }
  const get=id=>document.getElementById(id);
  const menu=()=>document.querySelector('[role="menu"]');
  const buttons=()=>Array.from(menu().querySelectorAll('[role="menuitem"]'));
  const key=async key=>act(async()=>document.activeElement.dispatchEvent(new KeyboardEvent("keydown",{key,bubbles:true,cancelable:true})));
  const click=async node=>act(async()=>node.click());
  const open=async()=>{get("trigger").focus();await click(get("trigger"));assert.ok(menu());};
  try{
    ({menuActions:policy}=await server.ssrLoadModule(base+"menuPolicy.ts"));
    ({FixtureContextMenu:ContextMenu}=await server.ssrLoadModule(base+"FixtureContextMenu.tsx"));
    await act(async()=>root.render(React.createElement(App)));
    await open();
    assert.deepEqual(selected,[]);
    const actions=buttons();
    assert.equal(actions.length,7);
    assert.equal(document.activeElement,actions[0]);
    assert.deepEqual(actions.filter(x=>!x.disabled).map(x=>x.textContent),["Afficher les informations","Aperçu"]);
    await key("ArrowUp");assert.equal(document.activeElement,actions[1]);
    await key("ArrowDown");assert.equal(document.activeElement,actions[0]);
    await key("End");assert.equal(document.activeElement,actions[1]);
    await key("Home");assert.equal(document.activeElement,actions[0]);
    await click(actions[2]);assert.deepEqual(selected,[]);assert.ok(menu());
    await key("Escape");assert.equal(menu(),null);assert.equal(document.activeElement,get("trigger"));assert.equal(dismissals,1);
    await open();
    await click(buttons()[1]);assert.deepEqual(selected,["preview"]);assert.equal(menu(),null);
    assert.equal(document.activeElement,get("trigger"));assert.equal(dismissals,2);
    await open();
    await act(async()=>get("outside").dispatchEvent(new Event("pointerdown",{bubbles:true})));
    assert.equal(menu(),null);assert.deepEqual(selected,["preview"]);assert.equal(dismissals,3);
    await click(get("outside"));
    await open();
    assert.ok(buttons().every(x=>x.disabled&&x.getAttribute("aria-disabled")==="true"));
    assert.equal(document.activeElement,menu());
    await key("ArrowDown");assert.equal(document.activeElement,menu());
    await click(buttons()[0]);assert.deepEqual(selected,["preview"]);
    await key("Escape");assert.equal(menu(),null);assert.equal(dismissals,4);
  }finally{
    await act(async()=>root.unmount());
    await server.close();dom.window.close();
  }
});
