import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("NativeTransferHistory #673 localizes display without rereading records or altering literal escaping",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/historique"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const calls=[];
  const statuses=["planned","copying","verified","published","interrupted","failed","verified_unpublished"];
  const rows=statuses.map((status,i)=>({id:41+i,source:"Q:\\fixture\\source\u202e.txt",
    destination:"R:\\fixture\\target.txt",total_bytes:2500,copied_bytes:1250,status,
    partial_name:i===1?"part\u0001.tmp":null,sha256:i===3?"a".repeat(64):null,
    error:i===5?"RAW-error\u0009fixture":null,updated_at:1700000000}));
  const before=JSON.stringify(rows);
  let mode="rows";
  const api={transferHistory:async()=>{calls.push("read");if(mode==="error")throw Error("RAW-read-fixture");return mode==="empty"?[]:rows;}};
  try{
    const {NativeTransferHistory}=await server.ssrLoadModule("/src/stitch/NativeTransfer.tsx");
    const {transferHistoryLabels}=await server.ssrLoadModule("/src/stitch/transferHistoryLocale.ts");
    assert.deepEqual(Object.keys(transferHistoryLabels("fr").text),Object.keys(transferHistoryLabels("en").text));
    assert.deepEqual(Object.keys(transferHistoryLabels("fr").status),statuses);
    assert.deepEqual(Object.keys(transferHistoryLabels("en").status),statuses);
    assert.deepEqual(transferHistoryLabels("en-US"),transferHistoryLabels("fr"));
    root=createRoot(document.getElementById("root"));
    const render=async(locale)=>await act(async()=>root.render(React.createElement(NativeTransferHistory,{locale,api})));
    const main=()=>document.querySelector("section");
    const jobs=()=>[...main().querySelectorAll("article")].slice(1);
    const refresh=()=>main().querySelector("button");
    const statusText=()=>jobs().map(j=>j.querySelector('[role="status"]').textContent);
    await render(undefined);
    assert.deepEqual(calls,["read"]);
    assert.equal(main().getAttribute("aria-label"),"Journal natif des transferts");
    assert.match(main().textContent,/aucune reprise automatique/);
    const articles=jobs(),refreshButton=refresh(),bars=articles.map(j=>j.querySelector("progress"));
    assert.deepEqual(statusText(),rows.map(row=>"#"+row.id+" • "+transferHistoryLabels("fr").status[row.status]));
    assert.match(jobs()[0].textContent,/1,25 Ko \/ 2,5 Ko copiés/);
    assert.ok(jobs()[0].textContent.includes("Q:\\fixture\\source\\u{202e}.txt"));
    assert.ok(jobs()[1].textContent.includes("part\\u{1}.tmp"));
    assert.ok(jobs()[5].textContent.includes("RAW-error\\u{9}fixture"));
    assert.match(jobs()[3].textContent,/aucun espace n’est libéré automatiquement/);
    assert.ok(jobs()[3].textContent.includes(rows[3].sha256));
    await render("en");
    assert.equal(main().getAttribute("aria-label"),"Native transfer log");
    assert.match(main().textContent,/no automatic resumption/);
    assert.equal(refresh(),refreshButton);
    assert.equal(refreshButton.textContent,"Refresh");
    assert.deepEqual(jobs(),articles);
    assert.deepEqual(jobs().map(j=>j.querySelector("progress")),bars);
    assert.deepEqual(bars.map(b=>b.value),Array(7).fill(50));
    assert.ok(bars.every(b=>b.getAttribute("aria-label")==="Bytes copied"));
    assert.deepEqual(statusText(),rows.map(row=>"#"+row.id+" • "+transferHistoryLabels("en").status[row.status]));
    assert.match(jobs()[0].textContent,/1\.25 kB \/ 2\.5 kB copied/);
    assert.ok(jobs()[0].textContent.includes("Q:\\fixture\\source\\u{202e}.txt"));
    assert.ok(jobs()[1].textContent.includes("part\\u{1}.tmp"));
    assert.match(jobs()[1].textContent,/Do not reuse or delete it automatically/);
    assert.ok(jobs()[5].textContent.includes("RAW-error\\u{9}fixture"));
    assert.match(jobs()[3].textContent,/no space is freed automatically/);
    assert.ok(jobs()[3].textContent.includes(rows[3].sha256));
    assert.equal(calls.length,1);
    await render("en-US");
    assert.equal(refreshButton.textContent,"Actualiser");
    assert.equal(calls.length,1);
    mode="error";
    await act(async()=>refreshButton.click());
    assert.match(main().textContent,/RAW-read-fixture/);
    await render("en");
    assert.match(main().textContent,/RAW-read-fixture/);
    assert.equal(calls.length,2);
    mode="empty";
    await act(async()=>refreshButton.click());
    assert.match(main().textContent,/No transfers recorded/);
    assert.equal(jobs().length,0);
    assert.equal(calls.length,3);
    assert.equal(JSON.stringify(rows),before);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(location.hash,"#/historique");
    assert.equal(localStorage.length,0);
    // Copy-panel presentation, inert fixtures only; neither native selection nor
    // confirmation is invoked by the change of locale or route label.
    const {NativeTransferCopyPanel}=await server.ssrLoadModule("/src/stitch/NativeTransfer.tsx");
    const {nativeTransferCopyLabels}=await server.ssrLoadModule("/src/stitch/nativeTransferCopyLocale.ts");
    assert.deepEqual(Object.keys(nativeTransferCopyLabels("fr")),Object.keys(nativeTransferCopyLabels("en")));
    assert.equal(nativeTransferCopyLabels("invalid"),nativeTransferCopyLabels("fr"));
    let observed=0;
    const forbidden=()=>assert.fail("Unexpected copy action");
    const inert={available:false,distinctAvailable:false,active:false,busy:false,cancelling:false,canCancel:false,
      directoryBusy:false,syncBusy:false,pauseAvailable:false,job:rows[3],unconfirmedAttempt:true,
      error:"RAW-copy-fixture",notice:"RAW-notice-fixture",observe:()=>{observed++;},
      choose:forbidden,cancel:forbidden,refresh:forbidden,queue:{available:false,busy:false,active:false}};
    const renderCopy=async(locale,origin="fileforge")=>await act(async()=>root.render(React.createElement(NativeTransferCopyPanel,{transfer:inert,origin,locale})));
    await renderCopy("fr");
    const copy=()=>document.querySelector("section");
    const copyButton=()=>copy().querySelector("button");
    const beforeButton=copyButton(),beforeObserved=observed;
    assert.equal(beforeButton.disabled,true);
    assert.equal(copy().getAttribute("aria-label"),"Copie vérifiée depuis FileForge");
    await renderCopy("en");
    assert.equal(copy().getAttribute("aria-label"),"Verified copy from FileForge");
    assert.equal(copy().getAttribute("lang"),"en");
    assert.equal(copy().id,"fileforge-native-copy");
    assert.ok(copyButton()===beforeButton);
    assert.equal(copyButton().disabled,true);
    assert.match(copy().textContent,/original is always retained; no existing file is replaced/);
    assert.match(copy().textContent,/grant no copy permission/);
    assert.match(copy().textContent,/no moving, renaming or deletion/);
    assert.match(copy().textContent,/no new copy confirmed/);
    assert.match(copy().textContent,/source file has not been deleted/);
    assert.match(copy().textContent,/RAW-copy-fixture/);
    assert.match(copy().textContent,/RAW-notice-fixture/);
    assert.ok(copy().querySelector('a[href="#/transfert"]'));
    assert.ok(copy().querySelector('a[href="#/historique"]'));
    assert.equal(observed,beforeObserved);
    await renderCopy("en","transfer");
    assert.equal(copy().getAttribute("aria-label"),"Verified copy from Transfers");
    assert.equal(copyButton().disabled,true);
    assert.equal(copy().querySelector('a[href="#/transfert"]'),null);
    await renderCopy("invalid","transfer");
    assert.equal(copy().getAttribute("aria-label"),"Copie vérifiée depuis Transferts");
    assert.equal(copy().getAttribute("lang"),"fr");
    assert.equal(observed,beforeObserved);
    assert.equal(JSON.stringify(rows),before);

  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
