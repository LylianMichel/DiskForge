import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("volume browser locale preserves observed names, reasons and disabled controls",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><div id='root'></div></html>",{url:"http://localhost/#/disques"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,refreshes=0,choices=0,closes=0;
  try{
    const {NativeVolumeBrowser}=await server.ssrLoadModule("/src/stitch/NativeVolumeBrowser.tsx");
    const {nativeVolumeBrowserLabels,nativeVolumeUnavailableLabel}=await server.ssrLoadModule("/src/stitch/nativeVolumeBrowserLocale.ts");
    const {volumeUnavailableMessages}=await server.ssrLoadModule("/src/stitch/volumeBrowseApi.ts");
    const fr=nativeVolumeBrowserLabels("fr"),en=nativeVolumeBrowserLabels("en");
    assert.deepEqual(Object.keys(fr),Object.keys(en));
    assert.deepEqual(nativeVolumeBrowserLabels("invalid"),fr);
    for(const [reason,label] of Object.entries(volumeUnavailableMessages)){
      assert.equal(nativeVolumeUnavailableLabel("fr",reason),label);
      assert.notEqual(nativeVolumeUnavailableLabel("en",reason),label);
    }
    const selected={id:"volume-1-0",root:"Q:\\",name:"Fixture-é",filesystem:"NTFS",selectable:true,unavailable_reason:null};
    const unavailable={id:"volume-1-1",root:"R:\\",name:"Fixture-B",filesystem:"exFAT",selectable:false,unavailable_reason:"unsupported_format"};
    const session={api:{},options:[selected,unavailable],selection:{root_id:"root-91",root:selected.root,profile_included:false},loading:false,busy:false,error:"",refresh:async()=>{refreshes++;},close:async()=>{closes++;}};
    root=createRoot(document.getElementById("root"));
    const choose=async()=>{choices++;};
    const render=async(locale,extra={})=>await act(async()=>root.render(React.createElement(NativeVolumeBrowser,{session,choose,blocked:false,showCatalog:false,locale,...extra})));
    const drives=()=>[...document.querySelectorAll("button[aria-pressed]")];
    const states=()=>drives().map(b=>[b.disabled,b.getAttribute("aria-pressed")]);
    await render(undefined);
    assert.ok(document.querySelector('[aria-label="Explorateur des volumes"]'));
    assert.match(document.body.textContent,/Format NTFS local requis/);
    const before=drives();
    assert.deepEqual(states(),[[false,"true"],[true,"false"]]);
    await render("en");
    assert.ok(document.querySelector('[aria-label="Volume explorer"]'));
    assert.equal(drives()[0],before[0]);assert.equal(drives()[1],before[1]);
    assert.deepEqual(states(),[[false,"true"],[true,"false"]]);
    assert.match(document.body.textContent,/Fixture-é/);
    assert.match(document.body.textContent,/Local NTFS format required/);
    assert.match(document.body.textContent,/no file content is read/);
    assert.match(document.body.textContent,/Results remain partial/);
    assert.match(document.body.textContent,/its folders are excluded/);
    assert.match(document.body.textContent,/No write permissions obtained/);
    assert.equal(document.querySelector("a").getAttribute("href"),"#/explorateur");
    await render("en",{blocked:true});
    assert.deepEqual(states(),[[true,"true"],[true,"false"]]);
    await render("fr");
    assert.deepEqual(states(),[[false,"true"],[true,"false"]]);
    assert.equal(refreshes,0);assert.equal(choices,0);assert.equal(closes,0);
    assert.equal(document.documentElement.lang,"fr");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
