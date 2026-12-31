import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
import postcss from "postcss";
import tailwindcss from "tailwindcss";
import {readFile} from "node:fs/promises";

test("FileForge : statut des métadonnées et fil d’Ariane courant, annonces sans ancien résultat et focus",async()=>{
  const dom=new JSDOM("<!doctype html><body><button id='outside'>Autre panneau</button><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,catalogReads=0,listReads=0;
  const scope="scope-126", ref=id=>({root_id:scope,id});
  const bigLabel="é".repeat(220);
  const trailRequests=[],metadataRequests=[],navigation=[];
  const request=(queue,key)=>{catalogReads++;return new Promise(resolve=>queue.push({key,resolve}));};
  const api={
    list:async()=>{listReads++;throw Error("aucune lecture de liste attendue");},
    inspect:entry=>request(metadataRequests,entry),
    breadcrumb:(root,parent)=>{assert.equal(root,scope);return request(trailRequests,parent);}
  };
  const crumb=(entry_ref,label)=>({entry_ref,label});
  const metadata=(entry_ref,label)=>({entry_ref,label,kind:"file",size_bytes:0,modified_unix_seconds:1700000000});
  const status=(within)=>within.querySelector('[role="status"]');
  const trail=()=>document.querySelector('[aria-label="Fil d’Ariane FileForge"]');
  const details=()=>document.querySelector('[aria-label="Détails de l’entrée"]');
  try{
    const {FileForgeMetadata}=await server.ssrLoadModule("/src/stitch/FileForgeMetadata.tsx");
    reactRoot=createRoot(document.getElementById("root"));
    const render=async(parent,selected,revision)=>await act(async()=>reactRoot.render(React.createElement(FileForgeMetadata,{
      catalog:api,rootId:scope,parent,selected,onNavigate:entry=>navigation.push(entry),revision
    })));
    document.getElementById("outside").focus();
    await render(ref("old-folder"),ref("old-file"),1);
    const crumbStatus=status(trail()), detailStatus=status(details());
    for(const node of [crumbStatus,detailStatus]){
      assert.equal(node.getAttribute("aria-live"),"polite");
      assert.equal(node.getAttribute("aria-atomic"),"true");
      assert.ok(node.classList.contains("sr-only"));
      assert.match(node.textContent,/Chargement/);
    }
    await render(ref("folder"),ref("file"),2);
    assert.equal(status(trail()),crumbStatus);
    assert.equal(status(details()),detailStatus);
    // Previous in-flight request completes after switching target — no old
    // names in DOM, nor live announcement or navigation control.
    await act(async()=>{
      trailRequests[0].resolve([crumb(null,"Ancienne racine"),crumb(ref("old-folder"),"ANCIEN-DOSSIER")]);
      metadataRequests[0].resolve(metadata(ref("old-file"),"ANCIEN-FICHIER"));
    });
    assert.ok(!document.body.textContent.includes("ANCIEN"));
    await act(async()=>{
      trailRequests[1].resolve([crumb(null,bigLabel),crumb(ref("folder"),"dossier-actuel")]);
      metadataRequests[1].resolve(metadata(ref("file"),bigLabel+".txt"));
    });
    assert.equal(status(trail()),crumbStatus);
    assert.equal(status(details()),detailStatus);
    assert.equal(crumbStatus.textContent,"Fil d’Ariane disponible : dossier-actuel.");
    assert.match(detailStatus.textContent,/Métadonnées disponibles pour é+/);
    assert.equal(trail().querySelector('[aria-current="location"]').textContent,"dossier-actuel");
    assert.equal(document.activeElement.id,"outside");
    const go=trail().querySelector("button");
    assert.equal(go.type,"button");
    for(const c of ["min-h-6","min-w-6","max-w-full","[overflow-wrap:anywhere]","focus-visible:ring-2"])assert.ok(go.classList.contains(c),c);
    assert.ok(trail().querySelector("li").classList.contains("min-w-0"));
    assert.ok(trail().querySelector('[aria-current="location"]').classList.contains("[overflow-wrap:anywhere]"));
    for(const item of details().querySelectorAll("dt,dd"))assert.ok(item.classList.contains("[overflow-wrap:anywhere]"));
    assert.match(details().querySelector("dl").textContent,/0 octets/);
    go.focus();assert.equal(document.activeElement,go);
    await act(async()=>go.click());
    assert.deepEqual(navigation,[null]);
    assert.equal(catalogReads,4);assert.equal(listReads,0);

    // Refused/wrong-root DTO must not be announced or render old content.
    await render(ref("denied-folder"),ref("denied-file"),3);
    await act(async()=>{
      trailRequests[2].resolve([crumb(null,"Racine"),crumb({root_id:"other",id:"denied-folder"},"HORS-RACINE")]);
      metadataRequests[2].resolve(metadata({root_id:"other",id:"denied-file"},"HORS-RACINE"));
    });
    assert.equal(status(trail()),crumbStatus);assert.equal(status(details()),detailStatus);
    assert.equal(crumbStatus.textContent,"");assert.equal(detailStatus.textContent,"");
    assert.equal(trail().querySelector('[role="alert"]').textContent,"Fil d’Ariane indisponible.");
    assert.equal(details().querySelector('[role="alert"]').textContent,"Métadonnées indisponibles.");
    assert.ok(!document.body.textContent.includes("HORS-RACINE"));
    assert.equal(details().querySelector("dl"),null);
    assert.equal(trail().querySelector("button"),null);
    await render(null,null,4);
    assert.equal(status(details()).textContent,"");
    assert.match(details().textContent,/Sélectionnez une entrée/);
    assert.equal(navigation.length,1);assert.equal(listReads,0);

    // The metadata validator accepts both exact ECMAScript Date limits and
    // refuses an out-of-range signed but otherwise safe integer.
    for(const [index,seconds] of [8_640_000_000_000,-8_640_000_000_000,8_640_000_000_001,-8_640_000_000_001].entries()){
      const selected=ref("date-"+index);
      await render(null,selected,5+index);
      await act(async()=>metadataRequests.at(-1).resolve({...metadata(selected,"date"),modified_unix_seconds:seconds}));
      if(Math.abs(seconds)<=8_640_000_000_000){
        const date=details().querySelector("time");
        assert.ok(date);assert.equal(date.dateTime,new Date(seconds*1000).toISOString());
        assert.equal(date.textContent,date.dateTime);assert.equal(date.title,date.dateTime);
      }else{
        assert.equal(details().querySelector("time"),null);
        assert.equal(details().querySelector('[role="alert"]').textContent,"Métadonnées indisponibles.");
        assert.equal(status(details()).textContent,"");
      }
    }
  }finally{if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});

test("FileForge : styles de repli des noms longs, focus et cible minimale compilés",async()=>{
  const {root}=await postcss([tailwindcss]).process(await readFile("src/App.css","utf8"),{from:"src/App.css"});
  const properties=(selector)=>{
    const map=new Map();
    root.walkRules(rule=>{if(rule.selectors.includes(selector))rule.walkDecls(d=>map.set(d.prop,d.value));});
    return map;
  };
  assert.equal(properties(".\\[overflow-wrap\\:anywhere\\]").get("overflow-wrap"),"anywhere");
  assert.equal(properties(".min-h-6").get("min-height"),"1.5rem");
  assert.equal(properties(".min-w-6").get("min-width"),"1.5rem");
  assert.equal(properties(".max-w-full").get("max-width"),"100%");
  const sr=properties(".sr-only");
  assert.equal(sr.get("position"),"absolute");assert.equal(sr.get("width"),"1px");
  assert.ok(properties(".focus-visible\\:ring-2:focus-visible").has("--tw-ring-shadow"));
});
