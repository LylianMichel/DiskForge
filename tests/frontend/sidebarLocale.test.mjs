import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Sidebar and appearance labels accept explicit FR/EN without changing identities or activation",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/homecloud"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const interactions=[];
  const nativeCalls=[];
  const api=new Proxy({listVolumes:async()=>{nativeCalls.push("volumes");return [];}},{get(t,key){return key in t?t[key]:undefined;}});
  const appearance=Object.freeze({theme:"dark",accent:"forge",setTheme:theme=>interactions.push(["theme",theme]),setAccent:accent=>interactions.push(["accent",accent])});
  try{
    const {Sidebar}=await server.ssrLoadModule("/src/stitch/Sidebar.tsx");
    const {FEATURE_FLAGS,MODULES}=await server.ssrLoadModule("/src/stitch/moduleRegistry.ts");
    const flags=JSON.stringify(FEATURE_FLAGS),modules=JSON.stringify(MODULES);
    const props={native:false,layout:"grouped",page:null,futureRoute:"homecloud",expanded:true,toggleSidebar:()=>interactions.push(["sidebar"]),appearance,syncPreviewAvailable:false};
    root=createRoot(document.getElementById("root"));
    const render=async(overrides={})=>{await act(async()=>root.render(React.createElement(Sidebar,{...props,...overrides})));};
    const nav=()=>document.getElementById("app-navigation");
    const links=()=>[...nav().querySelectorAll("a")];
    const snap=()=>links().map(a=>[a.getAttribute("href"),a.getAttribute("data-future-route"),a.getAttribute("aria-current")]);
    const labels=()=>links().map(a=>a.getAttribute("aria-label"));
    const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.trim()===text);assert.ok(el,text);return el;};
    const groups=["Aperçu","DiskForge","FileForge","SyncForge","HomeCloud"];
    const groupKeys=()=>[...nav().querySelectorAll("[data-navigation-section]")].map(el=>el.getAttribute("data-navigation-section"));
    localStorage.setItem("diskforge-locale","en");
    await render();
    const identities=snap();
    const french=[
      "Tableau de bord","Disques","Cartographie Treemap","Fichiers volumineux","Doublons","Assistant de transfert","Historique","Rapports et restauration","Explorateur","Bibliothèques de jeux",
      "Synchronisation — aperçu de disponibilité","Différences & conflits — aperçu de disponibilité","Sauvegardes & versions — aperçu de disponibilité",
      "Explorateur Cloud / NAS — aperçu de disponibilité","Partages & permissions — aperçu de disponibilité","Restauration — aperçu de disponibilité",
    ];
    assert.deepEqual(labels(),french);
    assert.deepEqual(groupKeys(),groups);
    assert.equal(nav().getAttribute("aria-label"),"Navigation principale");
    assert.equal(document.getElementById("sidebar-toggle").getAttribute("aria-label"),"Réduire la barre latérale");
    assert.equal(nav().querySelector('[data-future-route="homecloud"]').title,"Explorateur Cloud / NAS — aperçu, opérations indisponibles");
    assert.equal(nav().querySelector('[data-future-route="homecloud"]').getAttribute("aria-current"),"page");
    document.querySelector(".appearance-panel").open=true;
    assert.equal(button("Iris Forge").getAttribute("aria-pressed"),"true");
    assert.match(document.querySelector("aside").textContent,/Mode démonstration • local/);
    assert.match(document.querySelector("aside").textContent,/DiskForge • aperçu Stitch/);
    assert.deepEqual(interactions,[]);

    await render({locale:"en"});
    assert.equal(nav().getAttribute("aria-label"),"Main navigation");
    assert.equal(document.getElementById("sidebar-toggle").getAttribute("aria-label"),"Collapse the sidebar");
    assert.deepEqual(groupKeys(),groups);
    assert.deepEqual(snap(),identities);
    assert.deepEqual(labels(),[
      "Dashboard","Drives","Treemap","Large files","Duplicates","Transfer assistant","History","Reports and recovery","File explorer","Game libraries",
      "Synchronisation — availability preview","Differences & conflicts — availability preview","Backups & versions — availability preview",
      "Cloud / NAS explorer — availability preview","Shares & permissions — availability preview","Recovery — availability preview",
    ]);
    assert.equal(nav().querySelector('[data-navigation-section="Aperçu"] [data-sidebar-label]').textContent,"Overview");
    assert.equal(nav().querySelector('[data-future-route="homecloud"]').title,"Cloud / NAS explorer — preview, operations unavailable");
    assert.match(nav().textContent,/Integration in progress/);
    assert.match(nav().textContent,/Not available/);
    assert.match(document.querySelector("aside").textContent,/Demo mode • local/);
    assert.match(document.querySelector("aside").textContent,/DiskForge • Stitch preview/);
    assert.equal(button("Forge Iris").getAttribute("aria-pressed"),"true");
    assert.equal(button("Sapphire").getAttribute("aria-pressed"),"false");
    assert.equal(button("Dark").getAttribute("aria-pressed"),"true");
    assert.match(document.querySelector(".appearance-panel").textContent,/Local appearance preferences, with no additional file access/);
    assert.deepEqual(interactions,[]);

    await render({locale:"en",syncPreviewAvailable:true,native:true});
    assert.deepEqual(snap(),identities);
    const sync=nav().querySelector('[data-future-route="synchronisation"]');
    assert.equal(sync.getAttribute("aria-label"),"Synchronisation — local tools requiring confirmation");
    assert.equal(sync.title,"Synchronisation — local tools, without automatic synchronisation");
    assert.equal(nav().querySelector('[data-future-route="homecloud"]').title,"Cloud / NAS explorer — preview, operations unavailable");
    assert.match(nav().textContent,/Local tools · explicit actions/);
    assert.match(document.querySelector("aside").textContent,/Native mode • explicit choices/);
    assert.deepEqual(interactions,[]);
    const englishWithPreview=labels();
    await render({locale:"en",syncPreviewAvailable:true,native:true,expanded:false});
    assert.deepEqual(snap(),identities);
    assert.deepEqual(labels(),englishWithPreview);
    assert.ok([...nav().querySelectorAll("[data-sidebar-label]")].every(el=>el.hidden));
    assert.equal(document.getElementById("sidebar-toggle").getAttribute("aria-label"),"Expand the sidebar");
    const collapsed=document.querySelector('button[aria-label="Toggle appearance theme"]');
    assert.ok(collapsed);
    assert.match(collapsed.title,/expand the sidebar/);
    await act(async()=>document.getElementById("sidebar-toggle").click());
    await act(async()=>collapsed.click());
    assert.deepEqual(interactions,[["sidebar"],["theme","light"]]);

    await render({locale:"en",page:"explorateur",futureRoute:null});
    assert.equal(nav().querySelector('a[href="#/explorateur"]').getAttribute("aria-current"),"page");
    assert.equal(nav().querySelector('[data-future-route="homecloud"]').hasAttribute("aria-current"),false);
    document.querySelector(".appearance-panel").open=true;
    await act(async()=>button("Sapphire").click());
    assert.deepEqual(interactions,[["sidebar"],["theme","light"],["accent","blue"]]);

    await render({locale:"en-US"});
    assert.deepEqual(labels(),french);
    assert.equal(JSON.stringify(FEATURE_FLAGS),flags);
    assert.equal(JSON.stringify(MODULES),modules);
    assert.equal(location.hash,"#/homecloud");
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.getItem("diskforge-locale"),"en");

    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(nav().getAttribute("aria-label"),"Navigation principale");
    assert.deepEqual(labels(),french);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.getItem("diskforge-locale"),"en");
    assert.match(document.querySelector("main [role=status]").textContent,/Indisponible/);
    assert.deepEqual(nativeCalls,[]);
    assert.equal(JSON.stringify(FEATURE_FLAGS),flags);
    assert.equal(JSON.stringify(MODULES),modules);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
