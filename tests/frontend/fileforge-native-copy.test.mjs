import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

// Real renderer entrypoint; injected adapter stands for the native picker and
// transfer owner. Separate Rust fixtures exercise the actual copy engine.
test("FileForge : copie par dialogue natif, même tâche entre les vues, annulation et refus",async()=>{
  const dom=new JSDOM("<!doctype html><div id='root'></div>",{url:"http://localhost/#/explorateur"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root,requests=0,cancels=0,comparisonCancels=0,chooseRoot=0,current=null,resolveCopy,resolveCompare,resolveInitial;
  let mode="cancel";
  const hash="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
  const base={id:113,source:"X:/fixture/reselected.txt",destination:"Y:/fixture/reselected.txt",total_bytes:3,copied_bytes:0,status:"copying",sha256:null,partial_name:null,error:null,updated_at:1700000000};
  const item={entry_ref:{root_id:"root-1",id:"observed"},display_path:"X:/fixture/observed-no-authority.txt",kind:"file",size_bytes:3,modified_unix_seconds:null};
  let statusReads=0;
  const api={
    listVolumes:async()=>[],
    fileForgeApi:{
      choose:async(origin)=>{assert.equal(origin,null);chooseRoot++;return {root_id:"root-1",initial_parent:null};},
      close:async()=>{},
      list:async(request)=>({offset:request.offset,total:1,items:[item]}),
      inspect:async()=>({entry_ref:item.entry_ref,label:"observed-no-authority.txt",kind:"file",size_bytes:3,modified_unix_seconds:null}),
      breadcrumb:async()=>[{label:"Racine sélectionnée",entry_ref:null}],
    },
    chooseTransfer:async(...args)=>{
      assert.deepEqual(args,[],"aucun chemin, aucune EntryRef ni confirmation du renderer");
      requests++;
      if(mode==="cancel")return null;
      if(mode==="pending")return new Promise(resolve=>{resolveCopy=resolve;});
      if(mode==="publish"){current={...base,id:114,copied_bytes:3,status:"published",sha256:hash};return current;}
      throw "Destination refusée : entity already exists";
    },
    transferStatus:async()=>{
      statusReads++;
      if(statusReads===1)return new Promise(resolve=>{resolveInitial=resolve;});
      return current;
    },
    cancelTransfer:async(id)=>{assert.equal(id,113);cancels++;current={...base,status:"interrupted",copied_bytes:1};},
    transferHistory:async()=>current?.status==="published"?[current]:[],
    chooseDirectoryComparison:async()=>new Promise(resolve=>{resolveCompare=resolve;}),
    cancelDirectoryComparison:async()=>{comparisonCancels++;},
  };
  const button=text=>{const el=[...document.querySelectorAll("button")].find(b=>b.textContent.includes(text));assert.ok(el,text);return el;};
  const click=async text=>{const b=button(text);assert.equal(b.disabled,false,text);await act(async()=>b.click());};
  const navigate=async route=>await act(async()=>{location.hash="/"+route;window.dispatchEvent(new Event("hashchange"));});
  const panel=()=>document.querySelector('[aria-label="Copie vérifiée depuis FileForge"],[aria-label="Copie vérifiée depuis Transferts"]');
  const content=()=>panel().textContent;
  try{
    const {default:App}=await server.ssrLoadModule("/src/App.tsx");
    root=createRoot(document.getElementById("root"));
    await act(async()=>root.render(React.createElement(App,{adapter:api})));
    assert.equal(requests,0);
    assert.equal(chooseRoot,0);
    await click("Choisir la racine FileForge");
    assert.ok(document.body.textContent.includes("observed-no-authority.txt"));
    assert.equal(requests,0,"l’observation n’autorise pas une copie");
    assert.match(content(),/Choisissez à nouveau le fichier source/);
    await click("Copier un fichier");
    assert.equal(requests,1);
    assert.match(content(),/Aucune nouvelle copie/);
    assert.ok(!content().includes("Copie vérifiée et publiée"));

    mode="pending";await click("Copier un fichier");
    assert.equal(button("Copier un fichier").disabled,true);
    await navigate("transfert");
    assert.match(content(),/Sélection ou confirmation native/);
    assert.equal(button("Choisir un fichier").disabled,true);
    await act(async()=>button("Choisir un fichier").click());
    assert.equal(requests,2,"la navigation ne relance pas le dialogue");
    current={...base,copied_bytes:1};
    await act(async()=>resolveCopy(current));
    assert.match(content(),/#113.*Copie en cours/);
    await act(async()=>resolveInitial(null)); // ancien poll antérieur aux dialogues
    assert.match(content(),/#113.*Copie en cours/);
    assert.equal(button("Choisir un fichier").disabled,true);
    await navigate("explorateur");
    assert.match(content(),/#113.*Copie en cours/);
    await click("Annuler la copie");
    assert.equal(cancels,1);
    assert.match(content(),/#113.*Interrompu/);

    mode="publish";await click("Copier un fichier");
    assert.equal(requests,3);
    assert.match(content(),/#114.*Copie vérifiée et publiée/);
    assert.ok(content().includes(hash));
    assert.match(content(),/source n’a pas été supprimé/);
    await navigate("transfert");
    assert.match(content(),/#114.*Copie vérifiée et publiée/);
    assert.ok(content().includes(hash));
    mode="collision";await click("Choisir un fichier");
    assert.equal(requests,4);
    assert.match(content(),/Destination refusée/);
    assert.match(content(),/Dernière tâche enregistrée ; aucune nouvelle copie confirmée/);

    await click("Choisir deux dossiers");
    assert.equal(button("Choisir un fichier").disabled,true);
    await navigate("explorateur");
    assert.equal(comparisonCancels,1);
    assert.equal(button("Copier un fichier").disabled,true,"la comparaison ancienne n'a pas encore terminé");
    await act(async()=>resolveCompare(null));
    assert.equal(button("Copier un fichier").disabled,false);
    await navigate("historique");
    assert.match(document.body.textContent,/#114.*Copie vérifiée et publiée/);
    assert.ok(document.body.textContent.includes(hash));
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
