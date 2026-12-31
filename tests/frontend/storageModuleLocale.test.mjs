import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("storage module locale preserves route aliases, disabled actions and explicit local preview",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/homecloud"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {StorageModuleScreen,storageModuleRoute}=await server.ssrLoadModule("/src/stitch/StorageModuleScreen.tsx");
    root=createRoot(document.getElementById("root"));
    localStorage.setItem("diskforge-locale","en");
    const preview=React.createElement("div",{"data-qa-preview":""},"Explicit local preview fixture");
    const render=async(route,locale,extra={})=>{await act(async()=>root.render(React.createElement(StorageModuleScreen,{route,locale,...extra})));};
    const fixtures=[
      ["synchronisation","Synchronisation locale C: / D: & appareils","Local synchronisation C: / D: & devices","Nouvelle paire","New pair",3,["Source / destination","Mode","Size","Status"]],
      ["conflits","Aperçu des différences & conflits","Differences & conflicts preview","Résoudre les conflits automatiquement","Resolve conflicts automatically",0,["Status","Relative source","Relative destination","Type"]],
      ["sauvegardes","Sauvegardes & historique des versions","Backups & version history","Nouvel instantané","New snapshot",3,["Snapshot","Date / time","Delta","Status"]],
      ["homecloud","Explorateur Cloud & NAS","Cloud & NAS explorer","Téléverser","Upload",2,["Name","Offline status","Size","Status"]],
      ["partages-cloud","Partages & contrôle d’accès (ACL)","Shares & access control (ACL)","Créer un partage","Create a share",0,["Resource","Access / role","Expiration","Status"]],
      ["restauration-cloud","Restauration de sauvegardes Cloud & NAS","Cloud & NAS backup restoration","Exécuter la restauration","Run restoration",2,["Folder / archive","Integrity","Size","Status"]],
    ];
    const button=()=>document.querySelector("header button");
    const status=()=>document.querySelector('[role="status"]');
    const columns=()=>[...document.querySelectorAll('th[scope="col"]')];
    const articles=()=>[...document.querySelectorAll("article")];
    const links=()=>[...document.querySelectorAll("a")].map(a=>a.getAttribute("href"));
    for(const [route,titleFR,titleEN,actionFR,actionEN,cards,headersEN] of fixtures){
      assert.equal(storageModuleRoute(route),route);
      await render(route,undefined);
      assert.equal(document.querySelector("h1").textContent,titleFR);
      assert.equal(button().disabled,true);
      assert.equal(button().getAttribute("aria-label"),actionFR+" — indisponible");
      assert.match(status().textContent,/^Indisponible\./);
      assert.match(status().textContent,/Cette vue ne lance aucune opération\./);
      assert.equal(articles().length,cards);
      const informationOnly=route==="sauvegardes"||["homecloud","partages-cloud","restauration-cloud"].includes(route);
      assert.equal(columns().length,informationOnly?0:4);
      if(informationOnly)assert.equal(document.querySelector("table"),null);
      const oldColumns=columns(),oldCards=articles(),oldLinks=links();
      await render(route,"en");
      assert.equal(document.querySelector("h1").textContent,titleEN);
      assert.equal(button().disabled,true);
      assert.equal(button().getAttribute("aria-label"),actionEN+" — unavailable");
      assert.match(status().textContent,/^Unavailable\./);
      assert.match(status().textContent,/This view starts no operation\./);
      assert.equal(document.querySelector("aside").textContent.includes("No effect authorised"),true);
      assert.equal(articles().length,cards);
      assert.deepEqual(columns().map(el=>el.textContent),informationOnly?[]:headersEN);
      for(let i=0;i<oldColumns.length;i++)assert.equal(columns()[i],oldColumns[i]);
      for(let i=0;i<oldCards.length;i++)assert.equal(articles()[i],oldCards[i]);
      assert.deepEqual(links(),oldLinks);
      await render(route,"en",{preview});
      assert.equal(!!document.querySelector("[data-qa-preview]"),route==="synchronisation"||route==="conflits");
      assert.equal(button().disabled,true);
      assert.equal(!!document.querySelector("table"),route==="synchronisation");
      if(route==="synchronisation"||route==="conflits"){
        assert.match(status().textContent,/native selection and confirmation/);
        assert.match(status().textContent,/no automatic synchronisation or network connection/);
      }else assert.match(status().textContent,/This view starts no operation/);
    }
    assert.equal(storageModuleRoute("syncforge"),"synchronisation");
    await render("syncforge","en",{preview});
    assert.ok(document.querySelector("[data-qa-preview]"));
    assert.equal(document.querySelector("h1").textContent,"Local synchronisation C: / D: & devices");
    await render("homecloud","en-US");
    assert.equal(document.querySelector("h1").textContent,"Explorateur Cloud & NAS");
    for(const invalid of ["__proto__","constructor","HomeCloud","missing"]){
      assert.equal(storageModuleRoute(invalid),null);
      await render(invalid,"en",{preview});
      assert.equal(document.getElementById("root").childElementCount,0);
    }
    assert.equal(location.hash,"#/homecloud");
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(localStorage.getItem("diskforge-locale"),"en");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
