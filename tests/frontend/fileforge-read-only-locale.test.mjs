import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("reports and games read-only copy changes language without altering fixture identities or actions",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/rapports"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {NativeReports}=await server.ssrLoadModule("/src/stitch/NativeReports.tsx");
    const {NativeGames,GamesDemo}=await server.ssrLoadModule("/src/stitch/NativeGames.tsx");
    const {ViewContext,defaultSelection}=await server.ssrLoadModule("/src/stitch/viewState.ts");
    const noop=()=>{throw Error("unexpected demo context operation");};
    const view={state:"normal",theme:"dark",setState:noop,toggleTheme:noop,notify:noop,simulateRefresh:noop,filter:"",setFilter:noop,query:"",setQuery:noop,selection:defaultSelection,setSelection:noop};
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(React.Fragment,null,
      React.createElement(NativeReports,{api:null,demo:true,locale}),
      React.createElement(NativeGames,{api:null,locale}),
      React.createElement(ViewContext.Provider,{value:view},React.createElement(GamesDemo,{locale})))));
    const text=()=>document.body.textContent;
    const find=label=>[...document.querySelectorAll("button")].find(b=>b.textContent===label);
    const click=async label=>{const el=find(label);assert.ok(el,label);await act(async()=>el.click());};
    const reportIds=()=>[...document.querySelectorAll("[data-report-row]")].map(e=>e.dataset.reportRow);
    const gameIds=()=>[...document.querySelectorAll("[data-game-id]")].map(e=>e.dataset.gameId);
    await render(undefined);
    assert.ok(document.querySelector('[aria-label="Rapports et restauration"]'));
    assert.equal(document.querySelector('label[for="report-search"]').textContent,"ID ou statut du rapport");
    assert.equal(document.querySelector("#report-search").placeholder,"ID ou statut…");
    assert.equal(find("Actualiser").disabled,true);
    assert.match(text(),/Copie locale/);assert.match(text(),/Chemins masqués/);
    const reports=reportIds(),games=gameIds();
    assert.deepEqual(reports,["8","7","6"]);assert.equal(games.length,6);
    await click("RPT-0008");
    const reportRow=document.querySelector('[data-report-row="8"]');
    const oldGame=document.querySelector('[data-game-id="demo-steam:1"]');
    assert.equal(find("Exporter JSON").disabled,true);
    assert.equal(find("Vérifier et restaurer").disabled,true);
    assert.equal(find("Détecter mes bibliothèques").disabled,true);
    assert.equal(find("Migration assistée indisponible").disabled,true);
    await render("en");
    assert.ok(document.querySelector('[aria-label="Reports and recovery"]'));
    assert.match(text(),/Local copy/);assert.match(text(),/Paths hidden/);
    assert.match(text(),/4.1 kB/);
    assert.match(text(),/Manifest entries/);assert.match(text(),/Game & client/);
    assert.match(text(),/Cyberpunk 2077/);
    assert.deepEqual(gameIds(),games);assert.deepEqual(reportIds(),reports);
    assert.equal(document.querySelector('[data-report-row="8"]'),reportRow);
    assert.equal(document.querySelector('[data-game-id="demo-steam:1"]'),oldGame);
    assert.equal(find("RPT-0008").getAttribute("aria-pressed"),"true");
    for(const label of ["Exporter JSON","Exporter CSV","Vérifier et restaurer","Détecter mes bibliothèques","Migration assistée indisponible"])assert.equal(find(label).disabled,true);
    assert.equal(document.querySelector('label[for="report-search"]').textContent,"Report ID or status");
    assert.equal(document.querySelector("#report-search").placeholder,"ID or status…");
    assert.equal(find("Refresh").disabled,true);
    assert.equal(document.querySelector('input[placeholder="Filtrer un titre…"]').placeholder,"Filtrer un titre…");
    await render("__proto__");
    assert.match(text(),/Copie locale/);assert.match(text(),/Entrées manifestes/);
    assert.deepEqual(gameIds(),games);assert.deepEqual(reportIds(),reports);
    assert.equal(document.documentElement.lang,"fr");assert.equal(localStorage.length,0);assert.equal(location.hash,"#/rapports");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
