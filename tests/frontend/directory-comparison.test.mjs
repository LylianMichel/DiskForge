import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("comparaison de deux répertoires : sélection native, succès, refus et annulation",async()=>{
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/#/transfert"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,choices=0,cancels=0,resolveJob,rejectJob,mode="cancelled_selection";
  const api={
    listVolumes:async()=>[],
    transferStatus:async()=>null,
    chooseTransfer:async()=>{throw new Error("Une copie ne doit pas démarrer pendant la comparaison");},
    chooseDirectoryComparison:async(...args)=>{
      assert.deepEqual(args,[],"aucun chemin ni limite IPC");
      choices++;
      if(mode==="cancelled_selection")return null;
      if(mode==="malformed")return {entry_count:2,file_count:3,total_bytes:3};
      if(mode==="mismatch")throw "Cible refusée : Le répertoire ne correspond pas au manifeste";
      return new Promise((resolve,reject)=>{resolveJob=resolve;rejectJob=reject;});
    },
    cancelDirectoryComparison:async(...args)=>{
      assert.deepEqual(args,[]);
      cancels++;
      rejectJob("Vérification annulée");
    }
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(e=>e.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{await act(async()=>button(text).click());};
  const content=()=>document.querySelector('[aria-label="Comparaison de répertoires"]').textContent;
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(choices,0);
    assert.ok(content().includes("lecture seule"));
    await click("Choisir deux dossiers");
    assert.equal(choices,1);
    assert.ok(content().includes("Sélection ou confirmation annulée"));
    assert.ok(!content().includes("Contenu principal identique"));
    mode="running";
    await click("Choisir deux dossiers");
    assert.equal(choices,2);
    assert.equal(button("Choisir deux dossiers").disabled,true);
    assert.equal(button("Choisir un fichier").disabled,true);
    assert.ok(content().includes("Sélections et confirmation natives"));
    await click("Choisir deux dossiers");assert.equal(choices,2);
    await act(async()=>resolveJob({entry_count:2,file_count:1,total_bytes:3}));
    assert.ok(content().includes("Contenu principal identique, observé par SHA-256"));
    assert.ok(content().includes("1 fichier"));
    assert.ok(content().includes("autorisation de suppression"));
    assert.equal(button("Choisir un fichier").disabled,false);
    mode="mismatch";
    await click("Choisir deux dossiers");
    assert.ok(content().includes("Comparaison non validée"));
    assert.ok(content().includes("ne correspond pas au manifeste"));
    assert.ok(!content().includes("Contenu principal identique"));
    mode="malformed";
    await click("Choisir deux dossiers");
    assert.ok(content().includes("Réponse native invalide"));
    assert.ok(!content().includes("Contenu principal identique"));
    mode="running";
    await click("Choisir deux dossiers");
    await click("Annuler la vérification");
    assert.equal(cancels,1);
    assert.ok(content().includes("Vérification annulée"));
    assert.ok(!content().includes("Contenu principal identique"));
    assert.equal(button("Choisir deux dossiers").disabled,false);
    assert.equal(button("Choisir un fichier").disabled,false);
    await act(async()=>root.render(React.createElement(App,{key:"without-comparison-api",adapter:{listVolumes:async()=>[],transferStatus:async()=>null}})));
    assert.equal(button("Choisir deux dossiers").disabled,true);
    assert.ok(content().includes("application native uniquement"));
    // Presentation-only locale switch; no adapter or native invocation.
    const {NativeDirectoryComparison}=await server.ssrLoadModule("/src/stitch/NativeDirectoryComparison.tsx");
    const {nativeDirectoryComparisonLabels}=await server.ssrLoadModule("/src/stitch/nativeDirectoryComparisonLocale.ts");
    assert.deepEqual(Object.keys(nativeDirectoryComparisonLabels("fr")),Object.keys(nativeDirectoryComparisonLabels("en")));
    assert.equal(nativeDirectoryComparisonLabels("invalid"),nativeDirectoryComparisonLabels("fr"));
    const beforeChoices=choices,beforeCancels=cancels;
    const onBusyChange=()=>assert.fail("Unexpected operation");
    const renderLocale=locale=>act(async()=>root.render(React.createElement(NativeDirectoryComparison,{api:null,disabled:false,onBusyChange,locale})));
    await renderLocale("fr");
    const originalButton=button("Choisir deux dossiers");
    assert.equal(originalButton.disabled,true);
    await renderLocale("en");
    const english=document.querySelector('[aria-label="Directory comparison"][lang="en"]');
    assert.ok(english);
    assert.match(english.textContent,/read-only mode/);
    assert.match(english.textContent,/no copying, migration or deletion/);
    assert.match(english.textContent,/does not authorise deletion/);
    assert.match(english.textContent,/256 GiB \/ 10 min/);
    assert.match(english.textContent,/native application only/);
    const englishButton=button("Choose two folders");
    assert.ok(englishButton===originalButton);
    assert.equal(englishButton.disabled,true);
    await renderLocale("invalid");
    assert.ok(document.querySelector('[aria-label="Comparaison de répertoires"][lang="fr"]'));
    assert.equal(choices,beforeChoices);
    assert.equal(cancels,beforeCancels);

  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
