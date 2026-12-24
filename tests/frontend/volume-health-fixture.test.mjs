import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("carte santé isolée : unités, UTC, alertes informatives, inconnue et obsolescence", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try {
    const {VolumeHealthCard}=await server.ssrLoadModule("/src/stitch/storageHealth/VolumeHealthCard.tsx");
    root=createRoot(document.getElementById("root"));
    const now=1700000000;
    const healthy={source:"fixture",state:"reported_healthy",observedAt:now-1,temperatureCelsius:42,maxOperatingTemperatureCelsius:65,wearPercent:0};
    const warning={...healthy,state:"warning",observedAt:now,temperatureCelsius:66,wearPercent:100};
    const render=async(samples,at=now)=>await act(async()=>root.render(React.createElement(VolumeHealthCard,{label:"Volume fictif",samples,now:at})));
    const text=()=>document.body.textContent;
    const state=()=>document.querySelector("[role=status]").textContent;
    await render([healthy,warning]);
    assert.match(text(),/Données fictives/);
    assert.equal(state(),"Avertissement déclaré");
    assert.match(text(),/2023-11-14 22:13:20 UTC/);
    assert.match(text(),/66 °C/);
    assert.match(text(),/100 %/);
    assert.match(text(),/Température nominale maximale atteinte/);
    assert.match(text(),/Limite d’usure estimée atteinte/);
    assert.equal(document.querySelectorAll("button,a").length,0,"aucune action");
    assert.equal(document.querySelectorAll("time").length,2);
    await render([healthy]);
    assert.equal(state(),"Sain déclaré par le fournisseur");
    assert.match(text(),/0 %/);
    await render([healthy],now+901);
    assert.equal(state(),"État inconnu");
    assert.match(text(),/Mesure ancienne/);
    assert.equal(document.querySelector("aside"),null);
    assert.match(document.querySelector("dl").textContent,/Indisponible/);
    await render([{...healthy,temperatureCelsius:0,wearPercent:0}]);
    assert.equal(state(),"État inconnu");
    await render([{...healthy,source:"unexpected"}]);
    assert.equal(state(),"État inconnu");
    assert.equal(document.querySelectorAll("time").length,0);
    await render([warning,healthy]);
    assert.equal(state(),"État inconnu");
    assert.match(text(),/Historique indisponible/);
    await render(Array.from({length:17},(_,index)=>({...healthy,observedAt:now-17+index})));
    assert.equal(state(),"État inconnu");
    assert.equal(document.querySelectorAll("time").length,0);
    await render([]);
    assert.equal(state(),"État inconnu");
    assert.match(text(),/Aucune mesure exploitable/);
  } finally {
    if(root) await act(async()=>root.unmount());
    await server.close(); dom.window.close();
  }
});

test("contrat pilote dormant : avertissement sans température, jamais sain ni usure inventée", async () => {
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  for(const name of ["window","document","location","HTMLElement","Event"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try {
    const {PreparedNativeVolumeHealthCard}=await server.ssrLoadModule("/src/stitch/storageHealth/VolumeHealthCard.tsx");
    root=createRoot(document.getElementById("root"));
    const now=1700000000;
    const warning={source:"windows_storage_ioctl",state:"warning",observedAt:now,temperatureCelsius:null,maxOperatingTemperatureCelsius:null,wearPercent:null};
    const render=async(samples,at=now)=>await act(async()=>root.render(React.createElement(PreparedNativeVolumeHealthCard,{label:"Volume fictif",samples,now:at})));
    const text=()=>document.body.textContent;
    const state=()=>document.querySelector("[role=status]").textContent;
    await render([warning]);
    assert.match(text(),/aperçu fictif, option inactive/);
    assert.equal(state(),"Prédiction de panne déclarée");
    assert.match(text(),/Aucune|Indisponible/);
    assert.match(text(),/Prédiction de panne déclarée par le pilote/);
    assert.equal(document.querySelectorAll("button,a").length,0);
    await render([{...warning,state:"reported_healthy",temperatureCelsius:43,wearPercent:100}]);
    assert.equal(state(),"État inconnu");
    assert.doesNotMatch(text(),/100 %|Limite d’usure/);
    await render([warning],now+901);
    assert.equal(state(),"État inconnu");
    assert.equal(document.querySelector("aside"),null);
    await render([{...warning,source:"fixture"}]);
    assert.equal(state(),"État inconnu");
    assert.equal(document.querySelectorAll("time").length,0);
  } finally {
    if(root) await act(async()=>root.unmount());
    await server.close(); dom.window.close();
  }
});
