import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("DFU-040 : personnalisation native persistante, favoris bornés et observations datées",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,calls=[],cacheLoads=0;
  const data={label:"QA dossiers",path:"X:\\Fixture\\Dossiers",file_count:1,logical_bytes:600};
  const scanReport=(id=9)=>({scan_id:id,root:"X:\\Fixture",status:"completed",complete:true,entry_count:2,file_count:1,logical_bytes:600,allocated_bytes:null,issue_count:0,entries:[],issues:[],scanned_at:id===9?1700000000:id===10?1500000000:null,cached:id!==9,visualization:{folders:[data],types:[{label:"TXT",path:null,file_count:1,logical_bytes:600}]}});
  const api={
    listVolumes:async()=>{calls.push("volumes");return [{id:"qa",name:"QA uniquement",root:"X:\\",filesystem:"NTFS",kind:null,total_bytes:1000,free_bytes:250,removable:false}];},
    chooseAndStart:async()=>{calls.push("choose");return {scan_id:9,root:"X:\\Fixture"};},
    snapshot:async(id)=>{calls.push(id===9?"snapshot":"snapshot-cache");return scanReport(id);},
    loadCache:async()=>{calls.push("load-cache");return scanReport(10+cacheLoads++);},
    clearCache:async()=>{calls.push("unexpected clear");throw Error("reset must not clear data");},
    chooseTransfer:async()=>{calls.push("unexpected transfer");throw Error("navigation must not launch operation");}
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(b=>b.textContent===text||b.getAttribute("aria-label")===text);assert.ok(el,text);return el;};
  const checkbox=text=>{const label=[...document.querySelectorAll("label")].find(l=>l.textContent.trim()===text);assert.ok(label,text);return label.querySelector("input");};
  const click=async(element)=>await act(async()=>element.click());
  const navigate=async route=>await act(async()=>{location.hash="#/"+route;window.dispatchEvent(new Event("hashchange"));});
  const widgets=()=>[...document.querySelectorAll("[data-dashboard-widget]")].map(e=>e.getAttribute("data-dashboard-widget"));
  const favorites=()=>[...document.querySelectorAll("[data-dashboard-favorite]")].map(e=>e.getAttribute("data-dashboard-favorite"));
  try{
    const model=await server.ssrLoadModule("/src/stitch/dashboardPreferences.ts");
    const defaults=model.defaultDashboardPreferences();
    assert.equal(model.checkedDashboardPreferences({...defaults,favorites:["homecloud"]}),null,"future routes never become favorites");
    assert.equal(model.checkedDashboardPreferences({...defaults,order:[...defaults.order.slice(1),defaults.order[1]]}),null,"duplicate widget rejected");
    assert.equal(model.checkedDashboardPreferences({...defaults,hidden:["not-a-widget"]}),null);
    assert.equal(model.checkedDashboardPreferences({...defaults,hidden:Array(1)}),null);
    assert.equal(model.checkedDashboardPreferences({...defaults,version:2}),null);
    assert.equal(model.checkedDashboardPreferences({...defaults,token:"invalid"}),null);
    localStorage.setItem(model.DASHBOARD_PREFS_KEY,JSON.stringify({...defaults,favorites:["homecloud"]}));
    localStorage.setItem("diskforge-theme","dark");
    localStorage.setItem("unrelated-fixture","preserved");
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.deepEqual(calls,["volumes"]);
    assert.deepEqual(widgets(),defaults.order);
    assert.deepEqual(favorites(),defaults.favorites);
    const volume=document.querySelector('[aria-label="Volumes observés sur le tableau de bord"]');
    const volumeTime=volume.querySelector("time").dateTime;
    assert.ok(Number.isFinite(Date.parse(volumeTime)));
    assert.match(volume.textContent,/250 o libres/);
    const map=()=>document.querySelector('[aria-label="Cartographie synthétique"]');
    assert.match(map().textContent,/Non mesuré/);
    assert.equal(map().querySelector("time"),null);
    await click(button("Choisir un dossier"));
    assert.deepEqual(calls,["volumes","choose","snapshot"]);
    assert.equal(map().querySelector("time").dateTime,new Date(1700000000*1000).toISOString());
    assert.match(map().textContent,/QA dossiers/);
    await click([...document.querySelectorAll("summary")].find(e=>e.textContent.includes("Personnaliser le tableau de bord")));
    await click(checkbox("Afficher : Cartographie proportionnelle"));
    assert.equal(map(),null);
    assert.ok(!widgets().includes("treemap"));
    await click(button("Descendre Synthèse des capacités"));
    assert.deepEqual(widgets().slice(0,2),["volumes","capacity"]);
    const up=button("Remonter Synthèse des capacités");
    up.focus();
    await click(up);
    assert.equal(widgets()[0],"capacity");
    assert.equal(document.activeElement.getAttribute("aria-label"),"Descendre Synthèse des capacités");
    await click(checkbox("Favori : Disques"));
    await click(checkbox("Favori : Bibliothèques de jeux"));
    assert.deepEqual(favorites(),["treemap","explorateur","transfert","rapports","jeux"]);
    assert.equal(document.querySelector('[data-dashboard-favorite="homecloud"]'),null);
    const stored=JSON.parse(localStorage.getItem(model.DASHBOARD_PREFS_KEY));
    assert.deepEqual(stored.hidden,["treemap"]);
    assert.deepEqual(stored.favorites,favorites());
    assert.deepEqual(Object.keys(stored).sort(),["favorites","hidden","order","version"]);
    assert.deepEqual(calls,["volumes","choose","snapshot"],"settings use no new IPC");
    // Invalid context and modifiers must not navigate.
    await act(async()=>document.body.dispatchEvent(new KeyboardEvent("keydown",{key:"1",bubbles:true})));
    assert.equal(location.hash,"#/dashboard");
    const nav=document.querySelector('nav[aria-label="Favoris du tableau de bord"]');
    await act(async()=>nav.dispatchEvent(new KeyboardEvent("keydown",{key:"1",ctrlKey:true,bubbles:true})));
    assert.equal(location.hash,"#/dashboard");
    nav.focus();
    assert.equal(document.activeElement,nav);
    await act(async()=>{nav.dispatchEvent(new KeyboardEvent("keydown",{key:"1",bubbles:true}));window.dispatchEvent(new Event("hashchange"));});
    assert.equal(location.hash,"#/treemap");
    await navigate("dashboard");
    assert.equal(map(),null,"preferences survive navigation");
    assert.deepEqual(favorites(),stored.favorites);
    assert.equal(document.querySelector('[aria-label="Volumes observés sur le tableau de bord"] time').dateTime,volumeTime,"receipt date is not recreated by re-render");
    await click(button("Mode clair"));
    assert.equal(document.documentElement.classList.contains("dark"),false);
    assert.equal(localStorage.getItem("diskforge-theme"),"light");
    // Reset only presentation settings and prove earlier report is restored to view.
    await click([...document.querySelectorAll("summary")].find(e=>e.textContent.includes("Personnaliser le tableau de bord")));
    await click(button("Réinitialiser la disposition et les favoris"));
    assert.deepEqual(widgets(),defaults.order);
    assert.deepEqual(favorites(),defaults.favorites);
    assert.equal(localStorage.getItem(model.DASHBOARD_PREFS_KEY),null);
    assert.equal(localStorage.getItem("unrelated-fixture"),"preserved");
    assert.equal(localStorage.getItem("diskforge-theme"),"light");
    assert.match(map().textContent,/QA dossiers/);
    assert.deepEqual(calls,["volumes","choose","snapshot"]);
    // Cached data keeps its actual old timestamp; a receipt date never
    // masquerades as a fresh disk scan.
    await click(button("Charger le cache"));
    assert.deepEqual(calls,["volumes","choose","snapshot","load-cache","snapshot-cache"]);
    assert.equal(map().querySelector("time").dateTime,new Date(1500000000*1000).toISOString());
    assert.match(map().textContent,/rapport en cache \(non actualisé\)/);
    await click(button("Charger le cache"));
    assert.deepEqual(calls,["volumes","choose","snapshot","load-cache","snapshot-cache","load-cache","snapshot-cache"]);
    assert.match(map().textContent,/Cache non actualisé reçu \(date du scan inconnue\)/);
    assert.ok(Number.isFinite(Date.parse(map().querySelector("time").dateTime)));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
