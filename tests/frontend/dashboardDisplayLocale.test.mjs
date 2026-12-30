import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Dashboard #673: translated observations preserve native values, dates and routes",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const report={status:"completed",complete:false,cached:true,scanned_at:1500000000,visualization:{folders:[{label:"QA dossiers",logical_bytes:1250}],types:[{label:"TXT-fixture",file_count:1234,logical_bytes:1250},{label:"Unknown-fixture",file_count:1,logical_bytes:null}]}};
  const state={report,reportReceivedAt:1700000000000,volumes:null,volumeLoading:false,volumeReceivedAt:null,transfer:{job:{id:7,status:"paused",updated_at:1500000000,copied_bytes:1250,total_bytes:2000}}};
  const frozen=JSON.stringify(state);
  try{
    const {StorageDashboardPanels}=await server.ssrLoadModule("/src/stitch/StorageDashboardPanels.tsx");
    const {StorageTypeLibrary}=await server.ssrLoadModule("/src/stitch/StorageTypeLibrary.tsx");
    root=createRoot(document.getElementById("root"));
    const render=async(locale,s=state)=>await act(async()=>root.render(React.createElement(React.Fragment,null,
      React.createElement(StorageDashboardPanels,{locale,state:s,volumeCards:null,capacity:React.createElement("span",null,"Capacity fixture")}),
      React.createElement(StorageTypeLibrary,{locale,report:s.report}))));
    const widget=id=>document.querySelector('[data-dashboard-widget="'+id+'"]');
    const library=()=>document.querySelector('section[aria-label="Bibliothèque de types observés"],section[aria-label="Library of observed types"]');
    const widgetIds=()=>[...document.querySelectorAll("[data-dashboard-widget]")].map(e=>e.dataset.dashboardWidget);
    const links=()=>[...document.querySelectorAll("[data-dashboard-widget] a")].map(e=>e.getAttribute("href"));
    localStorage.setItem("unrelated-fixture","preserved");
    await render(undefined);
    assert.match(widget("volumes").textContent,/Inventaire indisponible/);
    const map=widget("treemap"),time=map.querySelector("time"),hrefs=links(),ids=widgetIds();
    const iso=new Date(1500000000000).toISOString();
    assert.equal(time.dateTime,iso);
    assert.equal(time.textContent,new Date(1500000000000).toLocaleString("fr-FR"));
    assert.match(map.textContent,/QA dossiers/);
    assert.match(map.textContent,/Cache local non actualisé/);
    assert.match(map.textContent,/Rapport partiel/);
    assert.match(widget("types").textContent,/Tailles inconnues exclues/);
    assert.match(widget("operations").textContent,/Transfert #7 • État paused/);
    assert.match(library().textContent,/TXT-fixture/);
    assert.match(library().textContent,/1,25 Ko/);
    const search=library().querySelector("input");
    assert.equal(library().querySelectorAll("article").length,2);
    await render("en");
    assert.equal(library().querySelector("input"),search);
    assert.equal(search.value,"");
    assert.equal(search.getAttribute("aria-label"),"Filter observed types");
    assert.equal(library().querySelectorAll("article").length,2);
    assert.match(library().textContent,/1\.25 kB/);
    assert.match(library().textContent,/1,234 observed files/);
    assert.equal(map.querySelector("time"),time);
    assert.equal(time.dateTime,iso);
    assert.equal(time.textContent,new Date(1500000000000).toLocaleString("en-GB"));
    assert.match(map.textContent,/Cached report date \(not refreshed\)/);
    assert.match(map.textContent,/Partial report/);
    assert.match(map.textContent,/QA dossiers/);
    assert.match(widget("operations").textContent,/Transfer #7 • State paused/);
    assert.match(widget("types").textContent,/Unknown sizes excluded/);
    assert.deepEqual(links(),hrefs);assert.deepEqual(widgetIds(),ids);
    assert.equal(JSON.stringify(state),frozen);
    assert.equal(document.documentElement.lang,"fr");
    assert.deepEqual(Object.keys(localStorage),["unrelated-fixture"]);
    await render("en-US");
    assert.match(map.textContent,/Date du rapport en cache/);
    assert.equal(search.value,"");
    await render("en",{...state,report:{...report,scanned_at:null}});
    assert.match(widget("treemap").textContent,/Unrefreshed cache received \(scan date unknown\)/);
    assert.equal(widget("treemap").querySelector("time").dateTime,new Date(state.reportReceivedAt).toISOString());
    await render("en",{...state,report:null,reportReceivedAt:null,transfer:{job:null}});
    assert.match(widget("treemap").textContent,/Not measured \/ date unavailable/);
    assert.equal(widget("treemap").querySelector("time"),null);
    assert.match(widget("operations").textContent,/No transfer observed/);
    assert.match(library().textContent,/Start an explicit scan/);
    assert.equal(location.hash,"#/dashboard");
    assert.equal(localStorage.getItem("unrelated-fixture"),"preserved");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
