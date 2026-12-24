import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
test("Sauvegarde mono-fichier : propriétaire partagé, preuve liée à la nouvelle copie, restauration ID seul et refus",async()=>{
 const dom=new JSDOM("<div id='root'></div>",{url:"http://localhost"});
 for(const name of ["window","document","HTMLElement","Event","MouseEvent","HTMLSelectElement"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
 globalThis.IS_REACT_ACT_ENVIRONMENT=true;
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 let root,starts=0,reads=0,restores=[],mode="valid",job=null;
 const makeRecord=(id,origin)=>({id,source:"PRIVATE_SOURCE",destination:"PRIVATE_DEST",total_bytes:3,copied_bytes:3,status:"published",partial_name:null,error:null,sha256:"af".repeat(32),updated_at:20,origin});
 const native={
   chooseSyncBackup:async(...a)=>{assert.deepEqual(a,[64]);if(mode==="quota")throw Error("Quota de sauvegarde dépassé.");if(mode==="space")throw Error("Espace disponible insuffisant pour la sauvegarde (marge incluse).");if(mode==="collision")throw Error("Destination refusée : PRIVATE_DEST");starts++;job=makeRecord(starts+1,mode==="wrong_origin"?"unknown":"sync_forge_distinct");if(mode==="overproof"){job.total_bytes=64*1024**2+1;job.copied_bytes=job.total_bytes;}return {...job,status:"copying",copied_bytes:0,sha256:null};},
   transferStatus:async()=>job,
   chooseTransfer:async()=>{throw Error("wrong native entry");},
   chooseDistinctCopy:async()=>{throw Error("backup must use its bounded native entry");},
 };
 const row={id:2,total_bytes:3,copied_bytes:3,status:"published",updated_at:20,restore_candidate:true};
 const api={
   listSyncJournal:async(...a)=>{assert.deepEqual(a,[]);reads++;return [{...row,id:3,status:"interrupted",copied_bytes:1,restore_candidate:false},row];},
   exportSyncJournal:async()=>{throw Error("Unexpected export");},
   restoreSyncBackup:async(...a)=>{assert.deepEqual(a,[2]);restores.push(a[0]);return mode==="invalid_restore"?row:mode==="cancel_restore"?null:{...row,id:9};}
 };
 const button=t=>[...document.querySelectorAll("button")].find(b=>b.textContent===t);
 try{
  const {NativeSyncJournal}=await server.ssrLoadModule("/src/stitch/NativeSyncJournal.tsx");
  const {errorText}=await server.ssrLoadModule("/src/stitch/nativeApi.ts");
  assert.equal(errorText("Destination refusée : entity already exists"),"Destination refusée : un élément existe déjà à cet emplacement. Aucun remplacement.");
  assert.equal(errorText(new Error("Destination refusée : entity already exists")),"Destination refusée : un élément existe déjà à cet emplacement. Aucun remplacement.");
  assert.equal(errorText("Destination refusée : PRIVATE_DEST"),"Destination refusée : PRIVATE_DEST","other errors are not reclassified");
  const {TransferResolutionContext}=await server.ssrLoadModule("/src/stitch/transferResolutionContext.ts");
  const {useTransfer}=await server.ssrLoadModule("/src/stitch/useTransfer.ts");
  function Harness(){const t=useTransfer(native);return React.createElement(TransferResolutionContext.Provider,{value:t},React.createElement(NativeSyncJournal,{api,disabled:t.busy||t.active||t.syncBusy,onBusyChange:t.previewBusy}),React.createElement("span",{"data-testid":"owner-error"},t.error));}
  root=createRoot(document.getElementById("root"));
  await act(async()=>root.render(React.createElement(Harness)));
  assert.equal(starts,0);assert.equal(reads,0);assert.deepEqual(restores,[]);
  assert.equal(button("Récupérer dans un nouveau dossier").disabled,true);
  const quota=document.querySelector('[aria-label="Quota par copie"]');
  assert.ok(quota.classList.contains("syncforge-select"));
  assert.equal(quota.value,"1024");
  await act(async()=>{quota.value="64";quota.dispatchEvent(new window.Event("change",{bubbles:true}));});
  await act(async()=>button("Sauvegarder un fichier (sélection native)").click());
  assert.equal(starts,1);assert.ok(document.body.textContent.includes("vérifiée et publiée #2"));
  assert.ok(!document.body.textContent.includes("PRIVATE_SOURCE"));assert.ok(!document.body.textContent.includes("af".repeat(32)));
  mode="wrong_origin";await act(async()=>button("Sauvegarder un fichier (sélection native)").click());
  assert.equal(starts,2);assert.ok(document.body.textContent.includes("Sauvegarde non confirmée"));
  mode="quota";await act(async()=>button("Sauvegarder un fichier (sélection native)").click());assert.ok(document.body.textContent.includes("Quota logique dépassé"));
  mode="space";await act(async()=>button("Sauvegarder un fichier (sélection native)").click());assert.ok(document.body.textContent.includes("Espace disponible insuffisant"));
  mode="collision";await act(async()=>button("Sauvegarder un fichier (sélection native)").click());assert.ok(document.body.textContent.includes("Destination indisponible ou collision"));assert.ok(!document.body.textContent.includes("PRIVATE_DEST"));
  assert.equal(starts,2);
  mode="overproof";await act(async()=>button("Sauvegarder un fichier (sélection native)").click());assert.equal(starts,3);assert.ok(document.body.textContent.includes("Sauvegarde non confirmée"));
  await act(async()=>button("Consulter le journal SyncForge").click());assert.equal(reads,1);
  const select=document.querySelector('[aria-label="Copie publiée admissible"]');
  assert.ok(select.classList.contains("syncforge-select"));
  assert.deepEqual([...select.options].map(o=>o.value),["","2"],"interrupted row unavailable");
  assert.match(document.querySelector("tbody").textContent,/Interrompue.*Publiée/);
  assert.doesNotMatch(document.querySelector("tbody").textContent,/published|interrupted/);
  await act(async()=>{select.value="2";select.dispatchEvent(new window.Event("change",{bubbles:true}));});
  mode="valid";await act(async()=>button("Récupérer dans un nouveau dossier").click());assert.deepEqual(restores,[2]);assert.ok(document.body.textContent.includes("récupération vérifiée #9"));
  mode="invalid_restore";await act(async()=>button("Récupérer dans un nouveau dossier").click());assert.ok(document.body.textContent.includes("Publication de récupération non confirmée"));
  mode="cancel_restore";await act(async()=>button("Récupérer dans un nouveau dossier").click());assert.ok(document.body.textContent.includes("Récupération annulée"));
 }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
