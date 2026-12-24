import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("GameForge preview validates minimized data and never enables actions", async () => {
  const dom = new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>", {url:"http://localhost/"});
  for (const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"]) Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const preview={version:1,consumer:"gameforge",state:"preview_only",observed_unix_seconds:123,games:[
    {client:"steam",game_id:"steam:42",declared_size_bytes:0,location_kind:"observed_directory"},
    {client:"epic_games",game_id:"epic:fixture",declared_size_bytes:null,location_kind:"unverified_manifest_path"},
  ]};
  try {
    const {GameForgeHandoffPreview,readGameForgePreview}=await server.ssrLoadModule("/src/stitch/GameForgeHandoffPreview.tsx");
    assert.ok(readGameForgePreview(preview));
    for (const malformed of [
      {...preview,version:2}, {...preview,state:"ready"}, {...preview,games:[]}, {...preview,path:"PRIVATE"},
      {...preview,games:[{...preview.games[0],path:"PRIVATE"}]},
      {...preview,games:[{...preview.games[0],game_id:"steam:4294967296"}]},
      {...preview,games:[{...preview.games[0],declared_size_bytes:-1}]},
      {...preview,games:[{...preview.games[1],location_kind:"observed_directory"}]},
      {...preview,games:[{...preview.games[1],game_id:"epic:abc\\private"}]},
      {...preview,games:[preview.games[0],preview.games[0]]},
    ]) assert.equal(readGameForgePreview(malformed),null);
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(GameForgeHandoffPreview,{preview})));
    assert.ok(document.body.textContent.includes("0 octets déclarés"));
    assert.ok(document.body.textContent.includes("Taille inconnue"));
    assert.ok(document.body.textContent.includes("option désactivée"));
    assert.equal(document.querySelector("button").disabled,true);
    assert.equal(document.querySelectorAll("a").length,0);
    await act(async()=>root.render(React.createElement(GameForgeHandoffPreview,{preview:{...preview,path:"PRIVATE"}})));
    assert.ok(document.querySelector('[role="alert"]'));
    assert.ok(!document.body.textContent.includes("PRIVATE"));
    assert.equal(document.querySelector("button").disabled,true);
  } finally { if(root) await act(async()=>root.unmount()); await server.close(); dom.window.close(); }
});

test("GameForge local sur la bibliothèque native : opt-in, JSON minimisé, refus et renouvellement", async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/jeux"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, mode="fresh", calls=0;
  const game={id:"steam:42",client:"steam",title:"PRIVATE TITLE",installation_path:"D:\\PRIVATE\\Game",size_bytes:0,provenance:"PRIVATE MANIFEST",installed:true,migration_plan:{decision:"source_unverified",explanation:"Déplacement refusé",support_url:null,steps:[]},directory_classification:{code:"installed_application",explanation:"Fixture"}};
  const api={listVolumes:async()=>[],chooseGameLibrary:async()=>{calls++;return {games:[game],clients:["steam"],diagnostics:[],source:"PRIVATE ROOT",complete:mode!=="partial",observed_unix_seconds:Math.floor(Date.now()/1000)-(mode==="stale"?600:0)};}};
  const button=text=>[...document.querySelectorAll("button")].find(el=>el.textContent.includes(text));
  const click=async text=>{const el=button(text);assert.ok(el);assert.equal(el.disabled,false);await act(async()=>el.click());};
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(button("Préparer le JSON minimal").disabled,true);
    await click("Steam : steamapps");assert.equal(calls,1);
    assert.equal(document.querySelector("#gameforge-json"),null);
    await click("Préparer le JSON minimal");assert.equal(calls,1);
    const text=document.querySelector("#gameforge-json").value;
    assert.ok(!text.includes("PRIVATE"));
    assert.deepEqual(JSON.parse(text).games,[{client:"steam",game_id:"steam:42",declared_size_bytes:0,location_kind:"observed_directory"}]);
    assert.equal(JSON.parse(text).version,1);assert.equal(button("Exporter vers GameForge").disabled,true);
    assert.equal(button("Migration assistée indisponible").disabled,true);
    assert.equal(document.querySelector('a[href^="https:"]'),null);
    mode="stale";await click("Steam : steamapps");
    assert.equal(button("Préparer le JSON minimal").disabled,true);assert.equal(document.querySelector("#gameforge-json"),null);
    mode="partial";await click("Steam : steamapps");
    assert.equal(button("Préparer le JSON minimal").disabled,true);
    mode="fresh";await click("Steam : steamapps");assert.equal(document.querySelector("#gameforge-json"),null);
    const {localGameForgePreview}=await server.ssrLoadModule("/src/stitch/GameForgeHandoffPreview.tsx");
    assert.equal(localGameForgePreview(game,123,true,423),null);
    assert.equal(localGameForgePreview({...game,client:"riot"},123,true,124),null);
    assert.equal(localGameForgePreview({...game,client:"epic_games",id:"epic:x"},123,true,124),null);
    assert.equal(localGameForgePreview({...game,id:"steam:bad"},123,true,124),null);
    assert.equal(localGameForgePreview(game,123,true,122),null);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
