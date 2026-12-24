import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Storage Suite V2 : mesures natives existantes, navigation et grille sans accès supplémentaire",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root, calls=[];
  const one={label:"QA dossiers",path:"X:\\Fixture\\Dossiers",file_count:1,logical_bytes:600};
  const api={
    listVolumes:async()=>{calls.push("volumes");return [{id:"qa",name:"QA uniquement",root:"X:\\",filesystem:"NTFS",kind:null,total_bytes:1000,free_bytes:250,removable:false}];},
    chooseAndStart:async()=>{calls.push("choose");return {scan_id:9,root:"X:\\Fixture"};},
    snapshot:async()=>{calls.push("snapshot");return {scan_id:9,root:"X:\\Fixture",status:"completed",complete:true,entry_count:2,file_count:1,logical_bytes:600,allocated_bytes:null,issue_count:0,entries:[],issues:[],visualization:{folders:[one],types:[{label:"TXT",path:null,file_count:1,logical_bytes:600}]}};},
    files:async(id,sort,page)=>{calls.push("files");return {scan_id:id,total:0,page,page_size:100,files:[]};},
    chooseGameLibrary:async()=>{calls.push("manifest");return {games:[{id:"fixture",title:"Jeu QA",client:"steam",installation_path:"X:\\Fixture\\Game",size_bytes:123,installed:true,provenance:"Fixture injectée",directory_classification:{code:"installed_application",explanation:"Observation de fixture"},migration_plan:{decision:"official_client_guide",explanation:"Guide de fixture",support_url:"https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327",steps:["Étape fixture"]}}],clients:["steam"],diagnostics:[],source:"test",complete:true};}
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{await act(async()=>button(text).click());};
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.deepEqual(calls,["volumes"]);
    assert.ok(document.querySelector('[aria-label="Volumes observés sur le tableau de bord"]').textContent.includes("250 o libres"));
    assert.ok(document.querySelector('[aria-label="Cartographie synthétique"]').textContent.includes("Lancez une analyse explicite"));
    assert.ok(!document.body.textContent.includes("Cyberpunk"));
    await click("Choisir un dossier");
    assert.deepEqual(calls,["volumes","choose","snapshot"]);
    assert.match(document.querySelector('[aria-label="Cartographie synthétique"]').textContent,/QA dossiers/);
    assert.match(document.querySelector('[aria-label="Répartition des types observés"]').textContent,/TXT/);
    assert.match(document.querySelector('[aria-label="Groupes de dossiers volumineux"]').textContent,/600 o/);
    assert.match(document.querySelector('[aria-label="Opérations de stockage observées"]').textContent,/Aucun transfert observé/);
    await click("Mode clair");
    assert.deepEqual(calls,["volumes","choose","snapshot"]);
    await navigate("explorateur");
    assert.match(document.querySelector('[aria-label="Bibliothèque de types observés"]').textContent,/TXT/);
    const filter=document.querySelector('[aria-label="Filtrer les types observés"]');
    assert.ok(filter);
    assert.deepEqual(calls,["volumes","choose","snapshot","files"]);
    await navigate("jeux");
    assert.deepEqual(calls,["volumes","choose","snapshot","files"]);
    await click("Steam : steamapps");
    assert.deepEqual(calls,["volumes","choose","snapshot","files","manifest"]);
    assert.ok(document.querySelector('tr[data-game-id="fixture"]'));
    await click("Grille");
    assert.ok(document.querySelector('article[data-game-id="fixture"]'));
    assert.equal(document.querySelector('tr[data-game-id="fixture"]'),null);
    assert.ok(button("Migration assistée indisponible").disabled);
    assert.equal([...document.querySelectorAll("button")].some(b=>b.textContent.includes("Lancer via Steam")),false);
    await click("Tableau");
    assert.ok(document.querySelector('tr[data-game-id="fixture"]'));
    assert.deepEqual(calls,["volumes","choose","snapshot","files","manifest"]);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
