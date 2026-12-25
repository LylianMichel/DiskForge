import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";
test("FileForge volumes : inventaire seul, sélection confirmée, catalogue et scan commun",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,options=0,selections=[],reads=[],fileReads=[],cancelled=0,hashes=0,snapshotCalls=[],statusD="running",cancelC=true;
  const c={id:"volume-1-0",root:"C:\\",name:"Système",filesystem:"NTFS",removable:false,selectable:true,unavailable_reason:null};
  const d={id:"volume-1-1",root:"D:\\",name:"Données",filesystem:"NTFS",removable:false,selectable:true,unavailable_reason:null};
  const usb={id:"volume-1-2",root:"E:\\",name:"USB",filesystem:"exFAT",removable:true,selectable:false,unavailable_reason:"unsupported_format"};
  const blocked={id:"volume-1-3",root:"F:\\",name:"Racine bloquée",filesystem:"NTFS",removable:false,selectable:false,unavailable_reason:"final_guid"};
  const items=(id,letter)=>[{entry_ref:{root_id:id,id:"folder"},display_path:letter+"Documents",kind:"directory",size_bytes:null,modified_unix_seconds:null},{entry_ref:{root_id:id,id:"file"},display_path:letter+"asset.txt",kind:"file",size_bytes:3,modified_unix_seconds:null}];
  const nativeVolumes={
    options:async()=>{options++;return [c,d,usb,blocked];},
    select:async(...args)=>{
      assert.equal(args.length,1);selections.push(args[0]);
      if(args[0]===c.id){if(cancelC)return null;return {root_id:"root-91",root:c.root,scan:{scan_id:91,root:c.root},profile_included:true};}
      assert.equal(args[0],d.id);return {root_id:"root-92",root:d.root,scan:{scan_id:92,root:d.root},profile_included:false};
    },
    list:async(request)=>{reads.push(request);const letter=request.root_id==="root-91"?c.root:d.root;const rows=request.parent?[]:items(request.root_id,letter);return {offset:request.offset,total:rows.length,items:rows};},
    inspect:async(entry)=>({entry_ref:entry,label:"Documents",kind:"directory",size_bytes:null,modified_unix_seconds:null}),
    breadcrumb:async(rootId,parent)=>[{label:"Racine sélectionnée",entry_ref:null},...(parent?[{label:"Documents",entry_ref:parent}]:[])],
    close:async(rootId)=>{assert.equal(rootId,"root-92");},
  };
  const api={
    volumeBrowseApi:nativeVolumes,listVolumes:async()=>[],
    snapshot:async(id)=>{snapshotCalls.push(id);const volume=id===91?c:d;return {scan_id:id,root:volume.root,status:id===91?"completed":statusD,complete:false,entry_count:2,file_count:1,logical_bytes:3,allocated_bytes:null,issues:[{path:volume.root,kind:"VolumeScopeLimited"}],issue_count:1,entries:[],cached:false};},
    files:async(id,sort,page)=>{fileReads.push([id,sort,page]);return {scan_id:id,page,page_size:100,total:1,files:[{path:(id===91?c.root:d.root)+"asset.txt",size:3,mtime:null}]};},
    cancel:async(id)=>{assert.equal(id,92);cancelled++;statusD="cancelled";},
    startDuplicates:async()=>{hashes++;throw Error("Interdit");},
  };
  const panel=()=>document.querySelector('[aria-label="Explorateur des volumes"]');
  const button=(label,within=document)=>{const b=[...within.querySelectorAll("button")].find(b=>b.textContent.includes(label));assert.ok(b,label);return b;};
  const click=async(label,within=document)=>{const b=button(label,within);assert.equal(b.disabled,false,label);await act(async()=>b.click());};
  const navigate=async(route)=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    const {checkedOptions,checkedVolumeSelection}=await server.ssrLoadModule("/src/stitch/volumeBrowseApi.ts");
    assert.throws(()=>checkedOptions([c,c]));assert.throws(()=>checkedOptions([{...usb,selectable:true}]));assert.throws(()=>checkedOptions([{...c,unavailable_reason:"root_open"}]));assert.throws(()=>checkedOptions([{...blocked,unavailable_reason:null}]));assert.throws(()=>checkedOptions([{...blocked,unavailable_reason:"toString"}]));assert.throws(()=>checkedOptions([{...blocked,unavailable_reason:"raw internal error"}]));
    assert.throws(()=>checkedVolumeSelection({root_id:"root-1",root:c.root,scan:{scan_id:1,root:d.root},profile_included:false},c.root));
    root=createRoot(document.getElementById("root"));await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(options,0);assert.deepEqual(selections,[]);assert.deepEqual(snapshotCalls,[]);
    await navigate("disques");assert.equal(options,1);assert.deepEqual(selections,[]);assert.deepEqual(reads,[]);assert.deepEqual(snapshotCalls,[]);
    assert.equal(button("USB",panel()).disabled,true);assert.match(button("USB",panel()).textContent,/Format NTFS local requis/);assert.equal(button("Racine bloquée",panel()).disabled,true);assert.match(button("Racine bloquée",panel()).textContent,/Identité du volume par handle non confirmée/);await click("Système",panel());assert.deepEqual(selections,[c.id]);assert.deepEqual(snapshotCalls,[]);
    cancelC=false;await click("Système",panel());await act(async()=>window.dispatchEvent(new Event("hashchange")));
    assert.equal(location.hash,"#/explorateur");assert.ok(panel().textContent.includes("Dossiers personnels conventionnels"));assert.deepEqual(selections,[c.id,c.id]);
    assert.ok(snapshotCalls.every(id=>id===91)&&snapshotCalls.length>0);assert.ok(reads.some(r=>r.root_id==="root-91"));assert.ok(fileReads.some(([id])=>id===91));assert.match(document.body.textContent,/Rapport partiel/);
    const nav=panel().querySelector('[aria-label="FileForge navigation"]');assert.ok([...nav.querySelectorAll("[data-fileforge-list-item]")].some(b=>b.title==="C:\\asset.txt"&&b.textContent.includes("asset.txt")));await click("Documents",nav);assert.ok(reads.some(r=>r.parent?.root_id==="root-91"&&r.parent?.id==="folder"));
    await click("Données",panel());assert.match(panel().textContent,/Profil courant non confirmé/);assert.ok([...panel().querySelectorAll("[data-fileforge-list-item]")].some(b=>b.title==="D:\\asset.txt"&&b.textContent.includes("asset.txt")));assert.ok(![...panel().querySelectorAll("[data-fileforge-list-item]")].some(b=>b.title==="C:\\asset.txt"));assert.ok(snapshotCalls.includes(92));assert.equal(button("Système",panel()).disabled,true,"un seul scanner actif");
    await click("Annuler l’analyse");assert.equal(cancelled,1);await act(async()=>new Promise(resolve=>setTimeout(resolve,500)));assert.match(document.body.textContent,/Analyse annulée/);
    await navigate("doublons");assert.equal(button("Vérifier les doublons").disabled,true);assert.match(document.body.textContent,/choisissez explicitement un sous-dossier/);assert.equal(hashes,0);
    await navigate("explorateur");await click("Fermer navigation du lecteur",panel());assert.equal(panel().querySelector('[aria-label="FileForge navigation"]'),null);
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
