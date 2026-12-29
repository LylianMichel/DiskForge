import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

// P11-031 (#121): the fixture preview is deliberately not a production route,
// native file reader or OS association. Exercise its actual React DOM output
// without constructing a WebView, authorizing a path, or touching any file.
const fixture="/tests/fixtures/ultimate/s13-s14-conception/P11-031-121";
const enc=new TextEncoder();
const good={origin:"fixture",kind:"file",revision:7,currentRevision:7,mime:"text/plain",bytes:enc.encode("épreuve 🧪"),cancelled:false};

async function withPreview(run){
  const dom=new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>",{url:"http://localhost/"});
  const globals=["window","document","location","HTMLElement","Event","MouseEvent","KeyboardEvent","Element","Node"];
  const previous=new Map(globals.map(name=>[name,Object.getOwnPropertyDescriptor(globalThis,name)]));
  const previousAct=Object.getOwnPropertyDescriptor(globalThis,"IS_REACT_ACT_ENVIRONMENT");
  for(const name of globals)Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  Object.defineProperty(globalThis,"IS_REACT_ACT_ENVIRONMENT",{value:true,configurable:true});
  let server,reactRoot;
  try{
    server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
    const policy=await server.ssrLoadModule(fixture+"/previewPolicy.ts");
    const {PreviewFixtureView}=await server.ssrLoadModule(fixture+"/PreviewFixtureView.ts");
    const container=document.getElementById("root");
    reactRoot=createRoot(container);
    const render=async preview=>{await act(async()=>reactRoot.render(React.createElement(PreviewFixtureView,{preview})));return container;};
    await run({policy,render,container});
  }finally{
    if(reactRoot)await act(async()=>reactRoot.unmount());
    if(server)await server.close();
    dom.window.close();
    for(const [name,descriptor] of previous){if(descriptor)Object.defineProperty(globalThis,name,descriptor);else delete globalThis[name];}
    if(previousAct)Object.defineProperty(globalThis,"IS_REACT_ACT_ENVIRONMENT",previousAct);else delete globalThis.IS_REACT_ACT_ENVIRONMENT;
  }
}

test("#121 fixture DOM: UTF-8, empty file, byte and line boundaries are visible and bounded",async()=>{
  await withPreview(async({policy,render,container})=>{
    const {previewFixture,MAX_BYTES,MAX_LINES}=policy;
    await render(previewFixture(good));
    assert.ok(container.querySelector('[aria-label="Aperçu FileForge de démonstration"]'));
    assert.match(container.textContent,/Données fictives/);
    assert.equal(container.querySelector("pre").textContent,"épreuve 🧪");
    assert.equal(container.querySelector("pre").tabIndex,0);
    await render(previewFixture({...good,bytes:new Uint8Array()}));
    assert.equal(container.querySelector("pre"),null);
    assert.equal(container.querySelector('[role="status"]').textContent,"Fichier de test vide.");
    // Distinguish the UI message from real fixture content with the same spelling.
    await render(previewFixture({...good,bytes:enc.encode("Fichier de test vide.")}));
    assert.equal(container.querySelector("pre").textContent,"Fichier de test vide.");
    assert.equal(container.querySelector("pre").tabIndex,0);
    assert.equal(container.querySelector('[role="status"]'),null);
    const exactBytes=enc.encode("x".repeat(MAX_BYTES));
    const exact=previewFixture({...good,bytes:exactBytes});
    assert.equal(exact.kind,"text");assert.equal(exact.truncated,false);
    await render(exact);assert.equal(container.querySelector("pre").textContent.length,MAX_BYTES);
    const oversized=previewFixture({...good,bytes:new Uint8Array(MAX_BYTES+1)});
    assert.equal(oversized.kind,"unsupported");
    await render(oversized);assert.equal(container.querySelector("pre"),null);
    assert.match(container.querySelector('[role="alert"]').textContent,/Limite atteinte/);
    const lineLimit=previewFixture({...good,bytes:enc.encode(Array(MAX_LINES).fill("a").join("\r\n"))});
    assert.equal(lineLimit.kind,"text");assert.equal(lineLimit.truncated,false);
    const truncated=previewFixture({...good,bytes:enc.encode(Array(MAX_LINES+1).fill("a").join("\r\n"))});
    assert.equal(truncated.kind,"text");assert.equal(truncated.truncated,true);
    await render(truncated);
    assert.equal(container.querySelector("pre").textContent.split("\n").length,MAX_LINES);
    assert.match(container.querySelector('[role="status"]').textContent,/Aperçu tronqué/);
  });
});

test("#121 fixture DOM: active-looking text remains literal, no link, script, frame or resource node",async()=>{
  await withPreview(async({policy,render,container})=>{
    const text='<script>globalThis.fixtureExecuted=true</script><img src="https://invalid.example/a" onerror="globalThis.fixtureExecuted=true"><iframe src="https://invalid.example"></iframe><svg onload="globalThis.fixtureExecuted=true"></svg><a href="javascript:globalThis.fixtureExecuted=true">x</a><object data="https://invalid.example"></object>';
    const preview=policy.previewFixture({...good,bytes:enc.encode(text)});
    assert.equal(preview.kind,"text");
    await render(preview);
    assert.equal(container.querySelector("pre").textContent,text);
    assert.equal(container.querySelectorAll("script,img,iframe,svg,a,object,embed,link,form,source").length,0);
    assert.equal(container.querySelectorAll("[src],[href],[data],[srcdoc],[onerror],[onload]").length,0);
    // This asserts inert DOM construction, not a WebView sandbox or OS policy.
    assert.equal(container.querySelector("pre").childElementCount,0);
    const errors=["text/html","image/svg+xml","image/png","image/jpeg","application/pdf","application/x-msdownload","application/zip","audio/mpeg","text/plain; charset=UTF-8"];
    for(const mime of errors){
      const result=policy.previewFixture({...good,mime});
      assert.equal(result.kind,"unsupported");
      await render(result);
      assert.equal(container.querySelector("pre"),null);
      assert.equal(container.querySelectorAll("script,img,iframe,svg,a,object,embed,link").length,0);
      assert.match(container.querySelector('[role="alert"]').textContent,/Format non pris en charge/);
      assert.ok(!container.textContent.includes("globalThis.fixtureExecuted"));
    }
  });
});

test("#121 fixture DOM: missing, cancelled, stale and non-fixture observations clear the previous text",async()=>{
  await withPreview(async({policy,render,container})=>{
    const {previewFixture}=policy;
    const cases=[
      [{...good,origin:"live_observation"},"refused","alert"],
      [{...good,origin:"cached"},"refused","alert"],
      [{...good,origin:"partial"},"refused","alert"],
      [{...good,currentRevision:8},"refused","alert"],
      [{...good,revision:NaN},"refused","alert"],
      [{...good,kind:"directory"},"unsupported","alert"],
      [{...good,kind:"symlink"},"unsupported","alert"],
      [{...good,bytes:null},"unavailable","alert"],
      [{...good,bytes:new Uint8Array([0xc0,0x80])},"unsupported","alert"],
      [{...good,bytes:new Uint8Array([0])},"unsupported","alert"],
      [{...good,bytes:enc.encode("abc\u202eexe")},"unsupported","alert"],
      [{...good,cancelled:true},"cancelled","status"],
    ];
    for(const [input,kind,role] of cases){
      await render(previewFixture(good));
      assert.equal(container.querySelector("pre").textContent,"épreuve 🧪");
      const rejected=previewFixture(input);
      assert.equal(rejected.kind,kind);
      await render(rejected);
      assert.equal(container.querySelector("pre"),null);
      assert.ok(container.querySelector('[role="'+role+'"]').textContent.length>0);
      assert.ok(!container.textContent.includes("épreuve 🧪"));
    }
    await render(null);
    assert.equal(container.querySelector("pre"),null);
    assert.match(container.querySelector('[role="status"]').textContent,/Sélectionnez une fixture/);
  });
});
