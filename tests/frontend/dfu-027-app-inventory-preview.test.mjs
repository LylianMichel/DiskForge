import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

test("projection inventaire inactive, provenance et estimations non sommées",async()=>{
 const server=await createServer({cacheDir:".app-inventory-local/vite",server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {ApplicationInventoryPreview}=await server.ssrLoadModule("/src/stitch/ApplicationInventoryPreview.tsx");
  const row={displayName:"Application fixture",publisher:null,version:"1",estimatedBytes:3072,sizeKind:"estimated",provenance:["machine64"],observationCount:2,conflictingMetadata:false};
  const projection={apps:[row],sources:[{source:"currentUserX86Alias",status:"sharedWithNative"}],partial:true,groupedDuplicates:1,conflictingIdentities:0,rejectedObservations:0,omittedOrInvalidEntries:1,totalBytes:null};
  const render=(mode,p=projection)=>renderToStaticMarkup(React.createElement(ApplicationInventoryPreview,{mode,projection:p}));
  assert.doesNotMatch(render("disabled"),/Application fixture|<table|<button/);
  const preview=render("contractPreview");
  assert.match(preview,/Application fixture/);assert.match(preview,/estimation déclarée/);
  assert.match(preview,/Déjà couvert par la vue partagée/);assert.match(preview,/Aucun total/);
  assert.doesNotMatch(preview,/<button|href=|ms-settings:/);
  const invalid=render("contractPreview",{...projection,apps:[{...row,estimatedBytes:-1},{...row,conflictingMetadata:true}]});
  assert.doesNotMatch(invalid,/estimation déclarée/);assert.match(invalid,/Métadonnées en conflit/);
  assert.match(render("contractPreview",{...projection,apps:[]}),/Aucune entrée observée/);
 }finally{await server.close();}
});
